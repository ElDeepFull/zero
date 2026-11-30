# Zéro

A public social network with zero metadata: posts are public, but who wrote them, who reads them, and who follows whom never reach a server. The threat model and features live in `docs/scope/scope.md`.

## Stack

- **Language / Runtime**: Rust 1.92.0 (pinned in `zero/rust-toolchain.toml`), edition 2021
- **Framework**: none; a Cargo workspace in `zero/` with four library crates (`crypto-core`, `transport`, `relay`, `client`)
- **Key dependencies**: RustCrypto (`chacha20poly1305`, `hkdf`, `argon2`, `ml-kem`), dalek (`x25519`, `ed25519`, `curve25519`), `pqcrypto-dilithium` (PQClean), `arti-client` 0.39 (Tor, optional), `prost` (protobuf)
- **Package manager**: cargo (workspace dependencies declared once in `zero/Cargo.toml`)

## Build approach

**Tracer Bullet**: thin end to end thread through every layer first, then thicken.

## Commands

Run from `zero/`. The `Makefile` sets `CARGO_HOME=../.cargohome` because `~/.cargo` is read only on this machine; outside make, export it yourself.

```bash
make test          # cargo test --workspace, host toolchain
make lint          # cargo fmt --check + clippy, warnings are errors
make arti          # check the transport crate with the real Tor implementation
make test-docker   # same suite inside the pinned image (how CI runs)
make lint-docker
make audit         # cargo audit inside the image
cargo test -p zero-relay   # one crate
```

## Specs

Stored in `docs/specs/`. Format: `docs/specs/NNNN-title.md`. Crates cite the spec and AC they implement in their module docs (for example `Spec 0002, AC-5`).

## Rules

- Never hand roll a cryptographic primitive. Compose audited crates (RustCrypto, dalek, PQClean); this project owns only protocol glue.
- Every crate root carries `#![deny(unsafe_code)]` and `#![warn(missing_docs)]`. Keep both on any new crate.
- Privacy promises are enforced by structure and proven by tests, not by comments: if a property matters (no address, no egress, no fallback), write a test that fails when it breaks, including tests that read the crate's own source.
- No `unwrap` or panic in protocol paths; return the crate's error type. `Debug` output never prints secret bytes.
- Secrets are zeroized on drop, compared in constant time (`subtle`).
- Keep dependency trees small and justified; a comment in `Cargo.toml` explains every unusual dependency or feature flag.
- Default features must build and test without network, Tor, or system libraries (no OpenSSL, no system SQLite).
- Module docs open with what the module guarantees and why; comments explain intent, in plain English.

## Git

- integration: on
- base branch: `Development` (all work and commits go here, or on branches cut from it)
- `main`: never commit or push to it directly; merging into `main` is the engineer's call

## Agent skills

- [scope](.claude/skills/scope/), [audit](.claude/skills/audit/), [architect](.claude/skills/architect/), [develop](.claude/skills/develop/), [check](.claude/skills/check/), [test](.claude/skills/test/), [document](.claude/skills/document/), [sync](.claude/skills/sync/), [debug](.claude/skills/debug/): `ElDeepFull/skills`, the engineering workflow (scope, specs, build, verify, review, sync)
- [property-based-testing](.claude/skills/property-based-testing/): `trailofbits/skills`, proptest suites for encode/decode pairs, padding, handles, validators
- [supply-chain-risk-auditor](.claude/skills/supply-chain-risk-auditor/): `trailofbits/skills`, advisories and abandoned upstreams across `Cargo.lock` (the Arti tree especially)

## Context files

- [zero/crypto-core/AGENTS.md](zero/crypto-core/AGENTS.md): key hierarchy, hybrid KEM and signatures, domain tags (spec 0001)
- [zero/transport/AGENTS.md](zero/transport/AGENTS.md): the only network egress, Tor via Arti, no fallback (spec 0002)
- [zero/relay/AGENTS.md](zero/relay/AGENTS.md): blind blob relay, source policed by architecture tests (spec 0002)
- [zero/client/AGENTS.md](zero/client/AGENTS.md): device only state, never touches the transport (spec 0002)

_Drafted by /audit from the repo, worth a quick human pass. Edit freely: once a line stops matching this draft, later runs treat it as curated and will flag rather than overwrite it._
