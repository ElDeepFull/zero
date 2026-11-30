# Zéro crypto core

Rust implementation of [`docs/specs/0001-cryptographic-foundations-protocols.md`](../docs/specs/0001-cryptographic-foundations-protocols.md).

## Design rule: compose audited crates, never hand roll primitives

This crate contains **no low level cryptography of its own**. It composes well known
implementations and owns only the protocol glue: key hierarchy, hybrid KEM composition,
domain separation, and wire formats.

| Concern | Crate | Why |
|---|---|---|
| AEAD `ChaCha20-Poly1305` | [`chacha20poly1305`](https://crates.io/crates/chacha20poly1305) | RustCrypto, constant time, widely reviewed |
| HKDF-SHA256 | [`hkdf`](https://crates.io/crates/hkdf) + [`sha2`](https://crates.io/crates/sha2) | RFC 5869, RustCrypto |
| BLAKE3 | [`blake3`](https://crates.io/crates/blake3) | Official implementation |
| X25519 | [`x25519-dalek`](https://crates.io/crates/x25519-dalek) | dalek-cryptography |
| Ed25519 | [`ed25519-dalek`](https://crates.io/crates/ed25519-dalek) | dalek-cryptography |
| ristretto255 group | [`curve25519-dalek`](https://crates.io/crates/curve25519-dalek) | for VRF / OPRF arithmetic |
| ML-KEM-768 (FIPS 203) | [`ml-kem`](https://crates.io/crates/ml-kem) | RustCrypto, `KemCore` API |
| ML-DSA-65 / Dilithium3 (FIPS 204) | [`pqcrypto-dilithium`](https://crates.io/crates/pqcrypto-dilithium) | bindings to the PQClean reference implementation |
| Constant time compare | [`subtle`](https://crates.io/crates/subtle) | dalek-cryptography |
| Secret wiping | [`zeroize`](https://crates.io/crates/zeroize) | RustCrypto |
| Passphrase KDF | [`argon2`](https://crates.io/crates/argon2) | Argon2id, PHC winner, RustCrypto |
| Secret sharing | [`sharks`](https://crates.io/crates/sharks) | Shamir over GF(2^8), zeroizing shares |

Signal Protocol documents the *protocols* we follow (X3DH/PQXDH, Double Ratchet, sealed
sender, OPPRF based private contact discovery). We implement against those specifications
rather than forking `libsignal`, so the licensing and the maintenance burden stay ours and
the code stays auditable line by line.

## Status

| Module | State |
|---|---|
| `constants` | done: domain tags, algorithm ids, sizes, tag validator |
| `error` | done: one error enum, no panics in protocol paths |
| `kdf` | done: HKDF-SHA256, BLAKE3, secret combining |
| `kem` | done: hybrid `X25519 \|\| ML-KEM-768` encapsulate/decapsulate |
| `sig` | done: composite `Ed25519 \|\| ML-DSA-65`, both halves must verify |
| `transport` | done (default build): `Client`, operation classes, padding, no-fallback rule |
| `transport` + `arti` | compiles: Tor via Arti, per class isolation; real bootstrap is an ignored test |
| `aead` | done: ChaCha20-Poly1305, domain tag mandatory and bound into AAD |
| `vrf` | not started: RFC 9381 ECVRF |
| `psi` | not started: OPPRF client and server |
| `keys` | done: MIK, certified DPK, device certificates, `KeyStore`, Shamir backup |
| `ratchet` | not started: X3DH/PQXDH + Double Ratchet |
| `proto` | protos compile; no Rust mapping wired yet |

## Build

The toolchain is pinned in `rust-toolchain.toml` (1.92.0). `protoc` is not required: `build.rs`
uses the vendored binary from `protoc-bin-vendored`, so the `.proto` files compile anywhere.

On this machine `~/.cargo` is read only, so builds point `CARGO_HOME` at a workspace directory
(already git ignored). The `Makefile` does that for you:

```bash
make test          # workspace tests with the pinned toolchain
make lint          # fmt check + clippy, warnings are errors
make arti          # transport crate with the Tor implementation
```

Container builds, which is how CI runs and needs no host dependencies:

```bash
make test-docker   # builds the pinned image, runs the suite inside it
make lint-docker
make arti-docker   # no host OpenSSL or SQLite needed
```

Two deliberate choices in the image: `rustls` instead of `native-tls` (no OpenSSL), and SQLite
compiled from source through `tor-dirmgr`'s `static` feature (no system `libsqlite3`). Both are
also what mobile targets require.

## Test coverage today

`cargo test` runs 58 tests:

- domain tag validator, including the version marker and illegal characters
- declared sizes are internally consistent (`HYBRID_KEM_PK == X25519_PK + ML_KEM_768_PK`, …)
- HKDF determinism, domain separation, rejection of empty output
- BLAKE3 keyed vs unkeyed differ
- secret combining binds every input
- KEM: encapsulate/decapsulate round trip, distinct encapsulations differ, wrong key does not
  recover the secret, tampering with the classical half changes the combined secret,
  serialization round trips, wrong lengths rejected, `Debug` never prints secret bytes
- AEAD: round trip, empty plaintext, zero nonce for single use keys, tampered ciphertext,
  wrong key, wrong AAD, **wrong domain tag** (cross context replay), invalid tag rejected,
  truncated input, 1 MiB payload, nonce travels with the ciphertext, redacted `Debug`
- signatures: sign/verify, wrong message, wrong key, **wrong domain tag**, tampered Ed25519
  half, tampered ML-DSA half, serialization round trip, tag separator collision, sizes
  asserted against the PQClean build and FIPS 204
- key hierarchy: keystore round trip, key id validation, MIK signing, provisioning
  certificate verify and forged-issuer rejection, device certificate binding to device id,
  expiry, invalid validity window, field encoding ambiguity
- backup: any 3 of 5 shards recover and the restored key signs verifiably under the original
  public key, too few shards, wrong passphrase, tampered shard, **relabelled shard index**,
  empty passphrase

## Not yet proven

These are open obligations from the spec, tracked in `docs/specs/0001-…`:

- ML-KEM / ML-DSA test vectors cross checked against NIST ACVP
- cross language vectors (Rust ↔ TypeScript ↔ Swift ↔ Kotlin)
- formal verification of X3DH, Double Ratchet and PSI (ProVerif or Tamarin)
- side channel review of the composed protocols, not just the leaf crates
