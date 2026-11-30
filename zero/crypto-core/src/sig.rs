//! Composite signatures: `Ed25519 || ML-DSA-65`.
//!
//! A signature is valid only if **both** halves verify over the same message. That is the
//! point of a composite scheme: an attacker must break Ed25519 *and* ML-DSA-65 to forge.
//!
//! Hardening applied here, beyond simply calling both libraries:
//!
//! - **Domain binding.** The signed message is `tag || 0x00 || msg`, so a signature made for
//!   one context can never be replayed in another, even with the same key.
//! - **No short circuit.** Both verifiers always run; results are combined with a bitwise
//!   AND, so the timing does not reveal which half failed.
//! - **Fixed layout.** A signature is exactly 3373 bytes (`64 + 3309`), so there is no
//!   ambiguous "which half is missing" encoding an attacker could exploit.
//!
//! Secret keys store the Ed25519 **seed** (32 bytes) rather than the expanded form, which is
//! the canonical representation, and the ML-DSA-65 secret key (4032 bytes).

use crate::constants::{sizes, validate_domain_tag};
use crate::error::{Error, Result};
use ed25519_dalek::{Signature as Ed25519Signature, Signer, SigningKey, VerifyingKey};
use pqcrypto_dilithium::dilithium3;
use pqcrypto_traits::sign::{DetachedSignature as _, PublicKey as _, SecretKey as _};
use rand::rngs::OsRng;
use zeroize::{Zeroize, ZeroizeOnDrop};

/// Separation byte between the domain tag and the message, so `tag="A-B"` with message
/// `"C"` can never collide with `tag="A"` and message `"B-C"`.
const TAG_SEPARATOR: u8 = 0x00;

/// Public key: Ed25519 verifying key (32) then ML-DSA-65 public key (1952).
#[derive(Clone, PartialEq, Eq)]
pub struct CompositeSigPublicKey {
    bytes: [u8; sizes::COMPOSITE_SIG_PK],
}

impl CompositeSigPublicKey {
    /// Parse from the 1984 byte encoding.
    pub fn from_bytes(bytes: &[u8]) -> Result<Self> {
        if bytes.len() != sizes::COMPOSITE_SIG_PK {
            return Err(Error::InvalidKeySize {
                expected: sizes::COMPOSITE_SIG_PK,
                actual: bytes.len(),
            });
        }
        let mut out = [0u8; sizes::COMPOSITE_SIG_PK];
        out.copy_from_slice(bytes);
        Ok(Self { bytes: out })
    }

    /// Serialize to the 1984 byte encoding.
    pub fn as_bytes(&self) -> &[u8; sizes::COMPOSITE_SIG_PK] {
        &self.bytes
    }

    /// The Ed25519 half.
    pub fn ed25519_bytes(&self) -> &[u8] {
        &self.bytes[..sizes::ED25519_PK]
    }

    /// The ML-DSA-65 half.
    pub fn ml_dsa_bytes(&self) -> &[u8] {
        &self.bytes[sizes::ED25519_PK..]
    }
}

impl core::fmt::Debug for CompositeSigPublicKey {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        write!(
            f,
            "CompositeSigPublicKey({})",
            hex(&self.ed25519_bytes()[..8])
        )
    }
}

/// Secret key: Ed25519 seed (32) then ML-DSA-65 secret key (4032). Wiped on drop.
#[derive(Clone, Zeroize, ZeroizeOnDrop)]
pub struct CompositeSigSecretKey {
    bytes: [u8; sizes::COMPOSITE_SIG_SK],
}

impl CompositeSigSecretKey {
    /// Parse from the 4064 byte encoding.
    pub fn from_bytes(bytes: &[u8]) -> Result<Self> {
        if bytes.len() != sizes::COMPOSITE_SIG_SK {
            return Err(Error::InvalidKeySize {
                expected: sizes::COMPOSITE_SIG_SK,
                actual: bytes.len(),
            });
        }
        let mut out = [0u8; sizes::COMPOSITE_SIG_SK];
        out.copy_from_slice(bytes);
        Ok(Self { bytes: out })
    }

    /// Serialize. The caller owns wiping the returned buffer.
    pub fn as_bytes(&self) -> &[u8; sizes::COMPOSITE_SIG_SK] {
        &self.bytes
    }
}

impl core::fmt::Debug for CompositeSigSecretKey {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        f.write_str("CompositeSigSecretKey(<redacted>)")
    }
}

/// A composite signature: Ed25519 signature (64) then ML-DSA-65 signature (3309).
#[derive(Clone, PartialEq, Eq)]
pub struct CompositeSignature {
    bytes: [u8; sizes::COMPOSITE_SIG],
}

impl CompositeSignature {
    /// Parse from the 3373 byte encoding.
    pub fn from_bytes(bytes: &[u8]) -> Result<Self> {
        if bytes.len() != sizes::COMPOSITE_SIG {
            return Err(Error::InvalidSignatureSize {
                expected: sizes::COMPOSITE_SIG,
                actual: bytes.len(),
            });
        }
        let mut out = [0u8; sizes::COMPOSITE_SIG];
        out.copy_from_slice(bytes);
        Ok(Self { bytes: out })
    }

    /// Serialize to the 3373 byte encoding.
    pub fn as_bytes(&self) -> &[u8; sizes::COMPOSITE_SIG] {
        &self.bytes
    }

    /// The Ed25519 half.
    pub fn ed25519_bytes(&self) -> &[u8] {
        &self.bytes[..sizes::ED25519_SIG]
    }

    /// The ML-DSA-65 half.
    pub fn ml_dsa_bytes(&self) -> &[u8] {
        &self.bytes[sizes::ED25519_SIG..]
    }
}

impl core::fmt::Debug for CompositeSignature {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        write!(f, "CompositeSignature({})", hex(&self.ed25519_bytes()[..8]))
    }
}

/// The composite signature scheme.
pub struct CompositeSig;

impl CompositeSig {
    /// Generate a fresh composite key pair.
    ///
    /// Both halves draw from the platform CSPRNG: Ed25519 through `OsRng`, ML-DSA-65 through
    /// PQClean's `randombytes`. There is deliberately no way to inject a different entropy
    /// source, so a caller cannot accidentally weaken key generation.
    pub fn generate() -> (CompositeSigPublicKey, CompositeSigSecretKey) {
        let ed_sk = SigningKey::generate(&mut OsRng);
        let (pq_pk, pq_sk) = dilithium3::keypair();

        let mut pk_bytes = [0u8; sizes::COMPOSITE_SIG_PK];
        pk_bytes[..sizes::ED25519_PK].copy_from_slice(ed_sk.verifying_key().as_bytes());
        pk_bytes[sizes::ED25519_PK..].copy_from_slice(pq_pk.as_bytes());

        let mut sk_bytes = [0u8; sizes::COMPOSITE_SIG_SK];
        sk_bytes[..sizes::ED25519_SEED].copy_from_slice(&ed_sk.to_bytes());
        sk_bytes[sizes::ED25519_SEED..].copy_from_slice(pq_sk.as_bytes());

        (
            CompositeSigPublicKey { bytes: pk_bytes },
            CompositeSigSecretKey { bytes: sk_bytes },
        )
    }

    /// Sign `msg` under `domain`, with both halves over the same bound message.
    pub fn sign(
        domain: &[u8],
        sk: &CompositeSigSecretKey,
        msg: &[u8],
    ) -> Result<CompositeSignature> {
        validate_domain_tag(domain)?;
        let bound = bind(domain, msg);

        let seed = seed_of(sk)?;
        let ed_sk = SigningKey::from_bytes(&seed);
        let ed_sig = ed_sk.sign(&bound);

        let pq_sk = parse_pq_sk(&sk.bytes[sizes::ED25519_SEED..])?;
        let pq_sig = dilithium3::detached_sign(&bound, &pq_sk);

        let mut out = [0u8; sizes::COMPOSITE_SIG];
        out[..sizes::ED25519_SIG].copy_from_slice(&ed_sig.to_bytes());
        out[sizes::ED25519_SIG..].copy_from_slice(pq_sig.as_bytes());
        Ok(CompositeSignature { bytes: out })
    }

    /// Verify a composite signature. Both halves must pass.
    pub fn verify(
        domain: &[u8],
        pk: &CompositeSigPublicKey,
        msg: &[u8],
        sig: &CompositeSignature,
    ) -> Result<()> {
        validate_domain_tag(domain)?;
        let bound = bind(domain, msg);

        // Classical half.
        let ed_pk =
            VerifyingKey::from_bytes(array_ref::<{ sizes::ED25519_PK }>(pk.ed25519_bytes()))
                .map_err(|_| Error::SignatureVerificationFailed)?;
        let ed_sig =
            Ed25519Signature::from_bytes(array_ref::<{ sizes::ED25519_SIG }>(sig.ed25519_bytes()));
        let ed_ok = u8::from(ed_pk.verify_strict(&bound, &ed_sig).is_ok());

        // Post quantum half. Evaluated even when the classical half already failed.
        let pq_pk = parse_pq_pk(pk.ml_dsa_bytes())?;
        let pq_sig =
            dilithium3::DetachedSignature::from_bytes(sig.ml_dsa_bytes()).map_err(|_| {
                Error::InvalidSignatureSize {
                    expected: sizes::ML_DSA_65_SIG,
                    actual: sig.ml_dsa_bytes().len(),
                }
            })?;
        let pq_ok =
            u8::from(dilithium3::verify_detached_signature(&pq_sig, &bound, &pq_pk).is_ok());

        if (ed_ok & pq_ok) == 1 {
            Ok(())
        } else {
            Err(Error::SignatureVerificationFailed)
        }
    }
}

/// The message actually signed: `tag || 0x00 || msg`.
fn bind(domain: &[u8], msg: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(domain.len() + 1 + msg.len());
    out.extend_from_slice(domain);
    out.push(TAG_SEPARATOR);
    out.extend_from_slice(msg);
    out
}

fn seed_of(sk: &CompositeSigSecretKey) -> Result<[u8; sizes::ED25519_SEED]> {
    Ok(*array_ref::<{ sizes::ED25519_SEED }>(
        &sk.bytes[..sizes::ED25519_SEED],
    ))
}

fn parse_pq_pk(bytes: &[u8]) -> Result<dilithium3::PublicKey> {
    dilithium3::PublicKey::from_bytes(bytes).map_err(|_| Error::InvalidKeySize {
        expected: sizes::ML_DSA_65_PK,
        actual: bytes.len(),
    })
}

fn parse_pq_sk(bytes: &[u8]) -> Result<dilithium3::SecretKey> {
    dilithium3::SecretKey::from_bytes(bytes).map_err(|_| Error::InvalidKeySize {
        expected: sizes::ML_DSA_65_SK,
        actual: bytes.len(),
    })
}

fn array_ref<const N: usize>(slice: &[u8]) -> &[u8; N] {
    slice
        .try_into()
        .expect("internal: slice length must match const generic")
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

    fn keypair() -> (CompositeSigPublicKey, CompositeSigSecretKey) {
        CompositeSig::generate()
    }

    #[test]
    fn sign_and_verify() {
        let (pk, sk) = keypair();
        let sig =
            CompositeSig::sign(domain::SIG_IDENTITY_PROOF, &sk, b"proof of identity").unwrap();
        CompositeSig::verify(domain::SIG_IDENTITY_PROOF, &pk, b"proof of identity", &sig).unwrap();
    }

    #[test]
    fn wrong_message_fails() {
        let (pk, sk) = keypair();
        let sig = CompositeSig::sign(domain::SIG_MESSAGE, &sk, b"hello").unwrap();
        assert!(CompositeSig::verify(domain::SIG_MESSAGE, &pk, b"hello!", &sig).is_err());
    }

    #[test]
    fn wrong_domain_fails() {
        let (pk, sk) = keypair();
        let sig = CompositeSig::sign(domain::SIG_MESSAGE, &sk, b"hello").unwrap();
        assert!(CompositeSig::verify(domain::SIG_ENVELOPE, &pk, b"hello", &sig).is_err());
    }

    #[test]
    fn wrong_key_fails() {
        let (_pk, sk) = keypair();
        let (other_pk, _other_sk) = keypair();
        let sig = CompositeSig::sign(domain::SIG_MESSAGE, &sk, b"hello").unwrap();
        assert!(CompositeSig::verify(domain::SIG_MESSAGE, &other_pk, b"hello", &sig).is_err());
    }

    #[test]
    fn tampered_ed25519_half_fails() {
        let (pk, sk) = keypair();
        let sig = CompositeSig::sign(domain::SIG_MESSAGE, &sk, b"hello").unwrap();
        let mut bytes = *sig.as_bytes();
        bytes[0] ^= 0x01;
        let bad = CompositeSignature::from_bytes(&bytes).unwrap();
        assert!(CompositeSig::verify(domain::SIG_MESSAGE, &pk, b"hello", &bad).is_err());
    }

    #[test]
    fn tampered_ml_dsa_half_fails() {
        let (pk, sk) = keypair();
        let sig = CompositeSig::sign(domain::SIG_MESSAGE, &sk, b"hello").unwrap();
        let mut bytes = *sig.as_bytes();
        let i = sizes::ED25519_SIG + 100;
        bytes[i] ^= 0x01;
        let bad = CompositeSignature::from_bytes(&bytes).unwrap();
        assert!(CompositeSig::verify(domain::SIG_MESSAGE, &pk, b"hello", &bad).is_err());
    }

    #[test]
    fn serialization_roundtrip() {
        let (pk, sk) = keypair();
        let sig = CompositeSig::sign(domain::SIG_DEVICE_PROV, &sk, b"device").unwrap();

        assert_eq!(pk.as_bytes().len(), sizes::COMPOSITE_SIG_PK);
        assert_eq!(sk.as_bytes().len(), sizes::COMPOSITE_SIG_SK);
        assert_eq!(sig.as_bytes().len(), sizes::COMPOSITE_SIG);

        let pk2 = CompositeSigPublicKey::from_bytes(pk.as_bytes()).unwrap();
        let sk2 = CompositeSigSecretKey::from_bytes(sk.as_bytes()).unwrap();
        let sig2 = CompositeSignature::from_bytes(sig.as_bytes()).unwrap();

        CompositeSig::verify(domain::SIG_DEVICE_PROV, &pk2, b"device", &sig2).unwrap();
        let sig3 = CompositeSig::sign(domain::SIG_DEVICE_PROV, &sk2, b"device").unwrap();
        CompositeSig::verify(domain::SIG_DEVICE_PROV, &pk2, b"device", &sig3).unwrap();
    }

    #[test]
    fn rejects_wrong_lengths() {
        assert!(CompositeSigPublicKey::from_bytes(&[0u8; 7]).is_err());
        assert!(CompositeSigSecretKey::from_bytes(&[0u8; 7]).is_err());
        assert!(CompositeSignature::from_bytes(&[0u8; 7]).is_err());
    }

    #[test]
    fn invalid_domain_tag_rejected() {
        let (_pk, sk) = keypair();
        assert!(CompositeSig::sign(b"bad tag", &sk, b"x").is_err());
    }

    #[test]
    fn secret_debug_is_redacted() {
        let (_pk, sk) = keypair();
        assert_eq!(format!("{sk:?}"), "CompositeSigSecretKey(<redacted>)");
    }

    #[test]
    fn tag_separator_prevents_collision() {
        // bind("A-B", "C") must differ from bind("A", "B-C").
        assert_ne!(bind(b"A-B", b"C"), bind(b"A", b"B-C"));
    }
}
