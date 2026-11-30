//! Error types for Zéro crypto core

use thiserror::Error;

/// Every failure mode the crate can surface. Variants carry the detail needed to debug
/// without leaking secret material.
#[allow(missing_docs)]
#[derive(Error, Debug)]
pub enum Error {
    #[error("Invalid key size: expected {expected}, got {actual}")]
    InvalidKeySize { expected: usize, actual: usize },

    #[error("Invalid signature size: expected {expected}, got {actual}")]
    InvalidSignatureSize { expected: usize, actual: usize },

    #[error("Invalid ciphertext size")]
    InvalidCiphertextSize,

    #[error("Invalid nonce size: expected {expected}, got {actual}")]
    InvalidNonceSize { expected: usize, actual: usize },

    #[error("Invalid tag size: expected {expected}, got {actual}")]
    InvalidTagSize { expected: usize, actual: usize },

    #[error("Decryption failed: authentication tag mismatch")]
    DecryptionFailed,

    #[error("Encryption failed: {0}")]
    EncryptionFailed(String),

    #[error("Key generation failed: {0}")]
    KeyGenerationFailed(String),

    #[error("Key derivation failed: {0}")]
    KeyDerivationFailed(String),

    #[error("Signature verification failed")]
    SignatureVerificationFailed,

    #[error("Signing failed: {0}")]
    SigningFailed(String),

    #[error("KEM encapsulation failed: {0}")]
    KemEncapsulationFailed(String),

    #[error("KEM decapsulation failed: {0}")]
    KemDecapsulationFailed(String),

    #[error("VRF evaluation failed: {0}")]
    VrfEvaluationFailed(String),

    #[error("VRF verification failed")]
    VrfVerificationFailed,

    #[error("PSI blinding failed: {0}")]
    PsiBlindingFailed(String),

    #[error("PSI unblinding failed: {0}")]
    PsiUnblindingFailed(String),

    #[error("PSI OPRF evaluation failed: {0}")]
    PsiOprfEvaluationFailed(String),

    #[error("Invalid domain separation tag: {0}")]
    InvalidDomainTag(String),

    #[error("Invalid protocol version: {version}, min supported: {min}")]
    InvalidProtocolVersion { version: u32, min: u32 },

    #[error("Message too large: {size} > {max}")]
    MessageTooLarge { size: usize, max: usize },

    #[error("Protobuf encoding failed: {0}")]
    ProtobufEncodingFailed(String),

    #[error("Protobuf decoding failed: {0}")]
    ProtobufDecodingFailed(String),

    #[error("Serialization failed: {0}")]
    SerializationFailed(String),

    #[error("Deserialization failed: {0}")]
    DeserializationFailed(String),

    #[error("Invalid argument: {0}")]
    InvalidArgument(String),

    #[error("Internal error: {0}")]
    Internal(String),

    #[error("Feature not available: {0}")]
    FeatureNotAvailable(String),

    #[error("Rate limited")]
    RateLimited,

    #[error("Key expired")]
    KeyExpired,

    #[error("Key revoked")]
    KeyRevoked,
}

/// Convenience alias used throughout the crate.
pub type Result<T> = std::result::Result<T, Error>;

impl From<prost::EncodeError> for Error {
    fn from(e: prost::EncodeError) -> Self {
        Error::ProtobufEncodingFailed(e.to_string())
    }
}

impl From<prost::DecodeError> for Error {
    fn from(e: prost::DecodeError) -> Self {
        Error::ProtobufDecodingFailed(e.to_string())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_error_display() {
        let err = Error::InvalidKeySize {
            expected: 32,
            actual: 16,
        };
        assert_eq!(err.to_string(), "Invalid key size: expected 32, got 16");

        let err = Error::DecryptionFailed;
        assert_eq!(
            err.to_string(),
            "Decryption failed: authentication tag mismatch"
        );
    }
}
