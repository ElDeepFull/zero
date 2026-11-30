//! Authenticated encryption: ChaCha20-Poly1305 with domain bound associated data.
//!
//! The domain separation tag is **mandatory and part of the API**: it is mixed into the
//! associated data as `tag || aad`. A ciphertext sealed for `ZERO-AEAD-v1-MSG-ENCRYPT`
//! therefore cannot be opened under `ZERO-AEAD-v1-STORAGE-ENCRYPT`, even with the same key.
//! There is no public entry point that omits the tag.
//!
//! Nonce policy:
//! - Session messages (Double Ratchet) use a **fresh message key per message**, so the
//!   nonce is allowed to be all zeros; see [`Nonce::ZERO`].
//! - Long lived keys (storage, notifications) **must** use random 96 bit nonces from
//!   [`Nonce::random`]. With 96 bit random nonces the safe limit is about 2^32 messages
//!   per key, far above what a single storage key will ever see.
//!
//! Never reuse a `(key, nonce)` pair with different plaintexts: that breaks confidentiality
//! and authenticity for ChaCha20-Poly1305.

use crate::constants::{sizes, validate_domain_tag};
use crate::error::{Error, Result};
use ::aead::{Aead as _, Payload};
use chacha20poly1305::{ChaCha20Poly1305, KeyInit, Nonce as ChaChaNonce};
use rand_core::CryptoRngCore;
use zeroize::{Zeroize, ZeroizeOnDrop};

/// A 256 bit AEAD key. Wiped on drop, never printed.
#[derive(Clone, Zeroize, ZeroizeOnDrop)]
pub struct AeadKey([u8; sizes::AEAD_KEY]);

impl AeadKey {
    /// Build a key from exactly 32 bytes.
    pub fn from_bytes(bytes: &[u8]) -> Result<Self> {
        if bytes.len() != sizes::AEAD_KEY {
            return Err(Error::InvalidKeySize {
                expected: sizes::AEAD_KEY,
                actual: bytes.len(),
            });
        }
        let mut out = [0u8; sizes::AEAD_KEY];
        out.copy_from_slice(bytes);
        Ok(Self(out))
    }

    /// Generate a fresh key from a CSPRNG.
    pub fn generate(rng: &mut impl CryptoRngCore) -> Self {
        let mut bytes = [0u8; sizes::AEAD_KEY];
        rng.fill_bytes(&mut bytes);
        Self(bytes)
    }

    /// Borrow the raw key bytes. Callers must not log them.
    pub fn as_bytes(&self) -> &[u8; sizes::AEAD_KEY] {
        &self.0
    }
}

impl core::fmt::Debug for AeadKey {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        f.write_str("AeadKey(<redacted>)")
    }
}

/// A 96 bit nonce.
#[derive(Clone, Copy, PartialEq, Eq)]
pub struct Nonce([u8; sizes::AEAD_NONCE]);

impl Nonce {
    /// The all zero nonce. Only valid when the key is used for exactly one message
    /// (Double Ratchet message keys are single use, so this is the normal case there).
    pub const ZERO: Nonce = Nonce([0u8; sizes::AEAD_NONCE]);

    /// Build a nonce from exactly 12 bytes.
    pub fn from_bytes(bytes: &[u8]) -> Result<Self> {
        if bytes.len() != sizes::AEAD_NONCE {
            return Err(Error::InvalidNonceSize {
                expected: sizes::AEAD_NONCE,
                actual: bytes.len(),
            });
        }
        let mut out = [0u8; sizes::AEAD_NONCE];
        out.copy_from_slice(bytes);
        Ok(Self(out))
    }

    /// Random nonce for long lived keys.
    pub fn random(rng: &mut impl CryptoRngCore) -> Self {
        let mut out = [0u8; sizes::AEAD_NONCE];
        rng.fill_bytes(&mut out);
        Self(out)
    }

    /// Borrow the nonce bytes.
    pub fn as_bytes(&self) -> &[u8; sizes::AEAD_NONCE] {
        &self.0
    }
}

impl core::fmt::Debug for Nonce {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        write!(f, "Nonce({})", hex(&self.0))
    }
}

/// ChaCha20-Poly1305 AEAD. Stateless: the key and nonce are explicit arguments.
pub struct Aead;

impl Aead {
    /// Encrypt `plaintext`, authenticating `aad` and the domain tag.
    ///
    /// Returns `nonce || ciphertext || tag`, so the nonce travels with the ciphertext.
    pub fn seal(
        domain: &[u8],
        key: &AeadKey,
        nonce: &Nonce,
        plaintext: &[u8],
        aad: &[u8],
    ) -> Result<Vec<u8>> {
        validate_domain_tag(domain)?;
        let cipher = ChaCha20Poly1305::new_from_slice(&key.0)
            .map_err(|e| Error::EncryptionFailed(e.to_string()))?;

        let bound_aad = bind(domain, aad);
        let nonce_ga = ChaChaNonce::from_slice(&nonce.0);
        let body = cipher
            .encrypt(
                nonce_ga,
                Payload {
                    msg: plaintext,
                    aad: &bound_aad,
                },
            )
            .map_err(|e| Error::EncryptionFailed(e.to_string()))?;

        let mut out = Vec::with_capacity(sizes::AEAD_NONCE + body.len());
        out.extend_from_slice(&nonce.0);
        out.extend_from_slice(&body);
        Ok(out)
    }

    /// Decrypt and authenticate `sealed` (as produced by [`Aead::seal`]).
    pub fn open(domain: &[u8], key: &AeadKey, sealed: &[u8], aad: &[u8]) -> Result<Vec<u8>> {
        validate_domain_tag(domain)?;
        if sealed.len() < sizes::AEAD_NONCE + sizes::AEAD_TAG {
            return Err(Error::InvalidCiphertextSize);
        }
        let (nonce_bytes, body) = sealed.split_at(sizes::AEAD_NONCE);
        let nonce = Nonce::from_bytes(nonce_bytes)?;

        let cipher =
            ChaCha20Poly1305::new_from_slice(&key.0).map_err(|_e| Error::DecryptionFailed)?;
        let bound_aad = bind(domain, aad);

        cipher
            .decrypt(
                ChaChaNonce::from_slice(nonce.as_bytes()),
                Payload {
                    msg: body,
                    aad: &bound_aad,
                },
            )
            .map_err(|_| Error::DecryptionFailed)
    }
}

/// `tag || aad`: the tag always prefixes so that it cannot be confused with caller data.
fn bind(domain: &[u8], aad: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(domain.len() + 1 + aad.len());
    out.extend_from_slice(domain);
    out.push(0);
    out.extend_from_slice(aad);
    out
}

fn hex(bytes: &[u8]) -> String {
    let mut s = String::with_capacity(bytes.len() * 2);
    for b in bytes {
        s.push_str(&format!("{b:02x}"));
    }
    s
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::constants::domain;
    use rand::rngs::OsRng;

    fn key() -> AeadKey {
        AeadKey::generate(&mut OsRng)
    }

    #[test]
    fn roundtrip() {
        let k = key();
        let nonce = Nonce::random(&mut OsRng);
        let sealed =
            Aead::seal(domain::AEAD_MSG_ENCRYPT, &k, &nonce, b"hello zero", b"meta").unwrap();
        let opened = Aead::open(domain::AEAD_MSG_ENCRYPT, &k, &sealed, b"meta").unwrap();
        assert_eq!(opened, b"hello zero");
    }

    #[test]
    fn empty_plaintext_roundtrips() {
        let k = key();
        let nonce = Nonce::random(&mut OsRng);
        let sealed = Aead::seal(domain::AEAD_MSG_ENCRYPT, &k, &nonce, b"", b"").unwrap();
        let opened = Aead::open(domain::AEAD_MSG_ENCRYPT, &k, &sealed, b"").unwrap();
        assert!(opened.is_empty());
    }

    #[test]
    fn zero_nonce_works_for_single_use_keys() {
        let k = key();
        let sealed = Aead::seal(domain::AEAD_MSG_ENCRYPT, &k, &Nonce::ZERO, b"m", b"").unwrap();
        assert_eq!(
            Aead::open(domain::AEAD_MSG_ENCRYPT, &k, &sealed, b"").unwrap(),
            b"m"
        );
    }

    #[test]
    fn tampered_ciphertext_fails() {
        let k = key();
        let nonce = Nonce::random(&mut OsRng);
        let mut sealed = Aead::seal(domain::AEAD_MSG_ENCRYPT, &k, &nonce, b"hello", b"").unwrap();
        let last = sealed.len() - 1;
        sealed[last] ^= 0x01;
        assert!(Aead::open(domain::AEAD_MSG_ENCRYPT, &k, &sealed, b"").is_err());
    }

    #[test]
    fn wrong_domain_tag_fails() {
        let k = key();
        let nonce = Nonce::random(&mut OsRng);
        let sealed = Aead::seal(domain::AEAD_MSG_ENCRYPT, &k, &nonce, b"secret", b"").unwrap();
        // Same key, same nonce, different context: must not open.
        assert!(Aead::open(domain::AEAD_STORAGE_ENCRYPT, &k, &sealed, b"").is_err());
    }

    #[test]
    fn wrong_aad_fails() {
        let k = key();
        let nonce = Nonce::random(&mut OsRng);
        let sealed = Aead::seal(domain::AEAD_MSG_ENCRYPT, &k, &nonce, b"secret", b"a").unwrap();
        assert!(Aead::open(domain::AEAD_MSG_ENCRYPT, &k, &sealed, b"b").is_err());
    }

    #[test]
    fn wrong_key_fails() {
        let nonce = Nonce::random(&mut OsRng);
        let sealed = Aead::seal(domain::AEAD_MSG_ENCRYPT, &key(), &nonce, b"secret", b"").unwrap();
        assert!(Aead::open(domain::AEAD_MSG_ENCRYPT, &key(), &sealed, b"").is_err());
    }

    #[test]
    fn invalid_domain_tag_is_rejected() {
        let k = key();
        let nonce = Nonce::random(&mut OsRng);
        assert!(Aead::seal(b"not-a-tag", &k, &nonce, b"x", b"").is_err());
    }

    #[test]
    fn truncated_ciphertext_fails() {
        let k = key();
        assert!(Aead::open(domain::AEAD_MSG_ENCRYPT, &k, &[0u8; 8], b"").is_err());
    }

    #[test]
    fn nonce_travels_with_ciphertext() {
        let k = key();
        let nonce = Nonce::random(&mut OsRng);
        let sealed = Aead::seal(domain::AEAD_MSG_ENCRYPT, &k, &nonce, b"x", b"").unwrap();
        assert_eq!(&sealed[..sizes::AEAD_NONCE], nonce.as_bytes());
    }

    #[test]
    fn key_debug_is_redacted() {
        assert_eq!(format!("{:?}", key()), "AeadKey(<redacted>)");
    }

    #[test]
    fn one_megabyte_roundtrip() {
        let k = key();
        let nonce = Nonce::random(&mut OsRng);
        let big = vec![0xABu8; 1024 * 1024];
        let sealed = Aead::seal(domain::AEAD_STORAGE_ENCRYPT, &k, &nonce, &big, b"").unwrap();
        let opened = Aead::open(domain::AEAD_STORAGE_ENCRYPT, &k, &sealed, b"").unwrap();
        assert_eq!(opened, big);
    }
}
