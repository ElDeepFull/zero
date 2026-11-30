//! Key derivation and hashing primitives.
//!
//! - `hkdf_sha256`: HKDF-SHA256 (RFC 5869) for all key derivation.
//! - `blake3_hash` / `blake3_keyed`: BLAKE3 for hashing and keyed PRF.
//!
//! Every derivation in this crate goes through these functions so that the
//! domain separation tag is always bound into the output.

use crate::constants::sizes;
use crate::error::{Error, Result};
use hkdf::Hkdf;
use sha2::Sha256;
use zeroize::Zeroize;

/// HKDF-SHA256 over `(salt, ikm)` with `info` bound as the domain separation tag.
///
/// `out` is filled completely; reads the full output length requested by the caller.
pub fn hkdf_sha256(salt: &[u8], ikm: &[u8], info: &[u8], out: &mut [u8]) -> Result<()> {
    if out.is_empty() {
        return Err(Error::InvalidArgument("empty HKDF output length".into()));
    }
    // 255 * 32 bytes is the RFC 5869 upper bound.
    if out.len() > 255 * sizes::HKDF_OUT {
        return Err(Error::InvalidArgument(format!(
            "HKDF output too long: {}",
            out.len()
        )));
    }
    let hk = Hkdf::<Sha256>::new(Some(salt), ikm);
    hk.expand(info, out)
        .map_err(|e| Error::KeyDerivationFailed(e.to_string()))
}

/// Derive a 32 byte key from `ikm` under a domain tag.
pub fn derive_key(domain: &[u8], ikm: &[u8], salt: &[u8]) -> Result<[u8; 32]> {
    let mut out = [0u8; 32];
    hkdf_sha256(salt, ikm, domain, &mut out)?;
    Ok(out)
}

/// HKDF extract only (returns the pseudorandom key).
pub fn hkdf_extract(salt: &[u8], ikm: &[u8]) -> [u8; 32] {
    let (prk, _hk) = Hkdf::<Sha256>::extract(Some(salt), ikm);
    let mut out = [0u8; 32];
    out.copy_from_slice(prk.as_slice());
    out
}

/// BLAKE3 hash, 32 byte output.
pub fn blake3_hash(data: &[u8]) -> [u8; 32] {
    *blake3::hash(data).as_bytes()
}

/// BLAKE3 keyed hash (a PRF under a 32 byte key).
pub fn blake3_keyed(key: &[u8; 32], data: &[u8]) -> [u8; 32] {
    *blake3::keyed_hash(key, data).as_bytes()
}

/// BLAKE3 extendable output: fill `out` with `len` bytes of keyed output.
pub fn blake3_keyed_xof(key: &[u8; 32], data: &[u8], out: &mut [u8]) {
    let mut hasher = blake3::Hasher::new_keyed(key);
    hasher.update(data);
    hasher.finalize_xof().fill(out);
}

/// Combine multiple secret byte strings into one key, then wipe the intermediates.
///
/// Used by the hybrid KEM to bind the classical and post quantum shared secrets
/// together. Mirrors RFC 9180 `KEM.Combine`: the concatenation of both secrets is
/// mixed under a single domain tag.
pub fn combine_secrets(domain: &[u8], secrets: &[&[u8]], out: &mut [u8]) -> Result<()> {
    if secrets.is_empty() {
        return Err(Error::InvalidArgument("no secrets to combine".into()));
    }
    let mut ikm = Vec::with_capacity(secrets.iter().map(|s| s.len()).sum());
    for s in secrets {
        ikm.extend_from_slice(s);
    }
    let result = hkdf_sha256(&[], &ikm, domain, out);
    ikm.zeroize();
    result
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hkdf_is_deterministic() {
        let a = derive_key(b"ZERO-KDF-v1-TEST", b"ikm", b"salt").unwrap();
        let b = derive_key(b"ZERO-KDF-v1-TEST", b"ikm", b"salt").unwrap();
        assert_eq!(a, b);
    }

    #[test]
    fn hkdf_domain_separation_changes_output() {
        let a = derive_key(b"ZERO-KDF-v1-A", b"ikm", b"salt").unwrap();
        let b = derive_key(b"ZERO-KDF-v1-B", b"ikm", b"salt").unwrap();
        assert_ne!(a, b);
    }

    #[test]
    fn hkdf_rejects_empty_output() {
        let mut out = [0u8; 0];
        assert!(hkdf_sha256(b"", b"ikm", b"info", &mut out).is_err());
    }

    #[test]
    fn blake3_keyed_differs_from_unkeyed() {
        let key = [7u8; 32];
        let keyed = blake3_keyed(&key, b"data");
        let unkeyed = blake3_hash(b"data");
        assert_ne!(keyed, unkeyed);
    }

    #[test]
    fn combine_secrets_binds_all_inputs() {
        let mut out_a = [0u8; 32];
        combine_secrets(
            b"ZERO-KDF-v1-COMBINE",
            &[&[1u8; 32], &[2u8; 32]],
            &mut out_a,
        )
        .unwrap();
        let mut out_b = [0u8; 32];
        combine_secrets(
            b"ZERO-KDF-v1-COMBINE",
            &[&[1u8; 32], &[3u8; 32]],
            &mut out_b,
        )
        .unwrap();
        assert_ne!(out_a, out_b);
    }
}
