# 0001. Cryptographic foundations & protocols

**Date**: 2026-11-15
**Status**: Proposed

## Summary

This spec defines every cryptographic primitive, protocol, key hierarchy, and data format used across the Zéro network. It is the single source of truth for all crypto decisions — no implementation may invent its own primitives or deviate from these choices. Covers AEAD, KEM, signatures, VRF, PRF, ratchet construction, PSI protocol, post-quantum hybrid strategy, domain separation, and serialization.

## Context

Zéro is a **public broadcast** social network defending against a state-level adversary that can compel operators, observe traffic, and correlate timing and volume. Because anyone may read a public post, the cryptographic layer must not pretend to make public content confidential. It must instead ensure: (1) **authenticity and integrity** of public content through signatures (a forged or altered post must never verify), (2) **confidentiality of the private layer** — the social graph, direct messages, device certificates and backup material — which is where confidentiality has real meaning, (3) **forward secrecy** and **post-compromise security** for every private session, (4) **zero metadata leakage** of the graph and of read behaviour to relays and discovery services, (5) **post-quantum resilience** from day one, and (6) **implementability** — every choice must have mature, audited libraries in Rust, TypeScript, and mobile targets. No "crypto agility" that enables downgrade attacks; one pinned suite per version, with a defined upgrade path.

**Explicit non-goal.** Post confidentiality. A public post is public: encrypting it under a key any reader can obtain is theatre. Posts are signed, not sealed, and the wire format is designed so a relay can serve a single cacheable blob to every reader.

**Amendment note.** An earlier draft of this section claimed "confidentiality of all content and social graph". That was wrong for a public broadcast product and has been replaced by the split above. The distinction is load bearing: it decides which parts of the system need AEAD, which need only signatures, and which need per-recipient key wrapping.

## Requirements

**User stories**:
- As a user, I want all my messages, posts, videos, and social graph encrypted so that no relay, server, or legal order can reveal them.
- As a user, I want my contacts to discover me without uploading my address book or revealing my social graph to any party.
- As a developer, I want a single, versioned crypto spec so that iOS, Android, Desktop, and Web clients interoperate perfectly.

**Acceptance criteria** (the contract):
- **AC-1**: Every encryption operation uses an authenticated encryption scheme with explicit domain separation; no ciphertext is malleable or replayable across contexts.
- **AC-2**: All key exchanges use a post-quantum hybrid KEM (classical + ML-KEM-768) with explicit domain separation; classical-only fallback is not permitted in v1.
- **AC-3**: The Double Ratchet provides forward secrecy and post-compromise security for every 1:1 and group session; key rotation occurs on every message sent and received.
- **AC-4**: Private Set Intersection (PSI) for contact discovery reveals nothing to the server — neither the intersection size nor any individual membership.
- **AC-5**: Every cryptographic value (keys, nonces, tags, signatures, VRF outputs) is generated using a CSPRNG seeded from the OS entropy source; no deterministic derivation except where explicitly specified (HKDF).
- **AC-6**: Serialization is canonical, versioned, and parsing-safe; no ambiguous encodings; unknown fields are rejected in strict mode.
- **AC-7**: Key hierarchy supports device provisioning, revocation, and secure backup/recovery without exposing master key material to the user or any server.
- **AC-8**: All primitives have at least two independent, audited implementations in the target languages (Rust, TypeScript/WASM, Swift, Kotlin).

## Options considered

### Option 1: Conservative classical-only (X25519 + Ed25519 + AES-GCM)
**Pros**:
- Mature, widely implemented, hardware-accelerated everywhere
- Simpler implementation, smaller binaries
- No PQ migration complexity

**Cons**:
- **Fails AC-2** — vulnerable to store-now-decrypt-later by state adversary
- No post-quantum resilience; would require emergency migration later

### Option 2: Pure post-quantum (ML-KEM-768 + ML-DSA-65 + AES-GCM)
**Pros**:
- Future-proof; no hybrid complexity
- Cleaner code paths

**Cons**:
- ML-DSA signatures are large (~2.5KB); impacts bandwidth on mobile
- Less battle-tested in production; fewer audited mobile libs
- Risk if PQ standards change (NIST still finalizing)

### Option 3: Hybrid classical + post-quantum (X25519+ML-KEM-768, Ed25519+ML-DSA-65) — **CHOSEN**
**Pros**:
- Meets AC-2: breaks either classical or PQ alone
- X25519/Ed25519 have hardware acceleration; ML-KEM/ML-DSA software fallback
- NIST-approved hybrid construction (concatenation KEM, composite signatures)
- Migration path: drop classical when PQ fully standardized and deployed

**Cons**:
- Larger keys/ciphertexts (hybrid KEM ~1.2KB vs 32B; composite sig ~3KB vs 64B)
- More complex implementation; must avoid downgrade/logic errors
- Two code paths to audit

### Option 4: Custom/novel primitives (e.g., isogenies, lattice-based ratchets)
**Pros**:
- Potential efficiency gains

**Cons**:
- **Violates AC-8** — no mature audited implementations
- Unacceptable risk for state-level threat model

## Decision

**Chosen option**: Option 3 — Hybrid classical + post-quantum (X25519+ML-KEM-768 for KEM, Ed25519+ML-DSA-65 for signatures, ChaCha20-Poly1305 for AEAD, HKDF-SHA256 for PRF, ECVRF for VRF, BLAKE3 for hashing).

**Implementation**: `zero/crypto-core` (Rust), built only from audited crates. See the *Implementation dependencies* table below and `zero/README.md`.

## Rationale

Hybrid KEM (X25519 || ML-KEM-768) provides defense-in-depth: an attacker must break both classical ECDH and ML-KEM to recover session keys. Composite signatures (Ed25519 || ML-DSA-65) provide the same for authentication. ChaCha20-Poly1305 is preferred over AES-GCM for software performance and side-channel resistance on mobile. BLAKE3 is faster than SHA-256 and supports keyed hashing/PRF natively. ECVRF (secp256k1 or ristretto255) enables verifiable pseudorandom functions for username proofs and PSI. HKDF-SHA256 is the standard KDF for key derivation. All choices have multiple audited implementations (libsodium, ring, dalek, pqclean, crysol, liboqs).

## Implementation dependencies

No primitive in this spec is implemented from scratch. Every primitive maps to an audited
crate; this project owns only the composition (key hierarchy, hybrid KEM, domain separation,
wire formats). That is the answer to "how do we avoid asking auditors to review home made
cryptography": they review protocol glue over libraries that are already reviewed.

| Role | Crate | Notes |
|---|---|---|
| AEAD | `chacha20poly1305` | RustCrypto |
| KDF | `hkdf` + `sha2` | RFC 5869 |
| Hash / PRF | `blake3` | official |
| X25519 | `x25519-dalek` | dalek |
| Ed25519 | `ed25519-dalek` | dalek |
| ristretto255 | `curve25519-dalek` | group arithmetic |
| ML-KEM-768 | `ml-kem` | RustCrypto, FIPS 203, `KemCore` |
| ML-DSA-65 | `pqcrypto-dilithium` | bindings to PQClean (FIPS 204 parameter set) |
| VRF | `ecvrf` | RFC 9381 ECVRF-EDWARDS25519-SHA512-TAI |
| OPRF (PSI) | `voprf` | RFC 9497, ristretto255-SHA512 suite |
| Constant time | `subtle` | comparisons |
| Secret wiping | `zeroize` | drop hygiene |
| Passphrase KDF | `argon2` | Argon2id, PHC winner, RustCrypto |
| Secret sharing | `sharks` | Shamir over GF(2^8), zeroizing shares |

Signal Protocol is used as the **specification** for X3DH/PQXDH, Double Ratchet, sealed sender
and OPPRF contact discovery. We do not fork `libsignal`: forking ties us to their release
cadence and license, while following the published specifications keeps the code ours and
individually auditable.

## Feature design

### Primitives table

| Purpose | Primitive | Parameters | Domain separation tag |
|---|---|---|---|
| Symmetric encryption (AEAD) | ChaCha20-Poly1305 | 256-bit key, 96-bit nonce, 128-bit tag | `ZERO-AEAD-v1-<context>` |
| Key encapsulation (KEM) | Hybrid: X25519 \|\| ML-KEM-768 | X25519: 32B pk/sk, 32B ct/ss; ML-KEM-768: 1184B pk, 2400B sk, 1088B ct, 32B ss | `ZERO-KEM-v1-<context>` |
| Signatures | Composite: Ed25519 \|\| ML-DSA-65 | Ed25519: 32B pk, 32B seed, 64B sig; ML-DSA-65: 1952B pk, 4032B sk, 3309B sig; composite: 1984B pk, 4064B sk, 3373B sig | `ZERO-SIG-v1-<context>` |
| Hash / PRF | BLAKE3 (keyed) | 256-bit key, variable output | `ZERO-PRF-v1-<context>` |
| Key derivation | HKDF-SHA256 | IKM, salt, info | `ZERO-KDF-v1-<context>` |
| VRF | ECVRF-EDWARDS25519-SHA512-TAI (RFC 9381) | 32B sk, 32B pk, 80B proof, 64B output | `ZERO-VRF-v1-<context>` |
| PSI (OPPRF) | OPRF ristretto255-SHA512 (RFC 9497) | 32B sk, 32B pk, 32B input, 32B output | `ZERO-PSI-v1-<context>` |

> **Domain separation**: Every cryptographic operation MUST prepend the domain separation tag to the input (or use as `info` in HKDF, `context` in AEAD). Tags are ASCII, uppercase, versioned. Example: `ZERO-AEAD-v1-MSG-ENCRYPT` for message encryption, `ZERO-AEAD-v1-STORAGE-ENCRYPT` for local storage.

### Public content: signed, not sealed

A post is `(author DIK signature, body, media references)`. Readers verify the signature against
the author's device certificate chain (DIK ← DPK ← MIK). No per-recipient key wrapping happens
for public posts, for three reasons:

1. **It would be theatre.** Any reader, including the adversary, can obtain the key.
2. **It would destroy caching.** One ciphertext per post serves every reader; one ciphertext per
   follower multiplies storage and bandwidth by the follower count and makes CDN caching useless.
3. **It would not help against the stated threat.** Content confidentiality is not the claim;
   graph and read privacy is.

Encryption at rest on relays remains an option an operator may enable, and is orthogonal to the
protocol: a relay that stores opaque blobs cannot index them either way.

### Composite signature hardening

Three rules, all enforced in `zero/crypto-core/src/sig.rs`:

1. **Both halves, always.** Verification runs Ed25519 and ML-DSA-65 unconditionally and
   combines the results with a bitwise AND, so timing does not reveal which half failed.
2. **Domain bound.** The signed message is `tag || 0x00 || msg`. The separator byte stops a
   collision between tag `A-B` with message `C` and tag `A` with message `B-C`.
3. **Fixed layout.** A signature is exactly 3373 bytes. There is no encoding where one half
   is "absent" and an attacker could downgrade to a single algorithm.

### AEAD nonce policy

The domain tag is mandatory in the API and is mixed into the associated data, so a message
sealed for one context cannot be opened under another even with the same key. Session
messages use single use message keys and the all zero nonce; long lived keys (storage,
notifications) must use random 96 bit nonces, limited to roughly 2^32 messages per key.

### Key hierarchy

```
Master Identity Key (MIK)
  │  composite Ed25519 || ML-DSA-65, one per account
  │  stored in the platform keystore (Secure Enclave / StrongBox / encrypted DB)
  │
  ├── ProvisioningCertificate        MIK signs the DPK public key
  │     └── DeviceProvisioningKey (DPK)   composite, one per account
  │           └── DeviceCertificate  DPK signs a DIK public key + device id + validity
  │                 └── DeviceIdentityKey (DIK)   composite, one per device, expires
  │
  ├── Prekey Bundle (for X3DH/PQXDH)
  │     ├── Signed Prekey (SPK)   X25519 || ML-KEM-768, rotated weekly
  │     ├── One-Time Prekeys      X25519 || ML-KEM-768, batch of 100
  │     └── DIK signature over the bundle
  │
  └── BackupRecoveryKey (BRK)     Shamir 3 of 5 over the MIK secret,
                                  each shard sealed with an Argon2id derived key
```

**Amendment: the DPK is certified, not derived.** An earlier draft said
`DPK = HKDF(MIK, "ZERO-KDF-v1-DEVICE-PROV", device_id)`. That is not implementable for a
composite key: ML-DSA-65 key generation consumes fresh randomness and PQClean exposes no
seeded keygen, so a signing key cannot be derived from another secret without dropping the
post quantum half. The chain therefore uses certification: the DPK is generated normally and
the MIK signs a `ProvisioningCertificate` over its public key. The trust property is
identical (only the account holder can authorise a provisioning key), and no non standard
derivation is introduced.

**Consequence to respect in the client:** an ML-DSA-65 public key cannot be recomputed from
the secret key. Any restore path (backup, device migration) must persist the public half
alongside the secret half. `MasterIdentityKey::restore` takes both; the API refuses to guess.

### Device certificates

A `DeviceCertificate` binds `device_id`, the DIK public key, `created_at` and `expires_at`,
and is signed by the DPK. Verification checks the signature **and** that
`created_at <= now < expires_at`, returning `KeyExpired` past the window. The field encoding
is length prefixed, so no two field sets can collide into the same signed bytes.

### Backup: Shamir 3 of 5, sealed shards

1. Split the 4064 byte MIK secret into 5 Shamir shares over GF(2^8) (`sharks`), threshold 3.
2. Derive a 32 byte key from the user passphrase with **Argon2id** (default 19 MiB, 2
   iterations, 1 lane; parameters stored in the package so a future hardening is recognised).
3. Seal each share with ChaCha20-Poly1305 under that key. The shard **index is the AAD**, so
   relabelling a shard makes recovery fail rather than silently corrupting the secret.

Recovery needs any 3 sealed shards plus the passphrase. Fewer shards, a wrong passphrase, or a
tampered shard all fail closed.

### Keystore boundary

`KeyStore` is a four method trait (`put`, `get`, `delete`, `list`) returning `Zeroizing`
buffers. Platform code implements it over the Secure Enclave, Android Keystore, or an
encrypted database. This crate ships only `InMemoryKeyStore`, used by tests and by WASM builds
where the browser is the storage boundary. Shipping a file backed "secure" store here would
have been worse than shipping none.

### Session key derivation (X3DH/PQXDH hybrid)

```
Initiator (Alice) → Responder (Bob)

Alice fetches Bob's Prekey Bundle (IK_B, SPK_B, OPK_B, sig_B)

Ephemeral Key (EK_A): X25519 || ML-KEM-768 (fresh per session)

DH1 = X25519(EK_A, IK_B)          || ML-KEM.Encaps(SPK_B)
DH2 = X25519(IK_A, SPK_B)         || ML-KEM.Encaps(IK_B)  // if IK has KEM capability
DH3 = X25519(EK_A, SPK_B)         || ML-KEM.Encaps(SPK_B)
DH4 = X25519(EK_A, OPK_B)         || ML-KEM.Encaps(OPK_B)  // if OPK exists

SK = HKDF(
  salt = ZERO-KDF-v1-X3DH-SALT,
  IKM = DH1 || DH2 || DH3 || DH4,
  info = "ZERO-KDF-v1-SESSION-INIT" || Alice_DID || Bob_DID
)

Initial Chain Key (CK) = SK[0:32]
Initial Root Key (RK) = SK[32:64]
```

### Double Ratchet (per Signal spec, with hybrid KEM)

- **Sending chain**: CK → (MK, CK') via HKDF; MK used for ChaCha20-Poly1305
- **Receiving chain**: symmetric
- **Ratchet step**: on receiving message with new DH ratchet key, compute new RK = HKDF(RK, DH_out), then new CK
- **Header**: each message carries `dh_ratchet_pub` (X25519 || ML-KEM-768 pk), `prev_chain_len`, `msg_num`
- **Post-quantum**: DH_out = X25519 || ML-KEM.Encaps/Decaps; both must succeed

### Group messaging (MLS-inspired, simplified for v1)

- **Sender keys** per participant: each member has a sending key ratchet
- **Group key** derived from pairwise ratchets (tree-based for >50 members v2)
- **Add/remove**: rekey via new sender keys; no transcript consistency in v1 (acceptance criteria AC-3 covers 1:1; group is best-effort)

### PSI Protocol (OPPRF-based, Signal-style)

```
Server holds OPRF key k (ristretto255 sk)
Client has phone contact list: {phone_hash_1, ..., phone_hash_n}

For each contact hash h:
  1. Client blinds: b = Blind(h, r)  // r random
  2. Client sends b to server
  3. Server computes: e = OPRF(k, b) = b^k
  4. Server returns e
  5. Client unblinds: v = Unblind(e, r) = h^k
  6. Client now has v = OPRF(k, h) — deterministic pseudorandom value for h

Client sends {v_1, ..., v_n} to server (or queries via PIR)
Server returns matching usernames for v_i that exist in registry
Server learns: NOTHING (blinded inputs, no intersection size)
Client learns: which of their contacts are on Zéro (via v_i match)
```

**Parameters**: ristretto255, OPRF key rotated quarterly, rate-limited per IP/device, batched requests (min 100, max 1000 per request).

### Serialization

- **Format**: Protocol Buffers (proto3) with custom options for canonical encoding
- **Canonical rules**: fields sorted by tag; varint encoding minimal; no unknown fields accepted in strict mode; length-prefixed framing for streams
- **Versioning**: `message Envelope { uint32 version = 1; bytes payload = 2; }` — version increments on breaking changes; clients support current + 1 previous
- **Parsing safety**: max message size 16MB; max depth 64; reject unknown fields in strict mode (default); lenient mode for migration only

### Post-quantum migration path

| Phase | Trigger | Action |
|---|---|---|
| v1 (now) | — | Hybrid X25519+ML-KEM-768, Ed25519+ML-DSA-65 |
| v2 | NIST finalizes ML-KEM/ML-DSA + 2y deployment | Drop classical; pure ML-KEM-768 + ML-DSA-65 |
| v3 | Cryptanalysis breakthrough | Algorithm upgrade via versioned envelope; dual-sign during transition |

## Build plan

1. **Define primitive constants & domain separation tags** (Rust/TS/Swift/Kotlin shared constants), satisfies **AC-1**, **AC-2**, **AC-5**, **AC-6**
2. **Implement hybrid KEM (X25519+ML-KEM-768) + composite sig (Ed25519+ML-DSA-65)** with test vectors from NIST/PQClean, satisfies **AC-2**, **AC-8**
3. **Implement ChaCha20-Poly1305 AEAD + HKDF-SHA256 + BLAKE3 + ECVRF** with domain separation enforcement, satisfies **AC-1**, **AC-5**, **AC-6**, **AC-8**
4. **Implement key hierarchy** (MIK, certified DPK, DIK certificates, backup shards) behind a `KeyStore` trait, satisfies **AC-7**, **AC-8**
5. **Implement X3DH/PQXDH session initiation** with hybrid DH, satisfies **AC-2**, **AC-3**, **AC-8**
6. **Implement Double Ratchet** (send/receive chains, ratchet step, header format), satisfies **AC-3**, **AC-8**
7. **Implement PSI OPPRF protocol** (client + server) with blinding/unblinding, satisfies **AC-4**, **AC-8**
8. **Implement canonical Protobuf serialization** with versioned envelope, strict parsing, satisfies **AC-6**, **AC-8**
9. **Write cross-language test vectors** (Rust ↔ TypeScript ↔ Swift ↔ Kotlin) for every primitive and protocol, satisfies **AC-8**
10. **Formal verification** (ProVerif/Tamarin) for X3DH + Double Ratchet + PSI models, satisfies **AC-2**, **AC-3**, **AC-4**

## Consequences

**Positive**:
- Single source of truth eliminates crypto fragmentation across clients
- Hybrid PQ from day one defeats store-now-decrypt-later
- Domain separation prevents cross-protocol attacks
- PSI gives true private contact discovery

**Negative / tradeoffs**:
- Larger keys/ciphertexts (~1.2KB KEM, ~3KB sig) — impacts bandwidth, storage, battery
- Hybrid implementation complexity — two code paths, downgrade risk if not careful
- ML-DSA sig size hurts notification payloads (APNs/FCM limits) — may need separate notification key
- Fewer audited mobile libs for ML-KEM/ML-DSA — may need to vendor pqclean/liboqs
- Shamir backup UX is complex — user must secure 3-of-5 shards

**Neutral**:
- Protobuf adds build dependency (protoc) but ensures canonical encoding
- Formal verification is expensive but necessary for GA tier

## Follow-up

- [ ] Benchmark hybrid KEM/sig on target devices (iOS 15+, Android 10+, desktop) — measure latency, battery, binary size
- [ ] Evaluate ML-DSA-65 vs ML-DSA-44 (smaller sig, lower security margin) for notification use case
- [ ] Design PIR (Private Information Retrieval) layer for PSI queries to hide access patterns from server
- [ ] Specify group messaging protocol (MLS or simplified sender keys) — currently best-effort
- [ ] Define key compromise recovery flow (user reports lost device → revoke DIK → rekey sessions)
- [ ] Prekey bundle generation and consumption in code (spec section written, SPK/OPK lifecycle not implemented yet)
- [ ] Argon2id parameter review on target hardware (19 MiB, t=2 is the baseline, mobile may need tuning)

## References

**Project sources** (verifiable, in this repo):
- `docs/scope/scope.md` — Foundation #1 requirement
- `WORKFLOW.md` — GA tier requirements

**Practices & standards**:
- Signal Protocol specification (Double Ratchet, X3DH, Sesame)
- NIST PQC Standards: FIPS 203 (ML-KEM), FIPS 204 (ML-DSA), FIPS 205 (SLH-DSA)
- RFC 9180 (HPKE), RFC 9380 (ECVRF), RFC 5869 (HKDF)
- OPPRF-based PSI: "Private Contact Discovery" (Signal blog), "PIR-based Contact Discovery" (USENIX Security '22)
- Domain separation: "Domain Separation for Cryptographic Primitives" (NIST SP 800-56C)
- Hybrid KEM: "Hybrid Key Encapsulation" (IETF draft)

**Links** (web verified only):
- Signal Protocol: https://signal.org/docs/specifications/doubleratchet/
- NIST PQC: https://csrc.nist.gov/projects/post-quantum-cryptography
- liboqs: https://github.com/open-quantum-safe/liboqs
- pqclean: https://github.com/PQClean/PQClean
- ProVerif: http://proverif.inria.fr/
- RFC 9497 (OPRF): https://www.rfc-editor.org/rfc/rfc9497
- RFC 9381 (VRF): https://www.rfc-editor.org/rfc/rfc9381
- PQClean (reference PQ implementations): https://github.com/PQClean/PQClean