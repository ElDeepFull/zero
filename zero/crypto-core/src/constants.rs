//! Domain separation tags and primitive constants
//!
//! Every cryptographic operation MUST use the appropriate domain separation tag.
//! Tags are ASCII, uppercase, versioned, and prepended to inputs (or used as HKDF info).

use crate::error::Result;

/// Domain separation tags for all cryptographic operations.
///
/// Each constant is the literal tag it validates, so the names document themselves.
#[allow(missing_docs)]
pub mod domain {
    // AEAD contexts
    pub const AEAD_MSG_ENCRYPT: &[u8] = b"ZERO-AEAD-v1-MSG-ENCRYPT";
    pub const AEAD_MSG_DECRYPT: &[u8] = b"ZERO-AEAD-v1-MSG-DECRYPT";
    pub const AEAD_STORAGE_ENCRYPT: &[u8] = b"ZERO-AEAD-v1-STORAGE-ENCRYPT";
    pub const AEAD_STORAGE_DECRYPT: &[u8] = b"ZERO-AEAD-v1-STORAGE-DECRYPT";
    pub const AEAD_NOTIFICATION_ENCRYPT: &[u8] = b"ZERO-AEAD-v1-NOTIF-ENCRYPT";
    pub const AEAD_NOTIFICATION_DECRYPT: &[u8] = b"ZERO-AEAD-v1-NOTIF-DECRYPT";
    pub const AEAD_PSI_ENCRYPT: &[u8] = b"ZERO-AEAD-v1-PSI-ENCRYPT";
    pub const AEAD_PSI_DECRYPT: &[u8] = b"ZERO-AEAD-v1-PSI-DECRYPT";
    pub const AEAD_BACKUP_SHARD: &[u8] = b"ZERO-AEAD-v1-BACKUP-SHARD";

    // KEM contexts
    pub const KEM_X3DH_INIT: &[u8] = b"ZERO-KEM-v1-X3DH-INIT";
    pub const KEM_X3DH_RESP: &[u8] = b"ZERO-KEM-v1-X3DH-RESP";
    pub const KEM_RATCHET_STEP: &[u8] = b"ZERO-KEM-v1-RATCHET-STEP";
    pub const KEM_PSI_SERVER: &[u8] = b"ZERO-KEM-v1-PSI-SERVER";

    // Signature contexts
    pub const SIG_IDENTITY_PROOF: &[u8] = b"ZERO-SIG-v1-IDENTITY-PROOF";
    pub const SIG_PREKEY_BUNDLE: &[u8] = b"ZERO-SIG-v1-PREKEY-BUNDLE";
    pub const SIG_DEVICE_PROV: &[u8] = b"ZERO-SIG-v1-DEVICE-PROV";
    pub const SIG_PROVISIONING_CERT: &[u8] = b"ZERO-SIG-v1-PROVISIONING-CERT";
    pub const SIG_MESSAGE: &[u8] = b"ZERO-SIG-v1-MESSAGE";
    pub const SIG_ENVELOPE: &[u8] = b"ZERO-SIG-v1-ENVELOPE";
    pub const SIG_PSI_ROTATION: &[u8] = b"ZERO-SIG-v1-PSI-ROTATION";

    // KDF contexts
    pub const KDF_KEM_COMBINE: &[u8] = b"ZERO-KDF-v1-KEM-COMBINE";
    pub const KDF_X3DH_SESSION: &[u8] = b"ZERO-KDF-v1-X3DH-SESSION";
    pub const KDF_RATCHET_CK: &[u8] = b"ZERO-KDF-v1-RATCHET-CK";
    pub const KDF_RATCHET_RK: &[u8] = b"ZERO-KDF-v1-RATCHET-RK";
    pub const KDF_DEVICE_PROV: &[u8] = b"ZERO-KDF-v1-DEVICE-PROV";
    pub const KDF_BACKUP_RECOVERY: &[u8] = b"ZERO-KDF-v1-BACKUP-RECOVERY";
    pub const KDF_PSI_CLIENT: &[u8] = b"ZERO-KDF-v1-PSI-CLIENT";
    pub const KDF_PSI_SERVER: &[u8] = b"ZERO-KDF-v1-PSI-SERVER";

    // VRF contexts
    pub const VRF_USERNAME_PROOF: &[u8] = b"ZERO-VRF-v1-USERNAME-PROOF";
    pub const VRF_CLIENT_ID: &[u8] = b"ZERO-VRF-v1-CLIENT-ID";
    pub const VRF_PSI_BLIND: &[u8] = b"ZERO-VRF-v1-PSI-BLIND";

    // PSI contexts
    pub const PSI_OPPRF_EVAL: &[u8] = b"ZERO-PSI-v1-OPPRF-EVAL";
    pub const PSI_BLIND: &[u8] = b"ZERO-PSI-v1-BLIND";
    pub const PSI_UNBLIND: &[u8] = b"ZERO-PSI-v1-UNBLIND";
}

/// Primitive algorithm identifiers, used in specs and in the wire `PrimitiveSuite`.
#[allow(missing_docs)]
pub mod algo {
    pub const AEAD: &str = "ChaCha20-Poly1305";
    pub const KEM: &str = "X25519||ML-KEM-768";
    pub const SIGNATURE: &str = "Ed25519||ML-DSA-65";
    pub const HASH: &str = "BLAKE3";
    pub const KDF: &str = "HKDF-SHA256";
    pub const VRF: &str = "ECVRF-EDWARDS25519-SHA512-TAI";
    pub const PSI: &str = "OPRF-ristretto255-SHA512";
}

/// Key and ciphertext sizes in bytes.
///
/// The names state the algorithm and the size, so they document themselves.
#[allow(missing_docs)]
pub mod sizes {
    // X25519
    pub const X25519_PK: usize = 32;
    pub const X25519_SK: usize = 32;
    pub const X25519_SHARED: usize = 32;

    // ML-KEM-768 (Kyber768)
    pub const ML_KEM_768_PK: usize = 1184;
    pub const ML_KEM_768_SK: usize = 2400;
    pub const ML_KEM_768_CT: usize = 1088;
    pub const ML_KEM_768_SS: usize = 32;

    // Hybrid KEM
    pub const HYBRID_KEM_PK: usize = X25519_PK + ML_KEM_768_PK; // 1216
    pub const HYBRID_KEM_SK: usize = X25519_SK + ML_KEM_768_SK; // 2432
    pub const HYBRID_KEM_CT: usize = X25519_SHARED + ML_KEM_768_CT; // 1120

    // Ed25519
    pub const ED25519_PK: usize = 32;
    /// Expanded secret key form. Reference only: we store and serialize the seed.
    pub const ED25519_SK: usize = 64;
    /// The canonical secret we store: the 32 byte seed.
    pub const ED25519_SEED: usize = 32;
    pub const ED25519_SIG: usize = 64;

    // ML-DSA-65 (Dilithium3, FIPS 204). Taken from the PQClean build so the two can never
    // drift: an upgrade that changes a size breaks the build instead of the wire format.
    pub const ML_DSA_65_PK: usize =
        pqcrypto_dilithium::ffi::PQCLEAN_DILITHIUM3_CLEAN_CRYPTO_PUBLICKEYBYTES;
    pub const ML_DSA_65_SK: usize =
        pqcrypto_dilithium::ffi::PQCLEAN_DILITHIUM3_CLEAN_CRYPTO_SECRETKEYBYTES;
    pub const ML_DSA_65_SIG: usize = pqcrypto_dilithium::ffi::PQCLEAN_DILITHIUM3_CLEAN_CRYPTO_BYTES;

    // Composite Signature: Ed25519 || ML-DSA-65
    pub const COMPOSITE_SIG_PK: usize = ED25519_PK + ML_DSA_65_PK; // 1984
    pub const COMPOSITE_SIG_SK: usize = ED25519_SEED + ML_DSA_65_SK; // 4064
    pub const COMPOSITE_SIG: usize = ED25519_SIG + ML_DSA_65_SIG; // 3373

    // AEAD (ChaCha20-Poly1305)
    pub const AEAD_KEY: usize = 32;
    pub const AEAD_NONCE: usize = 12;
    pub const AEAD_TAG: usize = 16;

    // Hash / KDF
    pub const BLAKE3_OUT: usize = 32;
    pub const HKDF_OUT: usize = 32;

    // VRF (ECVRF-ristretto255)
    pub const VRF_PK: usize = 32;
    pub const VRF_SK: usize = 32;
    pub const VRF_OUTPUT: usize = 64;
    pub const VRF_PROOF: usize = 64;

    // PSI (OPPRF-ristretto255)
    pub const PSI_ELEMENT: usize = 32; // ristretto255 scalar/point

    // Shamir Secret Sharing (3-of-5)
    pub const SHAMIR_TOTAL: usize = 5;
    pub const SHAMIR_THRESHOLD: usize = 3;
    pub const SHAMIR_SHARE: usize = 32; // 256-bit field
}

/// Protocol wide limits and counters.
#[allow(missing_docs)]
pub mod protocol {
    pub const VERSION: u32 = 1;
    pub const MIN_VERSION: u32 = 1;
    pub const MAX_MESSAGE_SIZE: usize = 16 * 1024 * 1024; // 16 MB
    pub const MAX_PROTOBUF_DEPTH: usize = 64;

    // PSI batch limits
    pub const PSI_MIN_BATCH: usize = 100;
    pub const PSI_MAX_BATCH: usize = 1000;

    // Prekey bundle
    pub const OPK_BATCH_SIZE: usize = 100;
    pub const SPK_ROTATION_DAYS: u64 = 7;
    pub const OPK_REFILL_THRESHOLD: usize = 20;

    // Ratchet
    pub const MAX_SKIP_MESSAGES: usize = 1000; // Max message gap before forced ratchet
    pub const RATCHET_FORCE_STEP: usize = 100; // Force DH ratchet every N messages
}

/// Validates a domain separation tag format
pub fn validate_domain_tag(tag: &[u8]) -> Result<()> {
    if tag.is_empty() {
        return Err(crate::error::Error::InvalidDomainTag("empty tag".into()));
    }
    // Tags are ASCII, upper case, versioned (spec 0001). Every '-' separated segment is either
    // an upper case word (A-Z, 0-9, '_') or the version marker "v" followed by digits, which is
    // the only place a lower case letter may appear. Example: ZERO-AEAD-v1-MSG-ENCRYPT.
    // One spelling per context: "ZERO-AEAD-v1-msg-encrypt" is rejected, not a second valid tag.
    let tag_str = std::str::from_utf8(tag)
        .map_err(|_| crate::error::Error::InvalidDomainTag("non-ASCII tag".into()))?;
    let is_word = |s: &str| {
        !s.is_empty()
            && s.bytes()
                .all(|b| b.is_ascii_uppercase() || b.is_ascii_digit() || b == b'_')
    };
    let is_version = |s: &str| {
        s.len() > 1 && s.starts_with('v') && s.bytes().skip(1).all(|b| b.is_ascii_digit())
    };
    let segments: Vec<&str> = tag_str.split('-').collect();
    if !segments.iter().all(|s| is_word(s) || is_version(s)) {
        return Err(crate::error::Error::InvalidDomainTag(
            "invalid characters".into(),
        ));
    }
    // Must carry a version marker after the first segment: "-v" followed by digits.
    let has_version = segments.iter().skip(1).any(|s| is_version(s));
    if !has_version {
        return Err(crate::error::Error::InvalidDomainTag(
            "missing version".into(),
        ));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_domain_tags_valid() {
        assert!(validate_domain_tag(domain::AEAD_MSG_ENCRYPT).is_ok());
        assert!(validate_domain_tag(domain::KEM_X3DH_INIT).is_ok());
        assert!(validate_domain_tag(domain::SIG_IDENTITY_PROOF).is_ok());
        assert!(validate_domain_tag(domain::KDF_X3DH_SESSION).is_ok());
        assert!(validate_domain_tag(domain::VRF_USERNAME_PROOF).is_ok());
        assert!(validate_domain_tag(domain::PSI_OPPRF_EVAL).is_ok());
    }

    #[test]
    fn test_domain_tags_invalid() {
        assert!(validate_domain_tag(b"").is_err());
        assert!(validate_domain_tag(b"has space").is_err());
        assert!(validate_domain_tag(b"ZERO-AEAD-MSG-ENCRYPT").is_err());
        assert!(validate_domain_tag(b"ZERO-AEAD-vX-MSG").is_err());
        assert!(validate_domain_tag(b"ZERO-AEAD-v1-MSG-ENCRYPT\x00").is_err());
    }

    #[test]
    fn test_domain_tags_reject_lower_case_words() {
        // Only the version marker may be lower case, so each context has one spelling.
        assert!(validate_domain_tag(b"ZERO-AEAD-v1-msg-encrypt").is_err());
        assert!(validate_domain_tag(b"zero-AEAD-v1-MSG").is_err());
        assert!(validate_domain_tag(b"ZERO-AEAD-v1x-MSG").is_err());
        assert!(validate_domain_tag(b"ZERO--AEAD-v1-MSG").is_err());
        assert!(validate_domain_tag(b"ZERO-AEAD-v12-MSG_2").is_ok());
    }

    #[test]
    fn test_sizes_consistent() {
        assert_eq!(
            sizes::HYBRID_KEM_PK,
            sizes::X25519_PK + sizes::ML_KEM_768_PK
        );
        assert_eq!(
            sizes::HYBRID_KEM_SK,
            sizes::X25519_SK + sizes::ML_KEM_768_SK
        );
        assert_eq!(
            sizes::HYBRID_KEM_CT,
            sizes::X25519_SHARED + sizes::ML_KEM_768_CT
        );
        assert_eq!(
            sizes::COMPOSITE_SIG_PK,
            sizes::ED25519_PK + sizes::ML_DSA_65_PK
        );
        assert_eq!(
            sizes::COMPOSITE_SIG_SK,
            sizes::ED25519_SEED + sizes::ML_DSA_65_SK
        );
        assert_eq!(
            sizes::COMPOSITE_SIG,
            sizes::ED25519_SIG + sizes::ML_DSA_65_SIG
        );
    }

    #[test]
    fn ml_dsa_sizes_match_fips_204() {
        // ML-DSA-65 parameter set, as published in FIPS 204 and built by PQClean.
        assert_eq!(sizes::ML_DSA_65_PK, 1952);
        assert_eq!(sizes::ML_DSA_65_SK, 4032);
        assert_eq!(sizes::ML_DSA_65_SIG, 3309);
    }
}
