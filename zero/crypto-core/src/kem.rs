//! Hybrid post quantum KEM: `X25519 || ML-KEM-768`.
//!
//! Construction (RFC 9180 style DHKEM composed with a lattice KEM):
//!
//! ```text
//! Encapsulate(pk = (pk_x, pk_pq)):
//!     (eph_sk, eph_pk) <- X25519.Generate()
//!     ss_x  <- X25519(eph_sk, pk_x)              // classical half
//!     (ct_pq, ss_pq) <- ML-KEM-768.Encaps(pk_pq) // post quantum half
//!     ss    <- HKDF(ss_x || ss_pq, "ZERO-KDF-v1-KEM-COMBINE")
//!     ct    <- (eph_pk, ct_pq)
//!
//! Decapsulate(sk = (sk_x, sk_pq), ct = (eph_pk, ct_pq)):
//!     ss_x  <- X25519(sk_x, eph_pk)
//!     ss_pq <- ML-KEM-768.Decaps(sk_pq, ct_pq)
//!     ss    <- HKDF(ss_x || ss_pq, "ZERO-KDF-v1-KEM-COMBINE")
//! ```
//!
//! An attacker must break both X25519 and ML-KEM-768 to recover `ss`. Neither half
//! is used on its own: the combine step is mandatory and is not skippable through
//! any public API in this module.

use crate::constants::{domain, sizes};
use crate::error::{Error, Result};
use crate::kdf::combine_secrets;
use ml_kem::{
    kem::{Decapsulate, Encapsulate},
    EncodedSizeUser, KemCore, MlKem768,
};
use rand_core::CryptoRngCore;
use x25519_dalek::{PublicKey as X25519PublicKey, StaticSecret as X25519SecretKey};
use zeroize::{Zeroize, ZeroizeOnDrop};

/// Domain tag binding the classical and post quantum shared secrets together.
pub const KEM_COMBINE_TAG: &[u8] = domain::KDF_KEM_COMBINE;

/// A 32 byte shared secret produced by the hybrid KEM.
///
/// Wiped on drop. Comparison is constant time.
#[derive(Clone, Zeroize, ZeroizeOnDrop)]
pub struct SharedSecret([u8; sizes::HKDF_OUT]);

impl SharedSecret {
    /// Borrow the secret bytes. Callers must not log or copy these casually.
    pub fn as_bytes(&self) -> &[u8; sizes::HKDF_OUT] {
        &self.0
    }

    /// Build a shared secret from raw bytes (32 bytes).
    pub fn from_bytes(bytes: [u8; sizes::HKDF_OUT]) -> Self {
        Self(bytes)
    }
}

impl core::fmt::Debug for SharedSecret {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        f.write_str("SharedSecret(<redacted>)")
    }
}

impl PartialEq for SharedSecret {
    fn eq(&self, other: &Self) -> bool {
        use subtle::ConstantTimeEq;
        self.0.ct_eq(&other.0).into()
    }
}

impl Eq for SharedSecret {}

/// Hybrid encapsulation (public) key: 32 byte X25519 key then the 1184 byte ML-KEM-768 key.
#[derive(Clone, PartialEq, Eq)]
pub struct HybridKemPublicKey {
    bytes: [u8; sizes::HYBRID_KEM_PK],
}

impl HybridKemPublicKey {
    /// Parse a public key from its 1216 byte encoding.
    pub fn from_bytes(bytes: &[u8]) -> Result<Self> {
        if bytes.len() != sizes::HYBRID_KEM_PK {
            return Err(Error::InvalidKeySize {
                expected: sizes::HYBRID_KEM_PK,
                actual: bytes.len(),
            });
        }
        let mut out = [0u8; sizes::HYBRID_KEM_PK];
        out.copy_from_slice(bytes);
        Ok(Self { bytes: out })
    }

    /// Serialize to the 1216 byte encoding.
    pub fn as_bytes(&self) -> &[u8; sizes::HYBRID_KEM_PK] {
        &self.bytes
    }

    /// The X25519 half of the key.
    pub fn x25519_bytes(&self) -> &[u8] {
        &self.bytes[..sizes::X25519_PK]
    }

    /// The ML-KEM-768 half of the key.
    pub fn ml_kem_bytes(&self) -> &[u8] {
        &self.bytes[sizes::X25519_PK..]
    }
}

impl core::fmt::Debug for HybridKemPublicKey {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        write!(
            f,
            "HybridKemPublicKey({})",
            hex_prefix(self.x25519_bytes(), 8)
        )
    }
}

/// Hybrid decapsulation (secret) key: 32 byte X25519 static secret then the 2400 byte
/// ML-KEM-768 decapsulation key. Wiped on drop.
#[derive(Clone, Zeroize, ZeroizeOnDrop)]
pub struct HybridKemSecretKey {
    bytes: [u8; sizes::HYBRID_KEM_SK],
}

impl HybridKemSecretKey {
    /// Parse a secret key from its 2432 byte encoding.
    pub fn from_bytes(bytes: &[u8]) -> Result<Self> {
        if bytes.len() != sizes::HYBRID_KEM_SK {
            return Err(Error::InvalidKeySize {
                expected: sizes::HYBRID_KEM_SK,
                actual: bytes.len(),
            });
        }
        let mut out = [0u8; sizes::HYBRID_KEM_SK];
        out.copy_from_slice(bytes);
        Ok(Self { bytes: out })
    }

    /// Serialize the secret key. Handle with care: the caller owns wiping the buffer.
    pub fn as_bytes(&self) -> &[u8; sizes::HYBRID_KEM_SK] {
        &self.bytes
    }
}

impl core::fmt::Debug for HybridKemSecretKey {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        f.write_str("HybridKemSecretKey(<redacted>)")
    }
}

/// A hybrid KEM ciphertext: the 32 byte ephemeral X25519 public key then the 1088 byte
/// ML-KEM-768 ciphertext.
#[derive(Clone, PartialEq, Eq)]
pub struct HybridKemCiphertext {
    bytes: [u8; sizes::HYBRID_KEM_CT],
}

impl HybridKemCiphertext {
    /// Parse a ciphertext from its 1120 byte encoding.
    pub fn from_bytes(bytes: &[u8]) -> Result<Self> {
        if bytes.len() != sizes::HYBRID_KEM_CT {
            return Err(Error::InvalidCiphertextSize);
        }
        let mut out = [0u8; sizes::HYBRID_KEM_CT];
        out.copy_from_slice(bytes);
        Ok(Self { bytes: out })
    }

    /// Serialize to the 1120 byte encoding.
    pub fn as_bytes(&self) -> &[u8; sizes::HYBRID_KEM_CT] {
        &self.bytes
    }

    /// The X25519 ephemeral public key half.
    pub fn x25519_bytes(&self) -> &[u8] {
        &self.bytes[..sizes::X25519_PK]
    }

    /// The ML-KEM-768 ciphertext half.
    pub fn ml_kem_bytes(&self) -> &[u8] {
        &self.bytes[sizes::X25519_PK..]
    }
}

impl core::fmt::Debug for HybridKemCiphertext {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        write!(
            f,
            "HybridKemCiphertext({})",
            hex_prefix(self.x25519_bytes(), 8)
        )
    }
}

/// The hybrid KEM. Stateless: every operation is a free function over the key types.
pub struct HybridKem;

impl HybridKem {
    /// Generate a fresh hybrid key pair.
    pub fn generate(rng: &mut impl CryptoRngCore) -> (HybridKemPublicKey, HybridKemSecretKey) {
        // X25519 half.
        let x_sk = X25519SecretKey::random_from_rng(&mut *rng);
        let x_pk = X25519PublicKey::from(&x_sk);

        // ML-KEM-768 half.
        let (pq_dk, pq_ek) = MlKem768::generate(&mut *rng);
        let pq_ek_bytes = pq_ek.as_bytes();
        let pq_dk_bytes = pq_dk.as_bytes();

        let mut pk_bytes = [0u8; sizes::HYBRID_KEM_PK];
        pk_bytes[..sizes::X25519_PK].copy_from_slice(x_pk.as_bytes());
        pk_bytes[sizes::X25519_PK..].copy_from_slice(&pq_ek_bytes);

        let mut sk_bytes = [0u8; sizes::HYBRID_KEM_SK];
        sk_bytes[..sizes::X25519_SK].copy_from_slice(&x_sk.to_bytes());
        sk_bytes[sizes::X25519_SK..].copy_from_slice(&pq_dk_bytes);

        (
            HybridKemPublicKey { bytes: pk_bytes },
            HybridKemSecretKey { bytes: sk_bytes },
        )
    }

    /// Encapsulate a shared secret to `pk`.
    pub fn encapsulate(
        pk: &HybridKemPublicKey,
        rng: &mut impl CryptoRngCore,
    ) -> Result<(HybridKemCiphertext, SharedSecret)> {
        // Classical half: ephemeral X25519 against the static public key.
        let eph_sk = X25519SecretKey::random_from_rng(&mut *rng);
        let eph_pk = X25519PublicKey::from(&eph_sk);
        let x25519_pk =
            X25519PublicKey::from(*array_ref::<{ sizes::X25519_PK }>(pk.x25519_bytes()));
        let mut ss_x = eph_sk.diffie_hellman(&x25519_pk).to_bytes();

        // Post quantum half.
        let pq_ek = parse_ml_kem_ek(pk.ml_kem_bytes())?;
        let (ct_pq, ss_pq) = pq_ek
            .encapsulate(&mut *rng)
            .map_err(|_| Error::KemEncapsulationFailed("ML-KEM-768 encapsulation failed".into()))?;

        // Combine: both halves are bound under one domain tag.
        let mut ss = [0u8; sizes::HKDF_OUT];
        let combined = combine_secrets(KEM_COMBINE_TAG, &[&ss_x, ss_pq.as_ref()], &mut ss);
        ss_x.zeroize();
        combined?;

        let mut ct_bytes = [0u8; sizes::HYBRID_KEM_CT];
        ct_bytes[..sizes::X25519_PK].copy_from_slice(eph_pk.as_bytes());
        ct_bytes[sizes::X25519_PK..].copy_from_slice(ct_pq.as_ref());

        Ok((HybridKemCiphertext { bytes: ct_bytes }, SharedSecret(ss)))
    }

    /// Decapsulate the shared secret from `ct` using `sk`.
    pub fn decapsulate(sk: &HybridKemSecretKey, ct: &HybridKemCiphertext) -> Result<SharedSecret> {
        // Classical half.
        let x_sk = X25519SecretKey::from(*array_ref::<{ sizes::X25519_SK }>(
            &sk.bytes[..sizes::X25519_SK],
        ));
        let eph_pk = X25519PublicKey::from(*array_ref::<{ sizes::X25519_PK }>(ct.x25519_bytes()));
        let mut ss_x = x_sk.diffie_hellman(&eph_pk).to_bytes();

        // Post quantum half.
        let pq_dk = parse_ml_kem_dk(&sk.bytes[sizes::X25519_SK..])?;
        let ct_pq = ml_kem::array::Array::try_from(ct.ml_kem_bytes())
            .map_err(|_| Error::InvalidCiphertextSize)?;
        let ss_pq = pq_dk
            .decapsulate(&ct_pq)
            .map_err(|_| Error::KemDecapsulationFailed("ML-KEM-768 decapsulation failed".into()))?;

        let mut ss = [0u8; sizes::HKDF_OUT];
        let combined = combine_secrets(KEM_COMBINE_TAG, &[&ss_x, ss_pq.as_ref()], &mut ss);
        ss_x.zeroize();
        combined?;

        Ok(SharedSecret(ss))
    }
}

type MlKemEk = <MlKem768 as KemCore>::EncapsulationKey;
type MlKemDk = <MlKem768 as KemCore>::DecapsulationKey;

fn parse_ml_kem_ek(bytes: &[u8]) -> Result<MlKemEk> {
    let encoded = ml_kem::array::Array::try_from(bytes).map_err(|_| Error::InvalidKeySize {
        expected: sizes::ML_KEM_768_PK,
        actual: bytes.len(),
    })?;
    Ok(MlKemEk::from_bytes(&encoded))
}

fn parse_ml_kem_dk(bytes: &[u8]) -> Result<MlKemDk> {
    let encoded = ml_kem::array::Array::try_from(bytes).map_err(|_| Error::InvalidKeySize {
        expected: sizes::ML_KEM_768_SK,
        actual: bytes.len(),
    })?;
    Ok(MlKemDk::from_bytes(&encoded))
}

/// Copy a fixed size array out of a slice, panicking only on a length bug in this crate
/// (every call site slices a buffer whose length is statically known).
fn array_ref<const N: usize>(slice: &[u8]) -> &[u8; N] {
    slice
        .try_into()
        .expect("internal: slice length must match const generic")
}

fn hex_prefix(bytes: &[u8], n: usize) -> String {
    let mut s = String::with_capacity(n * 2);
    for b in bytes.iter().take(n) {
        s.push_str(&format!("{b:02x}"));
    }
    s
}

#[cfg(test)]
mod tests {
    use super::*;
    use rand::rngs::OsRng;

    #[test]
    fn roundtrip_matches() {
        let mut rng = OsRng;
        let (pk, sk) = HybridKem::generate(&mut rng);
        let (ct, ss_a) = HybridKem::encapsulate(&pk, &mut rng).unwrap();
        let ss_b = HybridKem::decapsulate(&sk, &ct).unwrap();
        assert_eq!(ss_a, ss_b);
    }

    #[test]
    fn distinct_encapsulations_differ() {
        let mut rng = OsRng;
        let (pk, _sk) = HybridKem::generate(&mut rng);
        let (ct_a, ss_a) = HybridKem::encapsulate(&pk, &mut rng).unwrap();
        let (ct_b, ss_b) = HybridKem::encapsulate(&pk, &mut rng).unwrap();
        assert_ne!(ct_a, ct_b);
        assert_ne!(ss_a, ss_b);
    }

    #[test]
    fn wrong_key_does_not_recover() {
        let mut rng = OsRng;
        let (pk, _sk) = HybridKem::generate(&mut rng);
        let (_pk2, sk2) = HybridKem::generate(&mut rng);
        let (ct, ss_a) = HybridKem::encapsulate(&pk, &mut rng).unwrap();
        // Decapsulating with the wrong key must either fail or yield a different secret.
        if let Ok(ss_b) = HybridKem::decapsulate(&sk2, &ct) {
            assert_ne!(ss_a, ss_b);
        }
    }

    #[test]
    fn tampered_classical_half_changes_secret() {
        let mut rng = OsRng;
        let (pk, sk) = HybridKem::generate(&mut rng);
        let (ct, ss_a) = HybridKem::encapsulate(&pk, &mut rng).unwrap();

        let mut bad = *ct.as_bytes();
        bad[0] ^= 0x01;
        let ct_bad = HybridKemCiphertext::from_bytes(&bad).unwrap();

        // A different ephemeral public key yields a different classical shared secret,
        // so the combined secret must differ (ML-KEM decapsulation still succeeds because
        // the PQ ciphertext is untouched, which is exactly the hybrid guarantee we want).
        let ss_b = HybridKem::decapsulate(&sk, &ct_bad).unwrap();
        assert_ne!(ss_a, ss_b);
    }

    #[test]
    fn serialization_roundtrip() {
        let mut rng = OsRng;
        let (pk, sk) = HybridKem::generate(&mut rng);
        let (ct, _ss) = HybridKem::encapsulate(&pk, &mut rng).unwrap();

        assert_eq!(pk.as_bytes().len(), sizes::HYBRID_KEM_PK);
        assert_eq!(sk.as_bytes().len(), sizes::HYBRID_KEM_SK);
        assert_eq!(ct.as_bytes().len(), sizes::HYBRID_KEM_CT);

        let pk2 = HybridKemPublicKey::from_bytes(pk.as_bytes()).unwrap();
        let sk2 = HybridKemSecretKey::from_bytes(sk.as_bytes()).unwrap();
        let ct2 = HybridKemCiphertext::from_bytes(ct.as_bytes()).unwrap();
        assert_eq!(pk, pk2);
        assert_eq!(ct, ct2);

        let (ct3, ss3) = HybridKem::encapsulate(&pk2, &mut rng).unwrap();
        let ss4 = HybridKem::decapsulate(&sk2, &ct3).unwrap();
        assert_eq!(ss3, ss4);
        let _ = ct2;
    }

    #[test]
    fn declared_sizes_match_the_library() {
        // Guards against a ml-kem upgrade silently changing an encoded size.
        let mut rng = OsRng;
        let (pk, sk) = HybridKem::generate(&mut rng);
        let (ct, _ss) = HybridKem::encapsulate(&pk, &mut rng).unwrap();
        assert_eq!(pk.ml_kem_bytes().len(), sizes::ML_KEM_768_PK);
        assert_eq!(sk.as_bytes().len() - sizes::X25519_SK, sizes::ML_KEM_768_SK);
        assert_eq!(ct.ml_kem_bytes().len(), sizes::ML_KEM_768_CT);
    }

    #[test]
    fn rejects_wrong_lengths() {
        assert!(HybridKemPublicKey::from_bytes(&[0u8; 10]).is_err());
        assert!(HybridKemSecretKey::from_bytes(&[0u8; 10]).is_err());
        assert!(HybridKemCiphertext::from_bytes(&[0u8; 10]).is_err());
    }

    #[test]
    fn debug_does_not_leak_secret() {
        let mut rng = OsRng;
        let (_pk, sk) = HybridKem::generate(&mut rng);
        let rendered = format!("{sk:?}");
        assert_eq!(rendered, "HybridKemSecretKey(<redacted>)");
    }
}
