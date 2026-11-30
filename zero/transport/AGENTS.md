# transport

## Overview

The only door out of the device. Every byte the app sends or receives goes through the `AnonymityTransport` trait, held by `Client`, which isolates traffic per operation class and pads payloads to fixed sizes. The real implementation is Tor via Arti, behind the `arti` feature.

## Key files

| File | Owns |
|---|---|
| `src/lib.rs` | `AnonymityTransport` trait, `Client`, `Endpoint`, transport state and errors |
| `src/class.rs` | the five fixed `OperationClass` values (privacy boundaries, one circuit each) |
| `src/padding.rs` | length prefix plus zero fill to the class capacity (AC-5) |
| `src/arti.rs` | `ArtiTransport`, Tor with one isolation token per class (feature `arti`) |
| `tests/tor_bootstrap.rs` | real Tor bootstrap, `#[ignore]` by default |

## Commands

```bash
make arti          # cargo check -p zero-transport --features arti
make arti-docker   # same, no host OpenSSL or SQLite needed
```

## Conventions

- **No fallback, ever.** When the anonymous transport is unavailable the app is offline. Never add a direct route, a retry through another path, or a second egress to `Client`.
- Operation classes are a closed set. Do not add a class without a spec change: a class is a correlation boundary.
- Endpoints are host names, never address literals.
- Padding sits outside the encrypted payload; if plaintext ever goes inside, `padding.rs` must change.

## Gotchas

- Default features pull no Arti, so `cargo test` stays fast and offline. The `arti` feature adds about 250 crates and compiles SQLite from source (`tor-dirmgr` `static`), with `rustls` instead of OpenSSL.
- `arti-client` does not re-export its runtime type, hence the direct `tor-rtcompat` dependency.
- Dev tests use `zero-relay` as a dependency to exercise the end to end path.

## Related specs

- `docs/specs/0002-anonymous-transport-blind-relays.md`

_Drafted by /audit from the repo, worth a quick human pass. Edit freely: once a line stops matching this draft, later runs treat it as curated and will flag rather than overwrite it._
