//! The follow list: local state the network never learns.
//!
//! Spec 0002, AC-3 and AC-4: following or unfollowing emits **zero** network traffic, and the
//! following graph cannot be derived by any relay because it is never transmitted. This module is
//! where that promise is kept structurally:
//!
//! - every method is **synchronous**, so it cannot await anything;
//! - no method takes a transport, a client, or any network handle;
//! - this module does not import the transport crate at all. `tests/no_egress.rs` proves it both
//!   behaviourally and by reading the source.
//!
//! Because posts are public and fetched by handle derived from the author's public key, a reader
//! needs no relationship with an author to read them. Following is therefore nothing more than a
//! local list. The network consequences are worth stating plainly:
//!
//! - there is **no follower count**, inbound or outbound;
//! - the author never learns who follows them;
//! - a relay that sees a read cannot tell whether the reader follows the author;
//! - there is nothing for a court order to retrieve except an encrypted local database.
//!
//! # Sensitivity
//!
//! A follow list is an interest profile. It never leaves the device, but it must not be stored in
//! the clear either: the caller is expected to hand these bytes to an encrypted local database
//! (feature 4, client storage). The method name says `plaintext` on purpose, so the call site is
//! visibly doing something that needs justification.

use crate::account::{AccountError, AccountId, AccountRef};
use std::collections::BTreeMap;

/// Format version of the encoded follow list.
pub const FORMAT_VERSION: u8 = 1;

/// Largest number of followed accounts accepted when decoding.
pub const MAX_ENTRIES: usize = 10_000;

/// Outcome of a follow operation.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FollowOutcome {
    /// The account was added.
    Added,
    /// The account was already followed; nothing changed.
    AlreadyFollowing,
}

/// Why a follow list could not be decoded.
#[derive(Debug, PartialEq, Eq)]
pub enum FollowError {
    /// The version byte is not one this build understands.
    UnsupportedVersion(u8),
    /// The input ended before a complete structure could be read.
    Truncated,
    /// A length field claimed more bytes than the input holds.
    LengthOverrun {
        /// Bytes claimed.
        claimed: usize,
        /// Bytes available.
        available: usize,
    },
    /// The entry count exceeded [`MAX_ENTRIES`].
    TooManyEntries(usize),
    /// An entry's label or key failed validation.
    InvalidEntry(AccountError),
    /// An entry's stored id did not match the id derived from its public key.
    IdMismatch,
    /// Two entries shared an id, which a correct encoding cannot produce.
    DuplicateEntry,
    /// A string field was not valid UTF-8.
    InvalidUtf8,
}

impl core::fmt::Display for FollowError {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        match self {
            FollowError::UnsupportedVersion(v) => {
                write!(f, "unsupported follow list version {v}")
            }
            FollowError::Truncated => f.write_str("follow list is truncated"),
            FollowError::LengthOverrun { claimed, available } => {
                write!(
                    f,
                    "length {claimed} exceeds the {available} bytes available"
                )
            }
            FollowError::TooManyEntries(n) => {
                write!(f, "{n} entries exceeds the maximum of {MAX_ENTRIES}")
            }
            FollowError::InvalidEntry(e) => write!(f, "invalid entry: {e}"),
            FollowError::IdMismatch => {
                f.write_str("stored account id does not match its public key")
            }
            FollowError::DuplicateEntry => f.write_str("duplicate account entry"),
            FollowError::InvalidUtf8 => f.write_str("label is not valid UTF-8"),
        }
    }
}

impl std::error::Error for FollowError {}

/// The accounts this reader follows. Ordered by account id, so iteration is deterministic.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct FollowList {
    entries: BTreeMap<AccountId, AccountRef>,
}

impl FollowList {
    /// An empty list.
    pub fn new() -> Self {
        Self::default()
    }

    /// Follow an account. Idempotent: following twice is not an error and does not duplicate.
    ///
    /// Synchronous and self contained by design. There is no transport in sight, so this call
    /// cannot leak the relationship even by accident.
    pub fn follow(&mut self, account: AccountRef) -> FollowOutcome {
        match self.entries.insert(account.id(), account) {
            Some(_) => FollowOutcome::AlreadyFollowing,
            None => FollowOutcome::Added,
        }
    }

    /// Stop following an account. Returns whether it was followed.
    pub fn unfollow(&mut self, id: &AccountId) -> bool {
        self.entries.remove(id).is_some()
    }

    /// Is this account followed?
    pub fn is_following(&self, id: &AccountId) -> bool {
        self.entries.contains_key(id)
    }

    /// Look up a followed account.
    pub fn get(&self, id: &AccountId) -> Option<&AccountRef> {
        self.entries.get(id)
    }

    /// Number of followed accounts.
    pub fn len(&self) -> usize {
        self.entries.len()
    }

    /// True when nothing is followed.
    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    /// Iterate in ascending account id order.
    pub fn iter(&self) -> impl Iterator<Item = &AccountRef> {
        self.entries.values()
    }

    /// Encode for storage.
    ///
    /// The bytes are **plaintext**: they contain the following graph. Persisting them is the
    /// caller's job, and the caller is expected to encrypt. The name is deliberately blunt.
    ///
    /// Layout: `version(1) | count(u32) | { id(32) | key_len(u16) | key | label_len(u16) | label }*`
    pub fn to_plaintext_bytes(&self) -> Vec<u8> {
        let mut out = Vec::new();
        out.push(FORMAT_VERSION);
        out.extend_from_slice(&(self.entries.len() as u32).to_be_bytes());
        for account in self.entries.values() {
            out.extend_from_slice(account.id().as_bytes());
            let key = account.public_key();
            out.extend_from_slice(&(key.len() as u16).to_be_bytes());
            out.extend_from_slice(key);
            let label = account.label().as_bytes();
            out.extend_from_slice(&(label.len() as u16).to_be_bytes());
            out.extend_from_slice(label);
        }
        out
    }

    /// Decode from [`FollowList::to_plaintext_bytes`].
    ///
    /// Every length is checked against the bytes actually available before anything is allocated,
    /// and each entry is re-validated: the stored id must equal the id derived from the stored key,
    /// so a corrupted or crafted file cannot smuggle in a mismatched identity.
    pub fn from_plaintext_bytes(bytes: &[u8]) -> Result<Self, FollowError> {
        let mut cursor = Cursor::new(bytes);
        let version = cursor.u8()?;
        if version != FORMAT_VERSION {
            return Err(FollowError::UnsupportedVersion(version));
        }
        let count = cursor.u32()? as usize;
        if count > MAX_ENTRIES {
            return Err(FollowError::TooManyEntries(count));
        }

        let mut entries = BTreeMap::new();
        for _ in 0..count {
            let id_bytes = cursor.take(32)?;
            let id = AccountId::from_bytes(id_bytes).ok_or(FollowError::Truncated)?;
            let key_len = cursor.u16()? as usize;
            let key = cursor.take(key_len)?.to_vec();
            let label_len = cursor.u16()? as usize;
            let label_bytes = cursor.take(label_len)?;
            let label = std::str::from_utf8(label_bytes).map_err(|_| FollowError::InvalidUtf8)?;

            // Re-validate exactly as the constructor would, rather than trusting the file.
            let account = AccountRef::new(key, label).map_err(FollowError::InvalidEntry)?;
            if account.id() != id {
                return Err(FollowError::IdMismatch);
            }
            if entries.insert(id, account).is_some() {
                return Err(FollowError::DuplicateEntry);
            }
        }

        if !cursor.is_exhausted() {
            return Err(FollowError::LengthOverrun {
                claimed: 0,
                available: cursor.remaining(),
            });
        }

        Ok(Self { entries })
    }
}

/// A bounds checked reader. Every read is length verified before it happens.
struct Cursor<'a> {
    bytes: &'a [u8],
    pos: usize,
}

impl<'a> Cursor<'a> {
    fn new(bytes: &'a [u8]) -> Self {
        Self { bytes, pos: 0 }
    }

    fn remaining(&self) -> usize {
        self.bytes.len().saturating_sub(self.pos)
    }

    fn is_exhausted(&self) -> bool {
        self.remaining() == 0
    }

    fn take(&mut self, n: usize) -> Result<&'a [u8], FollowError> {
        if n > self.remaining() {
            return Err(FollowError::LengthOverrun {
                claimed: n,
                available: self.remaining(),
            });
        }
        let slice = &self.bytes[self.pos..self.pos + n];
        self.pos += n;
        Ok(slice)
    }

    fn u8(&mut self) -> Result<u8, FollowError> {
        Ok(self.take(1)?[0])
    }

    fn u16(&mut self) -> Result<u16, FollowError> {
        let b = self.take(2)?;
        Ok(u16::from_be_bytes([b[0], b[1]]))
    }

    fn u32(&mut self) -> Result<u32, FollowError> {
        let b = self.take(4)?;
        Ok(u32::from_be_bytes([b[0], b[1], b[2], b[3]]))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn account(label: &str) -> AccountRef {
        AccountRef::new(format!("key-for-{label}").into_bytes(), label).unwrap()
    }

    #[test]
    fn follow_and_unfollow() {
        let mut list = FollowList::new();
        let a = account("amina");
        let id = a.id();

        assert_eq!(list.follow(a), FollowOutcome::Added);
        assert!(list.is_following(&id));
        assert_eq!(list.len(), 1);

        assert!(list.unfollow(&id));
        assert!(!list.is_following(&id));
        assert!(!list.unfollow(&id), "unfollowing twice reports false");
        assert!(list.is_empty());
    }

    #[test]
    fn following_twice_does_not_duplicate() {
        let mut list = FollowList::new();
        let a = account("amina");
        let id = a.id();
        assert_eq!(list.follow(a.clone()), FollowOutcome::Added);
        assert_eq!(list.follow(a), FollowOutcome::AlreadyFollowing);
        assert_eq!(list.len(), 1);
        assert!(list.is_following(&id));
    }

    #[test]
    fn iteration_is_sorted_by_id() {
        let mut list = FollowList::new();
        for label in ["zoe", "amina", "koffi", "yaa"] {
            list.follow(account(label));
        }
        let ids: Vec<AccountId> = list.iter().map(|a| a.id()).collect();
        let mut sorted = ids.clone();
        sorted.sort();
        assert_eq!(ids, sorted);
    }

    #[test]
    fn encoding_roundtrips() {
        let mut list = FollowList::new();
        for label in ["amina", "koffi", "yaa"] {
            list.follow(account(label));
        }
        let bytes = list.to_plaintext_bytes();
        let decoded = FollowList::from_plaintext_bytes(&bytes).unwrap();
        assert_eq!(decoded, list);
        assert_eq!(decoded.len(), 3);
    }

    #[test]
    fn empty_list_roundtrips() {
        let list = FollowList::new();
        let decoded = FollowList::from_plaintext_bytes(&list.to_plaintext_bytes()).unwrap();
        assert!(decoded.is_empty());
    }

    #[test]
    fn encoding_is_deterministic() {
        let mut a = FollowList::new();
        a.follow(account("one"));
        a.follow(account("two"));
        let mut b = FollowList::new();
        b.follow(account("two"));
        b.follow(account("one"));
        assert_eq!(a.to_plaintext_bytes(), b.to_plaintext_bytes());
    }

    #[test]
    fn unsupported_version_is_rejected() {
        let mut bytes = FollowList::new().to_plaintext_bytes();
        bytes[0] = 99;
        assert_eq!(
            FollowList::from_plaintext_bytes(&bytes).unwrap_err(),
            FollowError::UnsupportedVersion(99)
        );
    }

    #[test]
    fn truncated_input_is_rejected() {
        let mut list = FollowList::new();
        list.follow(account("amina"));
        let bytes = list.to_plaintext_bytes();
        for cut in 1..bytes.len() {
            assert!(
                FollowList::from_plaintext_bytes(&bytes[..cut]).is_err(),
                "prefix of {cut} bytes should not decode"
            );
        }
    }

    #[test]
    fn absurd_count_is_rejected_without_allocating() {
        let mut bytes = vec![FORMAT_VERSION];
        bytes.extend_from_slice(&(MAX_ENTRIES as u32 + 1).to_be_bytes());
        assert!(matches!(
            FollowList::from_plaintext_bytes(&bytes),
            Err(FollowError::TooManyEntries(_))
        ));
    }

    #[test]
    fn id_mismatch_is_rejected() {
        let mut list = FollowList::new();
        list.follow(account("amina"));
        let mut bytes = list.to_plaintext_bytes();
        // Corrupt one byte of the stored id: the derived id no longer matches.
        bytes[5] ^= 0xFF;
        assert_eq!(
            FollowList::from_plaintext_bytes(&bytes).unwrap_err(),
            FollowError::IdMismatch
        );
    }

    #[test]
    fn trailing_bytes_are_rejected() {
        let mut bytes = FollowList::new().to_plaintext_bytes();
        bytes.push(0);
        assert!(FollowList::from_plaintext_bytes(&bytes).is_err());
    }

    #[test]
    fn duplicate_entries_are_rejected() {
        let mut bytes = vec![FORMAT_VERSION];
        bytes.extend_from_slice(&2u32.to_be_bytes());
        let one = {
            let mut l = FollowList::new();
            l.follow(account("same"));
            l.to_plaintext_bytes()
        };
        // Two copies of the single entry, with the count patched to 2.
        bytes.extend_from_slice(&one[5..]);
        bytes.extend_from_slice(&one[5..]);
        assert_eq!(
            FollowList::from_plaintext_bytes(&bytes).unwrap_err(),
            FollowError::DuplicateEntry
        );
    }

    #[test]
    fn invalid_utf8_label_is_rejected() {
        let one = {
            let mut l = FollowList::new();
            l.follow(account("amina"));
            l.to_plaintext_bytes()
        };
        let mut bytes = one.clone();
        // The label is the last field; overwrite its last byte with an invalid sequence start.
        let last = bytes.len() - 1;
        bytes[last] = 0xFF;
        assert!(FollowList::from_plaintext_bytes(&bytes).is_err());
    }

    #[test]
    fn there_is_no_inbound_list() {
        // Documents the product consequence of AC-3: the list is one directional, because the
        // network never tells an author who follows them.
        let list = FollowList::new();
        assert_eq!(list.len(), 0);
        // There is deliberately no `followers()`, `count_followers()`, or `is_followed_by()`.
    }
}
