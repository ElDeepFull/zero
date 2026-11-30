# crypto-core

## Overview

The cryptographic core of Zéro, implementing `docs/specs/0001-cryptographic-foundations-protocols.md`. It composes audited crates into the key hierarchy, hybrid post quantum KEM and signatures, AEAD and backup. Built as `rlib`, `cdylib` and `staticlib` so mobile and web clients can link it later.

## Key files

| File | Owns |
|---|---|
| `src/constants.rs` | every domain separation tag, algorithm id and size, plus the tag validator |
| `src/error.rs` | the single `Error` enum used by every module |
| `src/kdf.rs` | HKDF-SHA256, BLAKE3, secret combining |
| `src/kem.rs` | hybrid `X25519 \|\| ML-KEM-768` |
| `src/sig.rs` | composite `Ed25519 \|\| ML-DSA-65`, both halves must verify |
| `src/aead.rs` | ChaCha20-Poly1305 with the domain tag bound into AAD |
| `src/keys.rs` | MIK, device certificates, `KeyStore`, Shamir backup |
| `build.rs` | compiles `../proto/*.proto` with prost and a vendored `protoc` |

## Conventions

- Every derivation, encryption and signature takes a domain tag from `constants::domain`. Tags look like `ZERO-<KIND>-v1-<PURPOSE>`, uppercase ASCII, versioned. Add a new tag there, never inline a byte string.
- Hybrid means both halves: a hybrid KEM secret combines both shared secrets; a composite signature is valid only if both signatures verify.
- Secret types derive or implement `Zeroize`, and their `Debug` is redacted. Tests assert that `Debug` never prints secret bytes.
- Sizes are constants in `constants::sizes` and tests assert they agree with the underlying crates.
- `README.md` in `zero/` keeps the module status table; update it when a module changes state.

## Gotchas

- `protoc` is not needed on the machine: `build.rs` uses `protoc-bin-vendored`. The protos compile but no Rust mapping is wired yet.
- Not started yet: `vrf` (RFC 9381), `psi` (OPPRF), `ratchet` (X3DH/PQXDH + Double Ratchet).
- No NIST ACVP or cross language test vectors yet; do not claim interoperability.

## Agent skills

- [zeroize-audit](../../.claude/skills/zeroize-audit/): `trailofbits/skills`, checks secrets are wiped, including wipes the compiler optimizes away
- [constant-time-analysis](../../.claude/skills/constant-time-analysis/): `trailofbits/skills`, timing side channels in crypto code
- [wycheproof](../../.claude/skills/wycheproof/): `trailofbits/skills`, Project Wycheproof attack vectors for AEAD, X25519, Ed25519

## Related specs

- `docs/specs/0001-cryptographic-foundations-protocols.md`

_Drafted by /audit from the repo, worth a quick human pass. Edit freely: once a line stops matching this draft, later runs treat it as curated and will flag rather than overwrite it._
