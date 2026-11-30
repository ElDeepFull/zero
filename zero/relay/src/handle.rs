//! Capability handles.
//!
//! A handle is the only name a relay knows. It is a 32 byte hash derived by the client, usually
//! from `(purpose, account public key, epoch)`, or from an opaque rotating delivery tag for DM
//! inboxes. The relay cannot invert it, cannot link two handles to one user, and cannot enumerate
//! handles it was not given.

use core::fmt;
use zeroize::Zeroizing;

/// A 32 byte opaque storage capability.
#[derive(Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct Handle([u8; 32]);

impl Handle {
    /// Build a handle from exactly 32 bytes.
    pub fn from_bytes(bytes: &[u8]) -> Result<Self, HandleError> {
        if bytes.len() != 32 {
            return Err(HandleError::WrongLength(bytes.len()));
        }
        let mut out = [0u8; 32];
        out.copy_from_slice(bytes);
        Ok(Self(out))
    }

    /// Derive a handle from a purpose tag and parts.
    ///
    /// The purpose tag is mandatory: without it, two different use cases could derive the same
    /// handle for the same inputs and collide in storage.
    pub fn derive(purpose: &[u8], parts: &[&[u8]]) -> Self {
        let mut hasher = blake3::Hasher::new();
        hasher.update(purpose);
        hasher.update(&[0u8]);
        for part in parts {
            hasher.update(&(part.len() as u32).to_be_bytes());
            hasher.update(part);
        }
        Self(*hasher.finalize().as_bytes())
    }

    /// Borrow the raw bytes.
    pub fn as_bytes(&self) -> &[u8; 32] {
        &self.0
    }

    /// Lowercase hex, for logs the operator keeps outside this crate and for test failures.
    pub fn to_hex(&self) -> String {
        let mut s = String::with_capacity(64);
        for b in &self.0 {
            s.push_str(&format!("{b:02x}"));
        }
        s
    }

    /// Parse from lowercase or uppercase hex.
    pub fn from_hex(s: &str) -> Result<Self, HandleError> {
        if s.len() != 64 {
            return Err(HandleError::WrongLength(s.len() / 2));
        }
        let mut out = [0u8; 32];
        let bytes = s.as_bytes();
        for (i, byte) in out.iter_mut().enumerate() {
            let hi = hex_val(bytes[i * 2]).ok_or(HandleError::NotHex)?;
            let lo = hex_val(bytes[i * 2 + 1]).ok_or(HandleError::NotHex)?;
            *byte = (hi << 4) | lo;
        }
        Ok(Self(out))
    }
}

impl fmt::Debug for Handle {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        // Short prefix only: enough to correlate a test failure, too little to be a log of what
        // an operator fetched.
        write!(f, "Handle({}…)", &self.to_hex()[..8])
    }
}

impl fmt::Display for Handle {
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

/// Why a handle could not be built or parsed.
#[derive(Debug, PartialEq, Eq)]
pub enum HandleError {
    /// The byte string was not 32 bytes.
    WrongLength(usize),
    /// The string contained a non hex character.
    NotHex,
}

impl fmt::Display for HandleError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            HandleError::WrongLength(n) => write!(f, "a handle is 32 bytes, got {n}"),
            HandleError::NotHex => f.write_str("handle hex contains a non hex character"),
        }
    }
}

impl std::error::Error for HandleError {}

/// A rotating DM delivery tag, before it is hashed into a handle.
///
/// Recipients publish these tags inside their encrypted profile bundle to their correspondents.
/// Because a tag is random rather than derived from a public key, a relay cannot compute an
/// inbox handle from a username, and therefore cannot enumerate who receives direct messages.
pub fn derive_inbox_handle(delivery_tag: &[u8; 32]) -> Handle {
    // The tag is secret-ish material, so it is copied into a wiping buffer before hashing.
    let secret = Zeroizing::new(*delivery_tag);
    Handle::derive(b"ZERO-RELAY-v1-INBOX", &[&secret[..]])
}

/// The public bundle handle for an author's epoch window.
pub fn derive_public_handle(account_public_key: &[u8], epoch: u64) -> Handle {
    Handle::derive(
        b"ZERO-RELAY-v1-PUBLIC",
        &[account_public_key, &epoch.to_be_bytes()],
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn handles_roundtrip_through_hex() {
        let h = Handle::derive(b"ZERO-RELAY-v1-PUBLIC", &[b"acct", b"epoch"]);
        assert_eq!(Handle::from_hex(&h.to_hex()).unwrap(), h);
    }

    #[test]
    fn uppercase_hex_is_accepted() {
        let h = Handle::derive(b"ZERO-RELAY-v1-PUBLIC", &[b"a"]);
        assert_eq!(Handle::from_hex(&h.to_hex().to_uppercase()).unwrap(), h);
    }

    #[test]
    fn wrong_lengths_are_rejected() {
        assert_eq!(
            Handle::from_bytes(&[0u8; 31]),
            Err(HandleError::WrongLength(31))
        );
        assert!(Handle::from_hex("abcd").is_err());
    }

    #[test]
    fn non_hex_is_rejected() {
        assert_eq!(Handle::from_hex(&"zz".repeat(32)), Err(HandleError::NotHex));
    }

    #[test]
    fn purpose_separates_handles() {
        let a = Handle::derive(b"ZERO-RELAY-v1-PUBLIC", &[b"x"]);
        let b = Handle::derive(b"ZERO-RELAY-v1-INBOX", &[b"x"]);
        assert_ne!(a, b);
    }

    #[test]
    fn parts_are_length_prefixed() {
        // Without length prefixes, ["ab","c"] and ["a","bc"] would collide.
        let a = Handle::derive(b"ZERO-RELAY-v1-PUBLIC", &[b"ab", b"c"]);
        let b = Handle::derive(b"ZERO-RELAY-v1-PUBLIC", &[b"a", b"bc"]);
        assert_ne!(a, b);
    }

    #[test]
    fn public_handle_depends_on_epoch() {
        let a = derive_public_handle(b"acct", 1);
        let b = derive_public_handle(b"acct", 2);
        assert_ne!(a, b);
    }

    #[test]
    fn debug_shows_only_a_prefix() {
        let h = Handle::derive(b"ZERO-RELAY-v1-PUBLIC", &[b"acct"]);
        let rendered = format!("{h:?}");
        assert_eq!(rendered.len(), "Handle(…)".len() + 8);
    }
}
