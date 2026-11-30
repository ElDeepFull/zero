# zero-relay

Blind blob relay for Zéro. Implements feature 2 of [`docs/specs/0002-anonymous-transport-blind-relays.md`](../../docs/specs/0002-anonymous-transport-blind-relays.md).

## What it stores

`(handle, class, ttl, bytes)` and nothing else.

- **handle**: 32 byte capability, `BLAKE3(purpose || parts)`. Opaque, non invertible, no link between
  two handles.
- **class**: `S` 4 KiB, `M` 256 KiB, `L` 8 MiB. A blob is accepted only at *exactly* its class
  capacity, so storage growth does not describe object size.
- **ttl**: bounded, swept on read and on a timer. Nothing is kept by accident.
- **bytes**: the padded payload. Opaque to the operator.

There is no account table, no session state, no request history, and no field able to hold an
address. `tests/architecture.rs` reads this crate's source at compile time and fails if an address
shaped identifier or a logging macro ever appears in code (comments excluded, so the docs can name
what the code may not use).

## Rate limiting without addresses

The relay cannot limit by address, so it charges computation:

1. client requests a challenge, bound to nothing yet;
2. client solves `BLAKE3(challenge_id || len(payload) || payload || nonce)` until it has 16 leading
   zero bits (more under load, up to 24);
3. relay verifies, consumes the challenge, and stores the blob.

Challenges are single use, expire, and are bound to the exact payload, so work cannot be replayed,
stockpiled, or reused for a different blob. Per handle quota (200 blobs by default) is the author's
daily limit, since one handle is one author for one epoch.

## What is deliberately absent

- No `std::net` and no socket API: the relay receives requests through a `Transport`, and the real
  transport is the client-facing Tor layer in `zero/transport` (not written yet).
- No logging crate. Operator monitoring reads `RelayStats`, which is aggregate only: blob count,
  handle count, bytes.
- No `std::fs`. Persistence is a later, separate concern with its own threat analysis.

## Tests

```bash
export CARGO_HOME=$PWD/../../.cargohome
cargo test -p zero-relay
```

54 tests: 40 unit (handles, proof of work, store invariants, end-to-end submit and fetch) and 4
architecture tests that police the schema, the dependencies, and the absence of address and logging
code.

## Not done yet

- Persistence across restarts (deliberately deferred; an in-memory relay is a valid, if forgetful,
  relay).
- The real transport: Tor with per class circuit isolation, pluggable transports, no fallback.
- Relay discovery (hardcoded seeds plus signed manifests).
- Load dependent difficulty needs a real utilisation signal; the parameter exists, no measurement
  feeds it yet.
