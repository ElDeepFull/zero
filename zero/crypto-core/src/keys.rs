//! Key hierarchy: master identity, device provisioning, device identity, backup.
//!
//! ```text
//! MasterIdentityKey (MIK)              composite Ed25519 || ML-DSA-65, one per account
//!   │  signs ProvisioningCertificate
//!   ├── DeviceProvisioningKey (DPK)    composite, one per account (desktop operator key)
//!   │     │  signs DeviceCertificate
//!   │     ├── DeviceIdentityKey (DIK)  composite, one per device, expires
//!   │     └── DeviceIdentityKey (DIK)
//!   └── BackupRecoveryKey (BRK)        Shamir 3 of 5 shares, each sealed with a
//!                                      passphrase derived Argon2id key
//! ```
//!
//! ## Why the provisioning key is certified, not derived
//!
//! The spec first said "DPK derived from the MIK with HKDF". That cannot hold for a composite
//! key: ML-DSA-65 key generation consumes fresh randomness (PQClean exposes no seeded
//! keygen), so a signing key cannot be *derived* from another secret without breaking the
//! post quantum half. The chain therefore uses **certification** instead: the DPK is generated
//! normally and the MIK signs a `ProvisioningCertificate` that binds the DPK public key. This
//! gives the same trust property (only the account holder can authorise a DPK) with no
//! non standard derivation and no PQ gap.
//!
//! ## Storage
//!
//! Secret material never touches disk raw. [`KeyStore`] is a narrow trait so the platform can
//! back it with the iOS Secure Enclave, the Android Keystore, an encrypted SQLite database, or
//! memory in tests. This crate ships [`InMemoryKeyStore`] and nothing else: a real keystore is
//! a platform concern, and silently pretending a file is an enclave would be worse than not
//! shipping one.

use crate::aead::{Aead, AeadKey, Nonce};
use crate::constants::{domain, sizes};
use crate::error::{Error, Result};
use crate::sig::{CompositeSig, CompositeSigPublicKey, CompositeSigSecretKey, CompositeSignature};
use argon2::{Algorithm, Argon2, Params, Version};
use rand_core::CryptoRngCore;
use sharks::{Share, Sharks};
use std::collections::HashMap;
use zeroize::Zeroizing;

/// An opaque identifier for a secret in a [`KeyStore`].
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct KeyId(String);

impl KeyId {
    /// Build an identifier. Allowed characters: ASCII alphanumerics, `-`, `_`, `.`, `:`.
    pub fn new(id: impl Into<String>) -> Result<Self> {
        let id = id.into();
        if id.is_empty() || id.len() > 256 {
            return Err(Error::InvalidArgument(
                "key id must be 1 to 256 characters".into(),
            ));
        }
        let ok = id
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '.' | ':'));
        if !ok {
            return Err(Error::InvalidArgument(format!("invalid key id: {id}")));
        }
        Ok(Self(id))
    }

    /// Borrow the identifier.
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl core::fmt::Display for KeyId {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        f.write_str(&self.0)
    }
}

/// Where secret material lives. Implementations belong to the platform.
///
/// `get` returns [`Zeroizing`], so the caller's copy is wiped when it goes out of scope.
/// Implementations should encrypt at rest and should refuse to hand out material they cannot
/// unseal (for example when the device is locked).
pub trait KeyStore {
    /// Store or replace the secret under `id`.
    fn put(&mut self, id: &KeyId, secret: &[u8]) -> Result<()>;
    /// Read the secret, wiped on drop.
    fn get(&self, id: &KeyId) -> Result<Zeroizing<Vec<u8>>>;
    /// Remove the secret. Removing an absent id is not an error.
    fn delete(&mut self, id: &KeyId) -> Result<()>;
    /// All ids currently stored, in unspecified order.
    fn list(&self) -> Result<Vec<KeyId>>;
}

/// A keystore that keeps secrets in process memory only.
///
/// Use it for tests and for WASM builds where the browser is the storage boundary. It gives no
/// protection against a memory dump, which is exactly why it is the only implementation here.
#[derive(Default)]
pub struct InMemoryKeyStore {
    entries: HashMap<KeyId, Zeroizing<Vec<u8>>>,
}

impl InMemoryKeyStore {
    /// An empty store.
    pub fn new() -> Self {
        Self::default()
    }
}

impl KeyStore for InMemoryKeyStore {
    fn put(&mut self, id: &KeyId, secret: &[u8]) -> Result<()> {
        self.entries
            .insert(id.clone(), Zeroizing::new(secret.to_vec()));
        Ok(())
    }

    fn get(&self, id: &KeyId) -> Result<Zeroizing<Vec<u8>>> {
        self.entries
            .get(id)
            .map(|v| Zeroizing::new(v.to_vec()))
            .ok_or_else(|| Error::InvalidArgument(format!("no secret under key id {id}")))
    }

    fn delete(&mut self, id: &KeyId) -> Result<()> {
        self.entries.remove(id);
        Ok(())
    }

    fn list(&self) -> Result<Vec<KeyId>> {
        Ok(self.entries.keys().cloned().collect())
    }
}

/// The account's long lived identity key. Signs provisioning certificates.
pub struct MasterIdentityKey {
    public: CompositeSigPublicKey,
    secret: CompositeSigSecretKey,
}

impl MasterIdentityKey {
    /// Generate a fresh MIK. One per account, created once and backed up.
    pub fn generate() -> Self {
        let (public, secret) = CompositeSig::generate();
        Self { public, secret }
    }

    /// Restore a MIK from its secret and public halves (as stored by a backup).
    pub fn restore(secret_bytes: &[u8], public_bytes: &[u8]) -> Result<Self> {
        Ok(Self {
            public: CompositeSigPublicKey::from_bytes(public_bytes)?,
            secret: CompositeSigSecretKey::from_bytes(secret_bytes)?,
        })
    }

    /// The public half, safe to publish to the username registry.
    pub fn public(&self) -> &CompositeSigPublicKey {
        &self.public
    }

    /// Sign under a domain tag.
    pub fn sign(&self, tag: &[u8], msg: &[u8]) -> Result<CompositeSignature> {
        CompositeSig::sign(tag, &self.secret, msg)
    }

    /// The secret bytes, for backup only. Wiped on drop.
    pub fn secret_bytes(&self) -> Zeroizing<Vec<u8>> {
        Zeroizing::new(self.secret.as_bytes().to_vec())
    }

    /// The public bytes.
    pub fn public_bytes(&self) -> Vec<u8> {
        self.public.as_bytes().to_vec()
    }

    /// Authorise a provisioning key by signing its certificate.
    pub fn certify_provisioning_key(
        &self,
        dpk_public: &CompositeSigPublicKey,
    ) -> Result<ProvisioningCertificate> {
        let payload = encode_fields(&[dpk_public.as_bytes()]);
        let signature = self.sign(domain::SIG_PROVISIONING_CERT, &payload)?;
        Ok(ProvisioningCertificate {
            dpk_public: dpk_public.clone(),
            mik_public: self.public.clone(),
            signature,
        })
    }
}

impl core::fmt::Debug for MasterIdentityKey {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        write!(f, "MasterIdentityKey({:?})", self.public)
    }
}

/// A key generated once per account, authorised by the MIK, that signs device certificates.
pub struct DeviceProvisioningKey {
    public: CompositeSigPublicKey,
    secret: CompositeSigSecretKey,
}

impl DeviceProvisioningKey {
    /// Generate and return the key together with the MIK's certification of it.
    pub fn generate_and_certify(
        mik: &MasterIdentityKey,
    ) -> Result<(Self, ProvisioningCertificate)> {
        let (public, secret) = CompositeSig::generate();
        let cert = mik.certify_provisioning_key(&public)?;
        Ok((Self { public, secret }, cert))
    }

    /// The public half.
    pub fn public(&self) -> &CompositeSigPublicKey {
        &self.public
    }

    /// Issue a certificate for a device's identity key.
    pub fn certify_device(
        &self,
        device_id: &str,
        device_public: &CompositeSigPublicKey,
        created_at: u64,
        expires_at: u64,
    ) -> Result<DeviceCertificate> {
        if expires_at <= created_at {
            return Err(Error::InvalidArgument(
                "device certificate must expire after it is created".into(),
            ));
        }
        let payload =
            encode_device_fields(device_id, device_public.as_bytes(), created_at, expires_at);
        let signature = CompositeSig::sign(domain::SIG_DEVICE_PROV, &self.secret, &payload)?;
        Ok(DeviceCertificate {
            device_id: device_id.to_string(),
            device_public: device_public.clone(),
            issuer_public: self.public.clone(),
            created_at,
            expires_at,
            signature,
        })
    }

    /// The secret bytes, for sealing into the platform keystore.
    pub fn secret_bytes(&self) -> Zeroizing<Vec<u8>> {
        Zeroizing::new(self.secret.as_bytes().to_vec())
    }
}

impl core::fmt::Debug for DeviceProvisioningKey {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        write!(f, "DeviceProvisioningKey({:?})", self.public)
    }
}

/// The MIK's signature over a DPK public key.
#[derive(Clone, Debug)]
pub struct ProvisioningCertificate {
    /// The authorised provisioning key.
    pub dpk_public: CompositeSigPublicKey,
    /// The account that authorised it.
    pub mik_public: CompositeSigPublicKey,
    /// MIK signature over `encode_fields(dpk_public)`.
    pub signature: CompositeSignature,
}

impl ProvisioningCertificate {
    /// Check that `mik_public` really authorised `dpk_public`.
    pub fn verify(&self) -> Result<()> {
        let payload = encode_fields(&[self.dpk_public.as_bytes()]);
        CompositeSig::verify(
            domain::SIG_PROVISIONING_CERT,
            &self.mik_public,
            &payload,
            &self.signature,
        )
    }
}

/// A certificate binding a device identity key to a device id and a validity window.
#[derive(Clone, Debug)]
pub struct DeviceCertificate {
    /// Stable device identifier chosen by the account, for example a random hex string.
    pub device_id: String,
    /// The device's identity key.
    pub device_public: CompositeSigPublicKey,
    /// The provisioning key that issued this certificate.
    pub issuer_public: CompositeSigPublicKey,
    /// Unix seconds.
    pub created_at: u64,
    /// Unix seconds. A device must re-certify before this.
    pub expires_at: u64,
    /// Issuer signature over the encoded fields.
    pub signature: CompositeSignature,
}

impl DeviceCertificate {
    /// Verify the issuer signature and that the certificate has not expired at `now`.
    pub fn verify(&self, now: u64) -> Result<()> {
        if now >= self.expires_at {
            return Err(Error::KeyExpired);
        }
        if now < self.created_at {
            return Err(Error::InvalidArgument(
                "certificate is not valid yet".into(),
            ));
        }
        let payload = encode_device_fields(
            &self.device_id,
            self.device_public.as_bytes(),
            self.created_at,
            self.expires_at,
        );
        CompositeSig::verify(
            domain::SIG_DEVICE_PROV,
            &self.issuer_public,
            &payload,
            &self.signature,
        )
    }
}

/// A device's identity key, with the certificate that proves the account authorised it.
pub struct DeviceIdentityKey {
    public: CompositeSigPublicKey,
    secret: CompositeSigSecretKey,
    certificate: DeviceCertificate,
}

impl DeviceIdentityKey {
    /// Generate a device key and have `dpk` certify it.
    pub fn generate(
        dpk: &DeviceProvisioningKey,
        device_id: &str,
        created_at: u64,
        expires_at: u64,
    ) -> Result<Self> {
        let (public, secret) = CompositeSig::generate();
        let certificate = dpk.certify_device(device_id, &public, created_at, expires_at)?;
        Ok(Self {
            public,
            secret,
            certificate,
        })
    }

    /// The public half.
    pub fn public(&self) -> &CompositeSigPublicKey {
        &self.public
    }

    /// The certificate.
    pub fn certificate(&self) -> &DeviceCertificate {
        &self.certificate
    }

    /// Sign under a domain tag.
    pub fn sign(&self, tag: &[u8], msg: &[u8]) -> Result<CompositeSignature> {
        CompositeSig::sign(tag, &self.secret, msg)
    }

    /// The secret bytes for the platform keystore.
    pub fn secret_bytes(&self) -> Zeroizing<Vec<u8>> {
        Zeroizing::new(self.secret.as_bytes().to_vec())
    }
}

impl core::fmt::Debug for DeviceIdentityKey {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        write!(
            f,
            "DeviceIdentityKey({:?}, device_id={}, expires_at={})",
            self.public, self.certificate.device_id, self.certificate.expires_at
        )
    }
}

/// Argon2id cost parameters. Stored beside the backup so a future hardening can be recognised.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct BackupParams {
    /// Memory cost in KiB.
    pub m_cost: u32,
    /// Iterations.
    pub t_cost: u32,
    /// Parallelism.
    pub p_cost: u32,
}

impl Default for BackupParams {
    /// OWASP style baseline: 19 MiB, 2 iterations, 1 lane.
    fn default() -> Self {
        Self {
            m_cost: 19 * 1024,
            t_cost: 2,
            p_cost: 1,
        }
    }
}

/// One sealed Shamir share. The share bytes are only recoverable with the passphrase.
#[derive(Clone, Debug)]
pub struct BackupShard {
    /// Position of this share, 1 to 5. Not a secret, but needed for recovery.
    pub index: u8,
    /// The sealed share, `nonce || ciphertext || tag` as produced by [`Aead::seal`].
    pub sealed: Vec<u8>,
}

/// Everything needed to recover, except the passphrase and the shards themselves.
#[derive(Clone, Debug)]
pub struct BackupPackage {
    /// Argon2id salt.
    pub salt: [u8; 16],
    /// Argon2id cost parameters.
    pub params: BackupParams,
    /// Shares needed to recover.
    pub threshold: u8,
    /// Shares produced.
    pub total: u8,
    /// The sealed shards.
    pub shards: Vec<BackupShard>,
}

/// Creates and restores the 3 of 5 backup of the master identity key.
pub struct BackupRecoveryKey;

impl BackupRecoveryKey {
    /// Split `mik` into 5 shards, seal each one under a passphrase derived key.
    pub fn create(
        mik: &MasterIdentityKey,
        passphrase: &[u8],
        params: BackupParams,
        rng: &mut impl CryptoRngCore,
    ) -> Result<BackupPackage> {
        if passphrase.is_empty() {
            return Err(Error::InvalidArgument(
                "passphrase must not be empty".into(),
            ));
        }

        let secret = mik.secret_bytes();
        let sharks = Sharks(sizes::SHAMIR_THRESHOLD as u8);
        let shares: Vec<Share> = sharks
            .dealer(&secret[..])
            .take(sizes::SHAMIR_TOTAL)
            .collect();

        if shares.len() != sizes::SHAMIR_TOTAL {
            return Err(Error::Internal("shamir produced too few shares".into()));
        }

        let mut salt = [0u8; 16];
        rng.fill_bytes(&mut salt);
        let kek = derive_backup_key(passphrase, &salt, params)?;

        let mut shards = Vec::with_capacity(shares.len());
        for (i, share) in shares.iter().enumerate() {
            let share_bytes = Vec::<u8>::from(share);
            let nonce = Nonce::random(rng);
            let sealed = Aead::seal(
                domain::AEAD_BACKUP_SHARD,
                &kek,
                &nonce,
                &share_bytes,
                &[i as u8],
            )?;
            shards.push(BackupShard {
                index: (i + 1) as u8,
                sealed,
            });
        }

        Ok(BackupPackage {
            salt,
            params,
            threshold: sizes::SHAMIR_THRESHOLD as u8,
            total: sizes::SHAMIR_TOTAL as u8,
            shards,
        })
    }

    /// Recover the MIK secret bytes from at least `threshold` shards.
    ///
    /// Returns only the secret half: the caller restores with
    /// [`MasterIdentityKey::restore`] alongside the public key it stored separately.
    pub fn recover(
        package: &BackupPackage,
        passphrase: &[u8],
        shards: &[&BackupShard],
    ) -> Result<Zeroizing<Vec<u8>>> {
        if shards.len() < package.threshold as usize {
            return Err(Error::InvalidArgument(format!(
                "need {} shards, got {}",
                package.threshold,
                shards.len()
            )));
        }

        let kek = derive_backup_key(passphrase, &package.salt, package.params)?;
        let mut recovered: Vec<Share> = Vec::with_capacity(shards.len());
        for shard in shards {
            let plaintext = Aead::open(
                domain::AEAD_BACKUP_SHARD,
                &kek,
                &shard.sealed,
                &[shard.index.saturating_sub(1)],
            )?;
            let share = Share::try_from(plaintext.as_slice())
                .map_err(|e| Error::InvalidArgument(format!("malformed share: {e}")))?;
            recovered.push(share);
        }

        let sharks = Sharks(package.threshold);
        let secret = sharks
            .recover(&recovered)
            .map_err(|e| Error::InvalidArgument(format!("shamir recovery failed: {e}")))?;
        Ok(Zeroizing::new(secret))
    }
}

fn derive_backup_key(passphrase: &[u8], salt: &[u8], params: BackupParams) -> Result<AeadKey> {
    let argon_params = Params::new(
        params.m_cost,
        params.t_cost,
        params.p_cost,
        Some(sizes::AEAD_KEY),
    )
    .map_err(|e| Error::KeyDerivationFailed(e.to_string()))?;
    let argon = Argon2::new(Algorithm::Argon2id, Version::V0x13, argon_params);

    let mut out = [0u8; sizes::AEAD_KEY];
    argon
        .hash_password_into(passphrase, salt, &mut out)
        .map_err(|e| Error::KeyDerivationFailed(e.to_string()))?;
    AeadKey::from_bytes(&out)
}

/// Length prefixed field encoding, so no two field sets can produce the same bytes.
fn encode_fields(fields: &[&[u8]]) -> Vec<u8> {
    let mut out = Vec::with_capacity(fields.iter().map(|f| f.len() + 4).sum());
    for field in fields {
        out.extend_from_slice(&(field.len() as u32).to_be_bytes());
        out.extend_from_slice(field);
    }
    out
}

fn encode_device_fields(
    device_id: &str,
    device_public: &[u8],
    created_at: u64,
    expires_at: u64,
) -> Vec<u8> {
    let created = created_at.to_be_bytes();
    let expires = expires_at.to_be_bytes();
    encode_fields(&[device_id.as_bytes(), device_public, &created, &expires])
}

#[cfg(test)]
mod tests {
    use super::*;
    use rand::rngs::OsRng;

    const NOW: u64 = 1_700_000_000;

    fn cheap_params() -> BackupParams {
        // Keeps the test suite fast; production uses BackupParams::default().
        BackupParams {
            m_cost: 8 * 1024,
            t_cost: 1,
            p_cost: 1,
        }
    }

    #[test]
    fn keystore_roundtrip() {
        let mut store = InMemoryKeyStore::new();
        let id = KeyId::new("device:abc").unwrap();
        store.put(&id, b"secret bytes").unwrap();
        assert_eq!(store.get(&id).unwrap().as_slice(), b"secret bytes");
        assert_eq!(store.list().unwrap(), vec![id.clone()]);
        store.delete(&id).unwrap();
        assert!(store.get(&id).is_err());
        assert!(store.list().unwrap().is_empty());
    }

    #[test]
    fn keystore_delete_absent_is_ok() {
        let mut store = InMemoryKeyStore::new();
        store.delete(&KeyId::new("nope").unwrap()).unwrap();
    }

    #[test]
    fn key_id_rejects_bad_input() {
        assert!(KeyId::new("").is_err());
        assert!(KeyId::new("has space").is_err());
        assert!(KeyId::new("é").is_err());
        assert!(KeyId::new("a".repeat(257)).is_err());
        assert!(KeyId::new("ok-id_1.2:3").is_ok());
    }

    #[test]
    fn mik_signs_and_verifies() {
        let mik = MasterIdentityKey::generate();
        let sig = mik
            .sign(domain::SIG_IDENTITY_PROOF, b"i am the account")
            .unwrap();
        CompositeSig::verify(
            domain::SIG_IDENTITY_PROOF,
            mik.public(),
            b"i am the account",
            &sig,
        )
        .unwrap();
    }

    #[test]
    fn provisioning_certificate_verifies() {
        let mik = MasterIdentityKey::generate();
        let (_dpk, cert) = DeviceProvisioningKey::generate_and_certify(&mik).unwrap();
        cert.verify().unwrap();
    }

    #[test]
    fn provisioning_certificate_rejects_wrong_mik() {
        let mik = MasterIdentityKey::generate();
        let (dpk, mut cert) = DeviceProvisioningKey::generate_and_certify(&mik).unwrap();
        let other_mik = MasterIdentityKey::generate();
        // Re-issue the same DPK public key under a different account.
        let forged = other_mik.certify_provisioning_key(dpk.public()).unwrap();
        cert.signature = forged.signature;
        assert!(cert.verify().is_err());
    }

    #[test]
    fn device_certificate_verifies_and_is_bound_to_device_id() {
        let mik = MasterIdentityKey::generate();
        let (dpk, _cert) = DeviceProvisioningKey::generate_and_certify(&mik).unwrap();
        let device = DeviceIdentityKey::generate(&dpk, "laptop-1", NOW, NOW + 3600).unwrap();
        device.certificate().verify(NOW).unwrap();

        // Renaming the device breaks the signature.
        let mut tampered = device.certificate().clone();
        tampered.device_id = "other-device".into();
        assert!(tampered.verify(NOW).is_err());
    }

    #[test]
    fn device_certificate_expires() {
        let mik = MasterIdentityKey::generate();
        let (dpk, _cert) = DeviceProvisioningKey::generate_and_certify(&mik).unwrap();
        let device = DeviceIdentityKey::generate(&dpk, "phone-1", NOW, NOW + 60).unwrap();
        device.certificate().verify(NOW + 59).unwrap();
        assert!(matches!(
            device.certificate().verify(NOW + 60),
            Err(Error::KeyExpired)
        ));
    }

    #[test]
    fn device_certificate_rejects_bad_validity_window() {
        let mik = MasterIdentityKey::generate();
        let (dpk, _cert) = DeviceProvisioningKey::generate_and_certify(&mik).unwrap();
        assert!(dpk.certify_device("x", mik.public(), NOW, NOW).is_err());
    }

    #[test]
    fn device_key_signs_under_its_certificate() {
        let mik = MasterIdentityKey::generate();
        let (dpk, _cert) = DeviceProvisioningKey::generate_and_certify(&mik).unwrap();
        let device = DeviceIdentityKey::generate(&dpk, "desktop", NOW, NOW + 3600).unwrap();
        let sig = device.sign(domain::SIG_PREKEY_BUNDLE, b"bundle").unwrap();
        CompositeSig::verify(domain::SIG_PREKEY_BUNDLE, device.public(), b"bundle", &sig).unwrap();
    }

    #[test]
    fn backup_any_three_shards_recover_the_key() {
        let mik = MasterIdentityKey::generate();
        let package =
            BackupRecoveryKey::create(&mik, b"correct horse", cheap_params(), &mut OsRng).unwrap();
        assert_eq!(package.shards.len(), 5);

        let chosen = [&package.shards[0], &package.shards[2], &package.shards[4]];
        let secret = BackupRecoveryKey::recover(&package, b"correct horse", &chosen).unwrap();

        let restored = MasterIdentityKey::restore(&secret, &mik.public_bytes()).unwrap();
        // The strongest check: the restored key signs and the original public key verifies.
        let sig = restored
            .sign(domain::SIG_IDENTITY_PROOF, b"after recovery")
            .unwrap();
        CompositeSig::verify(
            domain::SIG_IDENTITY_PROOF,
            mik.public(),
            b"after recovery",
            &sig,
        )
        .unwrap();
    }

    #[test]
    fn backup_rejects_too_few_shards() {
        let mik = MasterIdentityKey::generate();
        let package = BackupRecoveryKey::create(&mik, b"pw", cheap_params(), &mut OsRng).unwrap();
        let chosen = [&package.shards[0], &package.shards[1]];
        assert!(BackupRecoveryKey::recover(&package, b"pw", &chosen).is_err());
    }

    #[test]
    fn backup_rejects_wrong_passphrase() {
        let mik = MasterIdentityKey::generate();
        let package =
            BackupRecoveryKey::create(&mik, b"right", cheap_params(), &mut OsRng).unwrap();
        let chosen = [&package.shards[0], &package.shards[1], &package.shards[2]];
        assert!(BackupRecoveryKey::recover(&package, b"wrong", &chosen).is_err());
    }

    #[test]
    fn backup_rejects_tampered_shard() {
        let mik = MasterIdentityKey::generate();
        let mut package =
            BackupRecoveryKey::create(&mik, b"pw", cheap_params(), &mut OsRng).unwrap();
        let last = package.shards[0].sealed.len() - 1;
        package.shards[0].sealed[last] ^= 0x01;
        let chosen = [&package.shards[0], &package.shards[1], &package.shards[2]];
        assert!(BackupRecoveryKey::recover(&package, b"pw", &chosen).is_err());
    }

    #[test]
    fn backup_shard_index_is_authenticated() {
        let mik = MasterIdentityKey::generate();
        let package = BackupRecoveryKey::create(&mik, b"pw", cheap_params(), &mut OsRng).unwrap();
        // Claim shard 3 is shard 1: the AAD binds the index, so it must fail.
        let mut mislabelled = package.shards[2].clone();
        mislabelled.index = 1;
        let chosen = [&mislabelled, &package.shards[1], &package.shards[2]];
        assert!(BackupRecoveryKey::recover(&package, b"pw", &chosen).is_err());
    }

    #[test]
    fn backup_requires_a_passphrase() {
        let mik = MasterIdentityKey::generate();
        assert!(BackupRecoveryKey::create(&mik, b"", cheap_params(), &mut OsRng).is_err());
    }

    #[test]
    fn field_encoding_is_unambiguous() {
        assert_ne!(encode_fields(&[b"ab", b"c"]), encode_fields(&[b"a", b"bc"]));
    }
}
