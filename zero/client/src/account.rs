//! Account references.
//!
//! An account is identified by a 32 byte id, derived as `BLAKE3("ZERO-CLIENT-v1-ACCOUNT" || public
//! key)`. The id is what the local state keys on, so a follow list is a set of fixed size
//! identifiers rather than a set of multi kilobyte post quantum public keys.
//!
//! The public key travels with the reference because the reader needs it to derive the relay
//! handle for an author's epoch bundle. It is treated here as **opaque bytes**: this crate does
//! not parse key material and does not depend on the crypto crate. That keeps the client state
//! small, auditable, and impossible to accidentally couple to a key format change.

use core::fmt;

/// A 32 byte account identifier.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct AccountId([u8; 32]);

impl AccountId {
    /// Derive the id for a public key.
    pub fn derive(public_key: &[u8]) -> Self {
        let mut hasher = blake3::Hasher::new();
        hasher.update(b"ZERO-CLIENT-v1-ACCOUNT");
        hasher.update(&[0u8]);
        hasher.update(public_key);
        Self(*hasher.finalize().as_bytes())
    }

    /// Build from raw bytes.
    pub fn from_bytes(bytes: &[u8]) -> Option<Self> {
        let array: [u8; 32] = bytes.try_into().ok()?;
        Some(Self(array))
    }

    /// Borrow the raw bytes.
    pub fn as_bytes(&self) -> &[u8; 32] {
        &self.0
    }

    /// Lowercase hex.
    pub fn to_hex(&self) -> String {
        let mut s = String::with_capacity(64);
        for b in &self.0 {
            s.push_str(&format!("{b:02x}"));
        }
        s
    }

    /// Parse from hex.
    pub fn from_hex(s: &str) -> Option<Self> {
        if s.len() != 64 {
            return None;
        }
        let mut out = [0u8; 32];
        let bytes = s.as_bytes();
        for (i, byte) in out.iter_mut().enumerate() {
            let hi = hex_val(bytes[i * 2])?;
            let lo = hex_val(bytes[i * 2 + 1])?;
            *byte = (hi << 4) | lo;
        }
        Some(Self(out))
    }
}

impl fmt::Debug for AccountId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "AccountId({}…)", &self.to_hex()[..8])
    }
}

impl fmt::Display for AccountId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.to_hex())
    }
}

fn hex_val(c: u8) -> Option<u8> {
    match c {
        b'0'..=b'9' => Some(c - b'0'),
        b'a'..=b'f' => Some(c - b'a' + 10),
        b'A'..=b'F' => Some(c - b'A' + 10),
        _ => None,
    }
}

/// Longest public key accepted. The composite signature key is 1984 bytes; the bound is generous
/// but finite, so a hostile peer cannot inflate local storage with one absurd entry.
pub const MAX_PUBLIC_KEY_LEN: usize = 4096;

/// Longest display label accepted, in bytes.
pub const MAX_LABEL_LEN: usize = 64;

/// A followed account.
#[derive(Clone, PartialEq, Eq)]
pub struct AccountRef {
    id: AccountId,
    public_key: Vec<u8>,
    label: String,
}

impl AccountRef {
    /// Build a reference from a public key and a display label.
    ///
    /// The label is for the human reader only. It is not sent anywhere, it is not authenticated
    /// against the key, and a wrong label cannot misdirect a fetch because fetching goes through
    /// the id. It exists so the follow list is readable.
    pub fn new(public_key: Vec<u8>, label: &str) -> Result<Self, AccountError> {
        if public_key.is_empty() {
            return Err(AccountError::EmptyPublicKey);
        }
        if public_key.len() > MAX_PUBLIC_KEY_LEN {
            return Err(AccountError::PublicKeyTooLong(public_key.len()));
        }
        if label.is_empty() {
            return Err(AccountError::EmptyLabel);
        }
        if label.len() > MAX_LABEL_LEN {
            return Err(AccountError::LabelTooLong(label.len()));
        }
        if label.chars().any(|c| c.is_control()) {
            return Err(AccountError::ControlCharacterInLabel);
        }
        let id = AccountId::derive(&public_key);
        Ok(Self {
            id,
            public_key,
            label: label.to_string(),
        })
    }

    /// The account id.
    pub fn id(&self) -> AccountId {
        self.id
    }

    /// The opaque public key, needed to derive relay handles.
    pub fn public_key(&self) -> &[u8] {
        &self.public_key
    }

    /// The display label.
    pub fn label(&self) -> &str {
        &self.label
    }
}

impl fmt::Debug for AccountRef {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "AccountRef({:?}, {})", self.id, self.label)
    }
}

/// Why an account reference could not be built.
#[derive(Debug, PartialEq, Eq)]
pub enum AccountError {
    /// The public key was empty.
    EmptyPublicKey,
    /// The public key exceeded [`MAX_PUBLIC_KEY_LEN`].
    PublicKeyTooLong(usize),
    /// The label was empty.
    EmptyLabel,
    /// The label exceeded [`MAX_LABEL_LEN`].
    LabelTooLong(usize),
    /// The label contained a control character.
    ControlCharacterInLabel,
}

impl fmt::Display for AccountError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            AccountError::EmptyPublicKey => f.write_str("public key must not be empty"),
            AccountError::PublicKeyTooLong(n) => {
                write!(f, "public key of {n} bytes exceeds {MAX_PUBLIC_KEY_LEN}")
            }
            AccountError::EmptyLabel => f.write_str("label must not be empty"),
            AccountError::LabelTooLong(n) => {
                write!(f, "label of {n} bytes exceeds {MAX_LABEL_LEN}")
            }
            AccountError::ControlCharacterInLabel => {
                f.write_str("label must not contain control characters")
            }
        }
    }
}

impl std::error::Error for AccountError {}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn id_is_deterministic_and_key_dependent() {
        let a = AccountId::derive(b"key-one");
        let b = AccountId::derive(b"key-one");
        let c = AccountId::derive(b"key-two");
        assert_eq!(a, b);
        assert_ne!(a, c);
    }

    #[test]
    fn id_roundtrips_through_hex() {
        let id = AccountId::derive(b"key");
        assert_eq!(AccountId::from_hex(&id.to_hex()), Some(id));
        assert_eq!(AccountId::from_hex(&id.to_hex().to_uppercase()), Some(id));
    }

    #[test]
    fn id_roundtrips_through_bytes() {
        let id = AccountId::derive(b"key");
        assert_eq!(AccountId::from_bytes(id.as_bytes()), Some(id));
        assert_eq!(AccountId::from_bytes(&[0u8; 31]), None);
    }

    #[test]
    fn account_ref_exposes_its_parts() {
        let account = AccountRef::new(b"public-key".to_vec(), "amina").unwrap();
        assert_eq!(account.label(), "amina");
        assert_eq!(account.public_key(), b"public-key");
        assert_eq!(account.id(), AccountId::derive(b"public-key"));
    }

    #[test]
    fn empty_public_key_is_rejected() {
        assert_eq!(
            AccountRef::new(Vec::new(), "x").unwrap_err(),
            AccountError::EmptyPublicKey
        );
    }

    #[test]
    fn oversize_public_key_is_rejected() {
        let key = vec![0u8; MAX_PUBLIC_KEY_LEN + 1];
        assert_eq!(
            AccountRef::new(key, "x").unwrap_err(),
            AccountError::PublicKeyTooLong(MAX_PUBLIC_KEY_LEN + 1)
        );
    }

    #[test]
    fn label_bounds_are_enforced() {
        assert_eq!(
            AccountRef::new(b"k".to_vec(), "").unwrap_err(),
            AccountError::EmptyLabel
        );
        let long = "a".repeat(MAX_LABEL_LEN + 1);
        assert!(matches!(
            AccountRef::new(b"k".to_vec(), &long),
            Err(AccountError::LabelTooLong(_))
        ));
        assert!(AccountRef::new(b"k".to_vec(), &"a".repeat(MAX_LABEL_LEN)).is_ok());
    }

    #[test]
    fn control_characters_in_labels_are_rejected() {
        assert_eq!(
            AccountRef::new(b"k".to_vec(), "bad\nlabel").unwrap_err(),
            AccountError::ControlCharacterInLabel
        );
    }

    #[test]
    fn debug_shows_only_an_id_prefix() {
        let account = AccountRef::new(b"k".to_vec(), "amina").unwrap();
        let rendered = format!("{account:?}");
        assert!(rendered.starts_with("AccountRef(AccountId("));
        assert!(rendered.contains("amina"));
    }
}
