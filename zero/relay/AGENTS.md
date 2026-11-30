# relay

## Overview

The blind blob relay. It stores `(handle, class, ttl, bytes)` and nothing else: no account table, no session, no request log, no field able to hold an address. Rate limiting uses proof of work bound to the payload, since addresses are deliberately unavailable. See `README.md` in this folder for the full model.

## Key files

| File | Owns |
|---|---|
| `src/handle.rs` | 32 byte capability handles, `BLAKE3(purpose \|\| parts)` |
| `src/pow.rs` | single use challenges, payload bound, difficulty 16 to 24 bits |
| `src/store.rs` | blob store, exact class size, TTL sweep, per handle quota, `RelayStats` |
| `src/transport.rs` | the relay side `Transport` trait and `InProcessTransport` test double |
| `tests/architecture.rs` | reads the crate's own source and fails on address or logging code |

## Commands

```bash
cargo test -p zero-relay
```

## Conventions

- Only two dependencies (`blake3`, `zeroize`). An operator must be able to audit the crate in one sitting; adding a dependency needs a strong reason and a comment.
- Forbidden in code (comments are fine): `SocketAddr`, `IpAddr`, `peer_addr` and other address identifiers, `println!`, `dbg!`, `log::`, `tracing::`, `std::fs`, `std::net`.
- Blobs are accepted only at exactly their class capacity (S 4 KiB, M 256 KiB, L 8 MiB).
- Monitoring reads aggregate `RelayStats` only.

## Gotchas

- `tests/architecture.rs` lists source files by hand in `SOURCES` via `include_str!`. **A new file in `src/` must be added there**, or it escapes the address and logging checks.
- No persistence yet (in memory only, deliberately), no real network transport, no relay discovery.

## Related specs

- `docs/specs/0002-anonymous-transport-blind-relays.md` (AC-2)

_Drafted by /audit from the repo, worth a quick human pass. Edit freely: once a line stops matching this draft, later runs treat it as curated and will flag rather than overwrite it._
