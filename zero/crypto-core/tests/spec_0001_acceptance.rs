// Contract tests for docs/specs/0001-cryptographic-foundations-protocols.md
//
// Black box: every test drives only the crate's public API, the way a client would, and is
// tagged with the acceptance criterion it covers. The unit tests inside `src/` check each
// module's internals; this file checks the promises the spec makes to the rest of Zéro.
//
// Covered here: AC-1, AC-2 (hybrid KEM), AC-5 (observable part), AC-6 (fixed length wire
// formats), AC-7 (provisioning and backup). Not covered, and why, is listed at the bottom.

use rand_core::OsRng;
use zero_crypto_core::constants::{domain, sizes, validate_domain_tag};
use zero_crypto_core::{
    Aead, AeadKey, BackupParams, BackupRecoveryKey, CompositeSig, CompositeSignature,
    DeviceIdentityKey, DeviceProvisioningKey, Error, HybridKem, HybridKemCiphertext,
    HybridKemPublicKey, MasterIdentityKey, Nonce,
};

/// Cheap Argon2id cost so the backup tests run in milliseconds. The production default
/// (19 MiB, 2 passes) is checked separately in `ac7_backup_default_cost_matches_spec`.
fn fast_backup_params() -> BackupParams {
    BackupParams {
        m_cost: 64,
        t_cost: 1,
        p_cost: 1,
    }
}

// AC-1: authenticated encryption, domain separated, not malleable, not replayable across contexts

#[test]
fn ac1_sealed_message_opens_under_the_same_domain_key_and_aad() {
    let key = AeadKey::generate(&mut OsRng);
    let nonce = Nonce::random(&mut OsRng);

    let sealed = Aead::seal(domain::AEAD_MSG_ENCRYPT, &key, &nonce, b"hello", b"header").unwrap();
    let opened = Aead::open(domain::AEAD_MSG_ENCRYPT, &key, &sealed, b"header").unwrap();

    assert_eq!(opened, b"hello");
}

#[test]
fn ac1_ciphertext_sealed_for_one_context_cannot_be_opened_in_another() {
    let key = AeadKey::generate(&mut OsRng);
    let sealed = Aead::seal(
        domain::AEAD_MSG_ENCRYPT,
        &key,
        &Nonce::random(&mut OsRng),
        b"direct message",
        b"",
    )
    .unwrap();

    // Same key, same bytes, different context: a replay into local storage must fail.
    let replayed = Aead::open(domain::AEAD_STORAGE_ENCRYPT, &key, &sealed, b"");

    assert!(matches!(replayed, Err(Error::DecryptionFailed)));
}

#[test]
fn ac1_flipping_any_single_bit_of_the_ciphertext_is_rejected() {
    let key = AeadKey::generate(&mut OsRng);
    let sealed = Aead::seal(
        domain::AEAD_MSG_ENCRYPT,
        &key,
        &Nonce::random(&mut OsRng),
        b"not malleable",
        b"aad",
    )
    .unwrap();

    for byte in 0..sealed.len() {
        for bit in 0..8 {
            let mut tampered = sealed.clone();
            tampered[byte] ^= 1 << bit;
            assert!(
                Aead::open(domain::AEAD_MSG_ENCRYPT, &key, &tampered, b"aad").is_err(),
                "bit {bit} of byte {byte} was flipped and the ciphertext still opened"
            );
        }
    }
}

#[test]
fn ac1_changed_associated_data_is_rejected() {
    let key = AeadKey::generate(&mut OsRng);
    let sealed = Aead::seal(
        domain::AEAD_MSG_ENCRYPT,
        &key,
        &Nonce::random(&mut OsRng),
        b"body",
        b"to: alice",
    )
    .unwrap();

    assert!(Aead::open(domain::AEAD_MSG_ENCRYPT, &key, &sealed, b"to: bob").is_err());
}

#[test]
fn ac1_encryption_without_a_valid_domain_tag_is_refused() {
    let key = AeadKey::generate(&mut OsRng);
    let nonce = Nonce::random(&mut OsRng);

    // Empty, unversioned, and illegal characters.
    for bad in [
        &b""[..],
        b"ZERO-AEAD-MSG",
        b"ZERO-AEAD-v1-MSG ENCRYPT",
        b"ZERO/AEAD/v1",
    ] {
        let result = Aead::seal(bad, &key, &nonce, b"x", b"");
        assert!(
            matches!(result, Err(Error::InvalidDomainTag(_))),
            "tag {:?} was accepted",
            String::from_utf8_lossy(bad)
        );
    }
}

#[test]
fn ac1_a_domain_tag_with_lower_case_words_is_refused() {
    // Spec, Feature design: "Tags are ASCII, uppercase, versioned." Only the version marker
    // ("v1") is lower case.
    let key = AeadKey::generate(&mut OsRng);
    let nonce = Nonce::random(&mut OsRng);

    let result = Aead::seal(b"ZERO-AEAD-v1-msg-encrypt", &key, &nonce, b"x", b"");

    assert!(
        matches!(result, Err(Error::InvalidDomainTag(_))),
        "a lower case tag was accepted, so two spellings of one context are both valid"
    );
}

#[test]
fn ac1_truncated_ciphertext_is_rejected_without_panicking() {
    let key = AeadKey::generate(&mut OsRng);
    let sealed = Aead::seal(
        domain::AEAD_MSG_ENCRYPT,
        &key,
        &Nonce::random(&mut OsRng),
        b"body",
        b"",
    )
    .unwrap();

    for len in 0..sealed.len() {
        assert!(Aead::open(domain::AEAD_MSG_ENCRYPT, &key, &sealed[..len], b"").is_err());
    }
}

// AC-2: hybrid X25519 || ML-KEM-768 key exchange, no classical only fallback

#[test]
fn ac2_both_parties_derive_the_same_shared_secret() {
    let (pk, sk) = HybridKem::generate(&mut OsRng);

    let (ct, sender_secret) = HybridKem::encapsulate(&pk, &mut OsRng).unwrap();
    let receiver_secret = HybridKem::decapsulate(&sk, &ct).unwrap();

    assert_eq!(sender_secret, receiver_secret);
}

#[test]
fn ac2_public_key_and_ciphertext_carry_both_halves() {
    let (pk, _sk) = HybridKem::generate(&mut OsRng);
    let (ct, _) = HybridKem::encapsulate(&pk, &mut OsRng).unwrap();

    assert_eq!(pk.as_bytes().len(), sizes::X25519_PK + sizes::ML_KEM_768_PK);
    assert_eq!(
        ct.as_bytes().len(),
        sizes::X25519_SHARED + sizes::ML_KEM_768_CT
    );
}

#[test]
fn ac2_a_classical_only_public_key_is_refused() {
    let (pk, _sk) = HybridKem::generate(&mut OsRng);

    // Only the X25519 half: a peer trying to negotiate down to classical crypto.
    let classical_only = HybridKemPublicKey::from_bytes(pk.x25519_bytes());

    assert!(matches!(classical_only, Err(Error::InvalidKeySize { .. })));
}

#[test]
fn ac2_a_classical_only_ciphertext_is_refused() {
    let (pk, _sk) = HybridKem::generate(&mut OsRng);
    let (ct, _) = HybridKem::encapsulate(&pk, &mut OsRng).unwrap();

    let classical_only = HybridKemCiphertext::from_bytes(ct.x25519_bytes());

    assert!(classical_only.is_err());
}

#[test]
fn ac2_tampering_with_the_post_quantum_half_changes_the_secret() {
    let (pk, sk) = HybridKem::generate(&mut OsRng);
    let (ct, sender_secret) = HybridKem::encapsulate(&pk, &mut OsRng).unwrap();

    let mut bytes = ct.as_bytes().to_vec();
    bytes[sizes::X25519_SHARED] ^= 0x01; // first byte of the ML-KEM half
    let tampered = HybridKemCiphertext::from_bytes(&bytes).unwrap();

    // ML-KEM rejects implicitly: decapsulation succeeds but yields an unrelated secret,
    // so the session simply never agrees. What must never happen is the same secret.
    if let Ok(secret) = HybridKem::decapsulate(&sk, &tampered) {
        assert_ne!(secret, sender_secret);
    }
}

#[test]
fn ac2_tampering_with_the_classical_half_changes_the_secret() {
    let (pk, sk) = HybridKem::generate(&mut OsRng);
    let (ct, sender_secret) = HybridKem::encapsulate(&pk, &mut OsRng).unwrap();

    let mut bytes = ct.as_bytes().to_vec();
    bytes[0] ^= 0x01;
    let tampered = HybridKemCiphertext::from_bytes(&bytes).unwrap();

    if let Ok(secret) = HybridKem::decapsulate(&sk, &tampered) {
        assert_ne!(secret, sender_secret);
    }
}

// AC-5: values come from the OS CSPRNG. Randomness cannot be proven by a test; what can be
// checked from outside is that nothing is deterministic where the spec says it must not be.

#[test]
fn ac5_independently_generated_keys_never_repeat() {
    let (kem_a, _) = HybridKem::generate(&mut OsRng);
    let (kem_b, _) = HybridKem::generate(&mut OsRng);
    let (sig_a, _) = CompositeSig::generate();
    let (sig_b, _) = CompositeSig::generate();
    let aead_a = AeadKey::generate(&mut OsRng);
    let aead_b = AeadKey::generate(&mut OsRng);

    assert_ne!(kem_a.as_bytes(), kem_b.as_bytes());
    assert_ne!(sig_a.as_bytes(), sig_b.as_bytes());
    assert_ne!(aead_a.as_bytes(), aead_b.as_bytes());
}

#[test]
fn ac5_random_nonces_do_not_collide() {
    let mut seen = std::collections::HashSet::new();
    for _ in 0..10_000 {
        let nonce = Nonce::random(&mut OsRng);
        assert!(seen.insert(*nonce.as_bytes()), "a random nonce repeated");
    }
}

#[test]
fn ac5_two_encapsulations_to_the_same_key_differ() {
    let (pk, _) = HybridKem::generate(&mut OsRng);

    let (ct_a, ss_a) = HybridKem::encapsulate(&pk, &mut OsRng).unwrap();
    let (ct_b, ss_b) = HybridKem::encapsulate(&pk, &mut OsRng).unwrap();

    assert_ne!(ct_a.as_bytes(), ct_b.as_bytes());
    assert_ne!(ss_a, ss_b);
}

// AC-6 (partial): fixed length wire formats leave no ambiguous encoding. The protobuf
// envelope and strict parsing are not built yet; see the note at the bottom.

#[test]
fn ac6_a_signature_is_exactly_3373_bytes_and_any_other_length_is_rejected() {
    let (_pk, sk) = CompositeSig::generate();
    let sig = CompositeSig::sign(domain::SIG_MESSAGE, &sk, b"post").unwrap();
    assert_eq!(sig.as_bytes().len(), 3373);

    let bytes = sig.as_bytes();
    // Only the Ed25519 half: a downgrade to a single algorithm must not parse.
    assert!(CompositeSignature::from_bytes(&bytes[..sizes::ED25519_SIG]).is_err());
    assert!(CompositeSignature::from_bytes(&bytes[..bytes.len() - 1]).is_err());
    let mut longer = bytes.to_vec();
    longer.push(0);
    assert!(CompositeSignature::from_bytes(&longer).is_err());
}

#[test]
fn ac6_domain_tags_follow_one_canonical_shape() {
    for tag in [
        domain::AEAD_MSG_ENCRYPT,
        domain::AEAD_STORAGE_ENCRYPT,
        domain::AEAD_BACKUP_SHARD,
        domain::KEM_X3DH_INIT,
        domain::SIG_MESSAGE,
        domain::SIG_DEVICE_PROV,
        domain::SIG_PROVISIONING_CERT,
        domain::KDF_KEM_COMBINE,
    ] {
        assert!(
            validate_domain_tag(tag).is_ok(),
            "{} does not pass the validator",
            String::from_utf8_lossy(tag)
        );
    }
}

// Composite signatures back public post authenticity (spec "Public content: signed, not
// sealed"). They are tested here because AC-7's certificate chain depends on them.

#[test]
fn composite_signature_verifies_only_for_the_same_domain_and_message() {
    let (pk, sk) = CompositeSig::generate();
    let sig = CompositeSig::sign(domain::SIG_MESSAGE, &sk, b"public post").unwrap();

    assert!(CompositeSig::verify(domain::SIG_MESSAGE, &pk, b"public post", &sig).is_ok());
    assert!(CompositeSig::verify(domain::SIG_MESSAGE, &pk, b"altered post", &sig).is_err());
    assert!(CompositeSig::verify(domain::SIG_ENVELOPE, &pk, b"public post", &sig).is_err());
}

#[test]
fn composite_signature_fails_when_either_half_is_forged() {
    let (pk, sk) = CompositeSig::generate();
    let sig = CompositeSig::sign(domain::SIG_MESSAGE, &sk, b"post").unwrap();

    let mut ed_forged = sig.as_bytes().to_vec();
    ed_forged[0] ^= 0x01;
    let mut pq_forged = sig.as_bytes().to_vec();
    pq_forged[sizes::ED25519_SIG + 10] ^= 0x01;

    for forged in [ed_forged, pq_forged] {
        let forged = CompositeSignature::from_bytes(&forged).unwrap();
        assert!(CompositeSig::verify(domain::SIG_MESSAGE, &pk, b"post", &forged).is_err());
    }
}

// AC-7: provisioning chain and backup / recovery

const NOW: u64 = 1_800_000_000;
const ONE_YEAR: u64 = 365 * 24 * 3600;

#[test]
fn ac7_a_device_is_provisioned_through_mik_then_dpk_then_dik() {
    let mik = MasterIdentityKey::generate();
    let (dpk, provisioning_cert) = DeviceProvisioningKey::generate_and_certify(&mik).unwrap();
    let dik = DeviceIdentityKey::generate(&dpk, "device-01", NOW, NOW + ONE_YEAR).unwrap();

    // The whole chain checks out, link by link.
    assert!(provisioning_cert.verify().is_ok());
    assert_eq!(
        provisioning_cert.mik_public.as_bytes(),
        mik.public().as_bytes()
    );
    assert_eq!(
        provisioning_cert.dpk_public.as_bytes(),
        dpk.public().as_bytes()
    );
    assert!(dik.certificate().verify(NOW).is_ok());
    assert_eq!(
        dik.certificate().issuer_public.as_bytes(),
        dpk.public().as_bytes()
    );

    // And the device can sign posts that verify under its certified key.
    let sig = dik.sign(domain::SIG_MESSAGE, b"first post").unwrap();
    assert!(CompositeSig::verify(domain::SIG_MESSAGE, dik.public(), b"first post", &sig).is_ok());
}

#[test]
fn ac7_a_provisioning_certificate_from_another_account_does_not_verify() {
    let mik = MasterIdentityKey::generate();
    let attacker = MasterIdentityKey::generate();
    let (_dpk, mut cert) = DeviceProvisioningKey::generate_and_certify(&mik).unwrap();

    // Claim the DPK belongs to the attacker's account without the attacker's signature.
    cert.mik_public = attacker.public().clone();

    assert!(cert.verify().is_err());
}

#[test]
fn ac7_a_device_certificate_stops_verifying_once_it_expires() {
    let mik = MasterIdentityKey::generate();
    let (dpk, _) = DeviceProvisioningKey::generate_and_certify(&mik).unwrap();
    let dik = DeviceIdentityKey::generate(&dpk, "device-01", NOW, NOW + ONE_YEAR).unwrap();

    assert!(dik.certificate().verify(NOW + ONE_YEAR - 1).is_ok());
    assert!(matches!(
        dik.certificate().verify(NOW + ONE_YEAR),
        Err(Error::KeyExpired)
    ));
    assert!(dik.certificate().verify(NOW - 1).is_err());
}

#[test]
fn ac7_a_device_certificate_cannot_be_moved_to_another_device_id() {
    let mik = MasterIdentityKey::generate();
    let (dpk, _) = DeviceProvisioningKey::generate_and_certify(&mik).unwrap();
    let dik = DeviceIdentityKey::generate(&dpk, "device-01", NOW, NOW + ONE_YEAR).unwrap();

    let mut moved = dik.certificate().clone();
    moved.device_id = "device-02".into();

    assert!(moved.verify(NOW).is_err());
}

#[test]
fn ac7_any_three_of_five_shards_restore_a_key_that_signs_as_the_original() {
    let mik = MasterIdentityKey::generate();
    let public = mik.public_bytes();
    let package =
        BackupRecoveryKey::create(&mik, b"correct horse", fast_backup_params(), &mut OsRng)
            .unwrap();
    assert_eq!(package.shards.len(), 5);
    assert_eq!(package.threshold, 3);

    let s = &package.shards;
    for picks in [[0, 1, 2], [0, 2, 4], [1, 3, 4], [2, 3, 4]] {
        let chosen: Vec<_> = picks.iter().map(|&i| &s[i]).collect();
        let secret = BackupRecoveryKey::recover(&package, b"correct horse", &chosen).unwrap();
        let restored = MasterIdentityKey::restore(&secret, &public).unwrap();

        let sig = restored
            .sign(domain::SIG_IDENTITY_PROOF, b"it is me")
            .unwrap();
        assert!(
            CompositeSig::verify(domain::SIG_IDENTITY_PROOF, mik.public(), b"it is me", &sig)
                .is_ok(),
            "shards {picks:?} restored a key that does not sign as the original"
        );
    }
}

#[test]
fn ac7_recovery_fails_closed() {
    let mik = MasterIdentityKey::generate();
    let package =
        BackupRecoveryKey::create(&mik, b"correct horse", fast_backup_params(), &mut OsRng)
            .unwrap();
    let s = &package.shards;

    // Too few shards.
    assert!(BackupRecoveryKey::recover(&package, b"correct horse", &[&s[0], &s[1]]).is_err());

    // Wrong passphrase.
    assert!(BackupRecoveryKey::recover(&package, b"wrong horse", &[&s[0], &s[1], &s[2]]).is_err());

    // A tampered shard.
    let mut tampered = s[2].clone();
    let last = tampered.sealed.len() - 1;
    tampered.sealed[last] ^= 0x01;
    assert!(
        BackupRecoveryKey::recover(&package, b"correct horse", &[&s[0], &s[1], &tampered]).is_err()
    );

    // A relabelled shard: index is bound as AAD, so swapping labels must fail.
    let mut relabelled = s[2].clone();
    relabelled.index = 4;
    assert!(
        BackupRecoveryKey::recover(&package, b"correct horse", &[&s[0], &s[1], &relabelled])
            .is_err()
    );
}

#[test]
fn ac7_an_empty_passphrase_is_refused() {
    let mik = MasterIdentityKey::generate();

    let result = BackupRecoveryKey::create(&mik, b"", fast_backup_params(), &mut OsRng);

    assert!(matches!(result, Err(Error::InvalidArgument(_))));
}

#[test]
fn ac7_backup_default_cost_matches_spec() {
    // Spec: Argon2id, 19 MiB, 2 iterations, 1 lane.
    let params = BackupParams::default();

    assert_eq!(params.m_cost, 19 * 1024);
    assert_eq!(params.t_cost, 2);
    assert_eq!(params.p_cost, 1);
}

#[test]
fn ac7_secret_material_never_appears_in_debug_output() {
    let mik = MasterIdentityKey::generate();
    let secret = mik.secret_bytes();
    let printed = format!("{mik:?}");

    // The first 16 secret bytes, hex encoded, must not show up anywhere in the output.
    let secret_hex: String = secret[..16].iter().map(|b| format!("{b:02x}")).collect();
    assert!(!printed.contains(&secret_hex));
}

// NOT COVERED (see the /test report):
// AC-2 X3DH/PQXDH, AC-3 Double Ratchet, AC-4 PSI, AC-6 protobuf envelope and strict parsing:
//   not built, and the spec does not name their Rust API yet (owed to /architect).
// AC-7 revocation: no revocation API exists, only an unused Error::KeyRevoked variant.
// AC-8 independent implementations in TypeScript, Swift, Kotlin: not testable from Rust.
