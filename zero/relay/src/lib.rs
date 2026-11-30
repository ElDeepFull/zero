//! Zéro blind relay.
//!
//! A relay stores opaque, padded blobs addressed by a 32 byte capability handle and does
//! nothing else. It has **no user table, no address field, and no request log**. Those are not
//! policy promises: the storage schema has nowhere to put an address, the crate has no logging
//! dependency, and `tests/architecture.rs` fails the build if an address-shaped identifier or a
//! logging macro ever appears in the source.
//!
//! ```text
//! client ──transport──▶ Relay::submit(handle, class, padded_blob, pow)
//! client ──transport──▶ Relay::fetch(handle) -> Option<padded_blob>
//! ```
//!
//! The transport (Tor, in production) is a trait here, so the relay logic is testable without a
//! network. `InProcessTransport` is the test double; the real transport lives in `zero/transport`.
//!
//! Two rules the rest of the system relies on:
//!
//! 1. **Exact size.** A blob is accepted only if its length is exactly the capacity of its
//!    declared class. Variable length submissions would leak object size to the wire and to any
//!    operator watching storage growth.
//! 2. **Proof of work.** With addresses deliberately unavailable, the relay cannot rate limit by
//!    address. It charges computation instead: every submission must solve a challenge bound to
//!    the payload, which makes bulk pollution expensive without identifying anyone.

#![deny(unsafe_code)]
#![warn(missing_docs)]
#![forbid(unsafe_op_in_unsafe_fn)]

pub mod handle;
pub mod pow;
pub mod store;
pub mod transport;

pub use handle::Handle;
pub use pow::{
    PowChallenge, PowSolution, PowVerifier, DEFAULT_DIFFICULTY_BITS, MAX_DIFFICULTY_BITS,
};
pub use store::{BlobClass, RelayConfig, RelayError, RelayStore, Result, StoredBlob};
pub use transport::{InProcessTransport, Relay, Transport};
