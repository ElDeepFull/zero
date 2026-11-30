# Zéro

A public social network that knows nothing about its users.

Posts on Zéro are public: anyone can read them. What stays private is everything that links a post to a person: who wrote it, who reads it, who follows whom, and private messages.

> **Status: early development.** The cryptographic core and the anonymous transport are being built. There is no app yet, nothing here is ready for real users, and nothing has been audited.

## The promise, stated as a test

A state reads a public post, wants to arrest its author, and asks the platform: *"who is this account?"*

The platform must have **nothing to answer**: no phone number, no email, no IP address used to publish or read, no stable device identifier, no payment method. The content is public, so the state can read it. It must not be able to trace it back to a person.

Every attribution channel has to be closed for this to hold:

| Channel | What Zéro requires |
|---|---|
| Sign up | no personal data, no phone or email verification |
| Publishing | no relay ever sees the author's IP |
| Reading | no relay ever sees the reader's IP |
| Following | stays on the device, the network never learns it |
| Notifications | no stable device identifier held by a push provider |
| Distribution | installing the app is not tied to a named account |
| Payment | no payment method tied to an account |
| Device seizure | encrypted local storage, key in the secure enclave |

**Out of reach, said plainly:** an author who identifies themselves through what they write ("I am the mayor of X"). No cryptography protects against that.

## How it works

Zéro has two kinds of components: **trusted clients**, which hold every secret, and **blind relays**, which store data they cannot attribute.

```
device ──▶ client ──▶ transport (Tor, one circuit per kind of action) ──▶ blind relay
             │                    │
             │                    └── Tor unavailable: offline, never a direct connection
             └── follow list, keys: never leave the device
```

- **No fallback, ever.** If Tor is unavailable, the app is offline. It never takes the direct route "just this once", because one silent fallback would expose exactly the user who needs protection most.
- **Fixed sizes.** Every payload is padded to one of three sizes (4 KiB, 256 KiB, 8 MiB), so its size reveals nothing.
- **Following is local.** Following someone sends nothing over the network. There is no follower count, and an author never learns who follows them.
- **Relays are blind.** A relay stores `(handle, size class, expiry, opaque bytes)` and nothing else: no accounts, no logs, no field able to hold an address. Since it cannot rate limit by address, it asks for a small proof of work bound to each upload.
- **Hybrid post quantum cryptography.** Key exchange combines X25519 with ML-KEM-768, and signatures combine Ed25519 with ML-DSA-65; both halves must hold. No primitive is written by hand: the code composes audited libraries (RustCrypto, dalek, PQClean).

These are not promises in comments. They are enforced by the structure of the code and proven by tests: the relay's test suite reads its own source and fails if an address type or a logging call appears, and the client's test suite proves that following produces zero network requests.

## Repository layout

```
zero/                  Rust workspace
├── crypto-core/       keys, hybrid KEM and signatures, AEAD, backup (spec 0001)
├── transport/         the only network exit: Tor via Arti, isolation, padding (spec 0002)
├── relay/             the blind blob relay (spec 0002)
├── client/            device only state, starting with the follow list (spec 0002)
└── proto/             protobuf wire formats
docs/
├── scope/scope.md     the product scope, features and progress
└── specs/             design decisions, one spec per decision
```

Each crate has its own `AGENTS.md` with its conventions and pitfalls.

## Build and test

You need Rust (the exact version, 1.92.0, is pinned in `zero/rust-toolchain.toml` and installed automatically by `rustup`). Docker is optional.

```bash
cd zero
make test          # run the whole test suite
make lint          # formatting check and clippy, warnings are errors
make arti          # build the transport with the real Tor client
make test-docker   # run the suite inside the pinned container image, as CI does
make help          # list every command
```

The default build needs no network, no Tor, no OpenSSL and no system SQLite, so the tests run in seconds on any machine. The real Tor client sits behind the `arti` feature.

## Progress

| Area | State |
|---|---|
| Cryptographic core | key hierarchy, hybrid KEM, composite signatures, AEAD and Shamir backup done; messaging protocol (X3DH, Double Ratchet) and private contact discovery not started |
| Transport | Tor client with per action isolation and padding done; censorship circumvention (pluggable transports) not started |
| Relay | in memory store, expiry, proof of work and quotas done; persistence, real network listener and relay discovery not started |
| Client | follow list done; encrypted storage, sync and the app itself not started |

The full plan, with every feature and milestone, is in [`docs/scope/scope.md`](docs/scope/scope.md).

## Documentation

- [`docs/scope/scope.md`](docs/scope/scope.md): what Zéro is building, and in which order
- [`docs/specs/0001-cryptographic-foundations-protocols.md`](docs/specs/0001-cryptographic-foundations-protocols.md): every primitive, protocol and key
- [`docs/specs/0002-anonymous-transport-blind-relays.md`](docs/specs/0002-anonymous-transport-blind-relays.md): the transport, the relays and the threat model
- [`zero/README.md`](zero/README.md): the crypto core in detail, including what is not proven yet
- [`zero/relay/README.md`](zero/relay/README.md): what a relay stores, and what it deliberately cannot
- [`AGENTS.md`](AGENTS.md): conventions for anyone, human or AI, working in this code

## Security

This code has not been audited. Do not rely on it to protect anyone yet. Open obligations, such as test vectors against NIST ACVP and formal verification of the protocols, are listed in spec 0001.

## License

Licensed under either of, at your option:

- Apache License, Version 2.0 ([`LICENSE-APACHE`](LICENSE-APACHE))
- MIT license ([`LICENSE-MIT`](LICENSE-MIT))

Unless you explicitly state otherwise, any contribution you intentionally submit for inclusion in this work, as defined in the Apache 2.0 license, shall be dual licensed as above, without any additional terms or conditions.
