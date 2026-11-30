//! Zéro Cryptographic Core
//!
//! Core cryptographic primitives and protocols for the Zéro network, implementing
//! `docs/specs/0001-cryptographic-foundations-protocols.md`.
//!
//! # Layers
//!
//! - [`constants`]: domain separation tags, algorithm identifiers, sizes.
//! - [`error`]: one error type, no `unwrap` in protocol code.
//! - [`kdf`]: HKDF-SHA256 and BLAKE3.
//! - [`kem`]: hybrid `X25519 || ML-KEM-768` encapsulation.
//!
//! # Security posture
//!
//! - Secrets are wiped on drop ([`zeroize`]).
//! - Secret comparisons are constant time ([`subtle`]).
//! - Every derivation is bound to a domain separation tag.
//! - Low level primitives come from audited crates (RustCrypto, dalek, PQClean);
//!   this crate only composes them.

#![deny(unsafe_code)]
#![warn(missing_docs)]
#![forbid(unsafe_op_in_unsafe_fn)]

pub mod aead;
pub mod constants;
pub mod error;
pub mod kdf;
pub mod kem;
pub mod keys;
pub mod sig;

pub use aead::{Aead, AeadKey, Nonce};
pub use constants::sizes;
pub use error::{Error, Result};
pub use kdf::{blake3_hash, blake3_keyed, combine_secrets, derive_key, hkdf_sha256};
pub use kem::{
    HybridKem, HybridKemCiphertext, HybridKemPublicKey, HybridKemSecretKey, SharedSecret,
};
pub use keys::{
    BackupPackage, BackupParams, BackupRecoveryKey, BackupShard, DeviceCertificate,
    DeviceIdentityKey, DeviceProvisioningKey, InMemoryKeyStore, KeyId, KeyStore, MasterIdentityKey,
    ProvisioningCertificate,
};
pub use sig::{CompositeSig, CompositeSigPublicKey, CompositeSigSecretKey, CompositeSignature};

/// Current protocol version.
pub const PROTOCOL_VERSION: u32 = constants::protocol::VERSION;

/// Minimum protocol version this build still accepts.
pub const MIN_PROTOCOL_VERSION: u32 = constants::protocol::MIN_VERSION;
