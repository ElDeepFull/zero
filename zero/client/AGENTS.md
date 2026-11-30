# client

## Overview

State that lives only on the device and never on the network, starting with the follow list and account references. The crate has no dependency on the transport, so it structurally cannot leak the social graph.

## Key files

| File | Owns |
|---|---|
| `src/account.rs` | `AccountId` (a hash of a public key), `AccountRef`, label and key limits |
| `src/follows.rs` | `FollowList`, synchronous, versioned serialization |
| `tests/no_egress.rs` | proves following emits zero network traffic (AC-3, AC-4) |

## Conventions

- Never add `zero-transport` (or any network crate) to `[dependencies]`; it is a dev dependency only, for the no egress test.
- Follow list methods stay synchronous and take no network handle.
- The only runtime dependency is `blake3`. Keep the crate free of the crypto stack it does not need.
- Methods that return plaintext say `plaintext` in their name, so the call site visibly needs a justification; the caller must store the bytes in encrypted local storage.

## Gotchas

- There is no follower count by design: the author never learns who follows them. Do not add one.
- `tests/no_egress.rs` first proves its request counter works, then asserts it stays at zero. Keep that control step if you edit it.

## Related specs

- `docs/specs/0002-anonymous-transport-blind-relays.md` (AC-3, AC-4)

_Drafted by /audit from the repo, worth a quick human pass. Edit freely: once a line stops matching this draft, later runs treat it as curated and will flag rather than overwrite it._
