//! Zéro client state.
//!
//! The pieces of the app that live only on the device and never on the network. This crate
//! deliberately has **no dependency on the transport**: the follow list, the first member, cannot
//! leak the following graph because it has no way to reach the network.
//!
//! That is the whole point of keeping it separate from the transport crate. The transport is the
//! only door out; anything that does not hold the transport cannot leave. `tests/no_egress.rs`
//! proves the follow list never does, both behaviourally and by reading its source.

#![deny(unsafe_code)]
#![warn(missing_docs)]

pub mod account;
pub mod follows;

pub use account::{AccountError, AccountId, AccountRef, MAX_LABEL_LEN, MAX_PUBLIC_KEY_LEN};
pub use follows::{FollowError, FollowList, FollowOutcome, FORMAT_VERSION, MAX_ENTRIES};
