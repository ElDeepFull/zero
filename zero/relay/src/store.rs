//! The blob store: `(handle, class, ttl, bytes)` and nothing else.
//!
//! This module is deliberately dull. Every field it holds is in that tuple. There is no table of
//! accounts, no session state, no upload history, no counter per origin. That is the point: an
//! operator handed a court order has a map of opaque hashes to padded bytes, and cannot produce a
//! person from it.
//!
//! Invariants enforced here:
//! - a blob's length is exactly the capacity of its class, so storage growth does not describe
//!   object size;
//! - a blob's time to live is bounded, so nothing is kept indefinitely by accident;
//! - a handle holds at most `max_blobs_per_handle` blobs, which is the author's daily quota;
//! - the store's total size is bounded, so a flood cannot exhaust the disk.

use crate::handle::Handle;
use std::collections::HashMap;

/// Size class of a blob. Padding happens on the client; the relay only checks the exact size.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum BlobClass {
    /// 4 KiB: text post, direct message, control record.
    S,
    /// 256 KiB: image post, direct message with an attachment.
    M,
    /// 8 MiB: short video, 480p and at most 15 seconds.
    L,
}

impl BlobClass {
    /// Exact byte length a blob of this class must have.
    pub const fn capacity(self) -> usize {
        match self {
            BlobClass::S => 4 * 1024,
            BlobClass::M => 256 * 1024,
            BlobClass::L => 8 * 1024 * 1024,
        }
    }

    /// Default time to live in seconds.
    pub const fn default_ttl(self) -> u64 {
        match self {
            BlobClass::S => 7 * 24 * 60 * 60,
            BlobClass::M => 7 * 24 * 60 * 60,
            BlobClass::L => 2 * 24 * 60 * 60,
        }
    }

    /// Wire encoding: one byte.
    pub const fn to_byte(self) -> u8 {
        match self {
            BlobClass::S => 0,
            BlobClass::M => 1,
            BlobClass::L => 2,
        }
    }

    /// Parse the wire encoding.
    pub const fn from_byte(b: u8) -> Option<Self> {
        match b {
            0 => Some(BlobClass::S),
            1 => Some(BlobClass::M),
            2 => Some(BlobClass::L),
            _ => None,
        }
    }
}

/// Operator limits. Defaults are deliberately conservative; an operator may raise them, and a
/// client must not assume any particular value beyond the class capacities.
#[derive(Clone, Debug)]
pub struct RelayConfig {
    /// Blobs a single handle may hold. One handle is one author for one epoch, so this is the
    /// author's quota for that window.
    pub max_blobs_per_handle: u32,
    /// Longest accepted time to live, in seconds.
    pub max_ttl_secs: u64,
    /// Total bytes this relay will store.
    pub max_total_bytes: usize,
    /// Base proof of work difficulty, raised under load.
    pub pow_base_difficulty: u8,
    /// How long an issued challenge stays valid, in seconds.
    pub pow_ttl_secs: u64,
}

impl Default for RelayConfig {
    fn default() -> Self {
        Self {
            max_blobs_per_handle: 200,
            max_ttl_secs: 30 * 24 * 60 * 60,
            max_total_bytes: 64 * 1024 * 1024 * 1024,
            pow_base_difficulty: crate::pow::DEFAULT_DIFFICULTY_BITS,
            pow_ttl_secs: 300,
        }
    }
}

/// A stored blob. The only record the relay keeps.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct StoredBlob {
    /// Size class, which determines the exact length of `bytes`.
    pub class: BlobClass,
    /// The padded payload, opaque to the relay.
    pub bytes: Vec<u8>,
    /// Unix seconds after which the blob is dropped.
    pub expires_at: u64,
}

/// Why a submission or a fetch was refused.
#[derive(Debug, PartialEq, Eq)]
pub enum RelayError {
    /// The blob length did not equal the class capacity.
    WrongSize {
        /// Capacity of the declared class.
        expected: usize,
        /// Length actually submitted.
        actual: usize,
    },
    /// The requested time to live exceeds the operator limit.
    TtlTooLong {
        /// Requested value.
        requested: u64,
        /// Largest accepted value.
        max: u64,
    },
    /// This handle already holds its maximum number of blobs.
    QuotaExceeded {
        /// The handle whose quota is exhausted.
        handle: Handle,
    },
    /// The relay would exceed its total storage budget.
    StorageFull,
    /// The class byte on the wire was not one of the three known classes.
    UnknownClass(u8),
    /// A fetched record was corrupted in storage (length no longer matches its class).
    CorruptRecord,
}

impl core::fmt::Display for RelayError {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        match self {
            RelayError::WrongSize { expected, actual } => {
                write!(
                    f,
                    "blob size must be exactly {expected} bytes, got {actual}"
                )
            }
            RelayError::TtlTooLong { requested, max } => {
                write!(f, "ttl {requested}s exceeds the maximum of {max}s")
            }
            RelayError::QuotaExceeded { handle } => {
                write!(f, "handle {handle:?} has reached its blob quota")
            }
            RelayError::StorageFull => f.write_str("relay storage budget exhausted"),
            RelayError::UnknownClass(b) => write!(f, "unknown blob class {b}"),
            RelayError::CorruptRecord => f.write_str("stored record failed its size invariant"),
        }
    }
}

impl std::error::Error for RelayError {}

/// Convenience alias.
pub type Result<T> = std::result::Result<T, RelayError>;

/// The storage itself.
#[derive(Debug, Default)]
pub struct RelayStore {
    /// handle -> blobs stored under it
    blobs: HashMap<Handle, Vec<StoredBlob>>,
    total_bytes: usize,
}

impl RelayStore {
    /// An empty store.
    pub fn new() -> Self {
        Self::default()
    }

    /// Store a blob after checking size, time to live, quota and budget.
    pub fn insert(
        &mut self,
        config: &RelayConfig,
        handle: Handle,
        class: BlobClass,
        bytes: Vec<u8>,
        ttl_secs: u64,
        now: u64,
    ) -> Result<()> {
        if bytes.len() != class.capacity() {
            return Err(RelayError::WrongSize {
                expected: class.capacity(),
                actual: bytes.len(),
            });
        }
        if ttl_secs == 0 || ttl_secs > config.max_ttl_secs {
            return Err(RelayError::TtlTooLong {
                requested: ttl_secs,
                max: config.max_ttl_secs,
            });
        }
        // Sweep this handle's expired blobs first, so neither the quota nor the budget is held
        // by dead data.
        self.expire_handle(&handle, now);

        if self.would_exceed_budget(config, bytes.len()) {
            return Err(RelayError::StorageFull);
        }

        let entry = self.blobs.entry(handle).or_default();
        if entry.len() >= config.max_blobs_per_handle as usize {
            return Err(RelayError::QuotaExceeded { handle });
        }

        self.total_bytes += bytes.len();
        entry.push(StoredBlob {
            class,
            bytes,
            expires_at: now.saturating_add(ttl_secs),
        });
        Ok(())
    }

    /// Fetch every live blob under a handle.
    ///
    /// Returns `None` when the handle is unknown or everything under it has expired. The caller
    /// cannot distinguish "never existed" from "expired", which is intended: both mean the relay
    /// has nothing to give.
    pub fn fetch(&mut self, handle: &Handle, now: u64) -> Option<Vec<StoredBlob>> {
        self.expire_handle(handle, now);
        let blobs = self.blobs.get(handle)?;
        if blobs.is_empty() {
            return None;
        }
        Some(blobs.clone())
    }

    /// Drop every expired blob. Returns how many were removed.
    pub fn expire(&mut self, now: u64) -> usize {
        let mut removed = 0;
        self.blobs.retain(|_, blobs| {
            let before = blobs.len();
            blobs.retain(|b| now < b.expires_at);
            removed += before - blobs.len();
            !blobs.is_empty()
        });
        self.recompute_size();
        removed
    }

    /// Number of live blobs.
    pub fn blob_count(&self) -> usize {
        self.blobs.values().map(|v| v.len()).sum()
    }

    /// Number of handles with at least one blob.
    pub fn handle_count(&self) -> usize {
        self.blobs.len()
    }

    /// Bytes currently held.
    pub fn total_bytes(&self) -> usize {
        self.total_bytes
    }

    fn expire_handle(&mut self, handle: &Handle, now: u64) {
        let mut freed = 0;
        let mut empty = false;
        if let Some(blobs) = self.blobs.get_mut(handle) {
            let before: usize = blobs.iter().map(|b| b.bytes.len()).sum();
            blobs.retain(|b| now < b.expires_at);
            let after: usize = blobs.iter().map(|b| b.bytes.len()).sum();
            freed = before - after;
            empty = blobs.is_empty();
        }
        if empty {
            self.blobs.remove(handle);
        }
        self.total_bytes = self.total_bytes.saturating_sub(freed);
    }

    fn would_exceed_budget(&self, config: &RelayConfig, incoming: usize) -> bool {
        self.total_bytes.saturating_add(incoming) > config.max_total_bytes
    }

    fn recompute_size(&mut self) {
        self.total_bytes = self
            .blobs
            .values()
            .flat_map(|v| v.iter())
            .map(|b| b.bytes.len())
            .sum();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const NOW: u64 = 1_700_000_000;

    fn handle(tag: &[u8]) -> Handle {
        Handle::derive(b"ZERO-RELAY-v1-PUBLIC", &[tag])
    }

    fn blob(class: BlobClass) -> Vec<u8> {
        vec![0xA5u8; class.capacity()]
    }

    fn config() -> RelayConfig {
        RelayConfig {
            max_total_bytes: 32 * 1024 * 1024,
            pow_base_difficulty: 8,
            ..RelayConfig::default()
        }
    }

    #[test]
    fn insert_then_fetch() {
        let cfg = config();
        let mut store = RelayStore::new();
        let h = handle(b"author-1");
        store
            .insert(&cfg, h, BlobClass::S, blob(BlobClass::S), 3600, NOW)
            .unwrap();

        let got = store.fetch(&h, NOW + 10).unwrap();
        assert_eq!(got.len(), 1);
        assert_eq!(got[0].class, BlobClass::S);
        assert_eq!(got[0].bytes, blob(BlobClass::S));
    }

    #[test]
    fn unknown_handle_returns_none() {
        let mut store = RelayStore::new();
        assert!(store.fetch(&handle(b"nobody"), NOW).is_none());
    }

    #[test]
    fn wrong_size_is_rejected() {
        let cfg = config();
        let mut store = RelayStore::new();
        let err = store
            .insert(&cfg, handle(b"a"), BlobClass::S, vec![0u8; 10], 3600, NOW)
            .unwrap_err();
        assert_eq!(
            err,
            RelayError::WrongSize {
                expected: BlobClass::S.capacity(),
                actual: 10
            }
        );
    }

    #[test]
    fn oversize_for_class_is_rejected() {
        let cfg = config();
        let mut store = RelayStore::new();
        let mut too_big = blob(BlobClass::M);
        too_big.push(0);
        assert!(matches!(
            store.insert(&cfg, handle(b"a"), BlobClass::M, too_big, 3600, NOW),
            Err(RelayError::WrongSize { .. })
        ));
    }

    #[test]
    fn ttl_bounds_are_enforced() {
        let cfg = config();
        let mut store = RelayStore::new();
        assert!(matches!(
            store.insert(&cfg, handle(b"a"), BlobClass::S, blob(BlobClass::S), 0, NOW),
            Err(RelayError::TtlTooLong { .. })
        ));
        assert!(matches!(
            store.insert(
                &cfg,
                handle(b"a"),
                BlobClass::S,
                blob(BlobClass::S),
                cfg.max_ttl_secs + 1,
                NOW
            ),
            Err(RelayError::TtlTooLong { .. })
        ));
    }

    #[test]
    fn blobs_expire() {
        let cfg = config();
        let mut store = RelayStore::new();
        let h = handle(b"a");
        store
            .insert(&cfg, h, BlobClass::S, blob(BlobClass::S), 60, NOW)
            .unwrap();
        assert!(store.fetch(&h, NOW + 59).is_some());
        assert!(store.fetch(&h, NOW + 60).is_none());
        assert_eq!(store.total_bytes(), 0);
    }

    #[test]
    fn quota_is_per_handle() {
        let cfg = RelayConfig {
            max_blobs_per_handle: 2,
            max_total_bytes: 32 * 1024 * 1024,
            ..config()
        };
        let mut store = RelayStore::new();
        let h = handle(b"a");
        store
            .insert(&cfg, h, BlobClass::S, blob(BlobClass::S), 3600, NOW)
            .unwrap();
        store
            .insert(&cfg, h, BlobClass::S, blob(BlobClass::S), 3600, NOW)
            .unwrap();
        assert!(matches!(
            store.insert(&cfg, h, BlobClass::S, blob(BlobClass::S), 3600, NOW),
            Err(RelayError::QuotaExceeded { .. })
        ));
    }

    #[test]
    fn quota_frees_up_after_expiry() {
        let cfg = RelayConfig {
            max_blobs_per_handle: 1,
            max_total_bytes: 32 * 1024 * 1024,
            ..config()
        };
        let mut store = RelayStore::new();
        let h = handle(b"a");
        store
            .insert(&cfg, h, BlobClass::S, blob(BlobClass::S), 60, NOW)
            .unwrap();
        // Still full before expiry.
        assert!(store
            .insert(&cfg, h, BlobClass::S, blob(BlobClass::S), 60, NOW + 10)
            .is_err());
        // Free after expiry, without anyone calling expire() first.
        store
            .insert(&cfg, h, BlobClass::S, blob(BlobClass::S), 60, NOW + 61)
            .unwrap();
    }

    #[test]
    fn storage_budget_is_enforced() {
        let cfg = RelayConfig {
            max_total_bytes: BlobClass::S.capacity() + 10,
            max_blobs_per_handle: 100,
            ..config()
        };
        let mut store = RelayStore::new();
        store
            .insert(
                &cfg,
                handle(b"a"),
                BlobClass::S,
                blob(BlobClass::S),
                3600,
                NOW,
            )
            .unwrap();
        assert_eq!(
            store
                .insert(
                    &cfg,
                    handle(b"b"),
                    BlobClass::S,
                    blob(BlobClass::S),
                    3600,
                    NOW
                )
                .unwrap_err(),
            RelayError::StorageFull
        );
    }

    #[test]
    fn expire_sweeps_everything_expired() {
        let cfg = config();
        let mut store = RelayStore::new();
        store
            .insert(
                &cfg,
                handle(b"a"),
                BlobClass::S,
                blob(BlobClass::S),
                60,
                NOW,
            )
            .unwrap();
        store
            .insert(
                &cfg,
                handle(b"b"),
                BlobClass::S,
                blob(BlobClass::S),
                600,
                NOW,
            )
            .unwrap();
        assert_eq!(store.expire(NOW + 100), 1);
        assert_eq!(store.blob_count(), 1);
        assert_eq!(store.total_bytes(), BlobClass::S.capacity());
    }

    #[test]
    fn accounting_stays_consistent() {
        let cfg = config();
        let mut store = RelayStore::new();
        for i in 0..5u8 {
            store
                .insert(
                    &cfg,
                    handle(&[i]),
                    BlobClass::S,
                    blob(BlobClass::S),
                    3600,
                    NOW,
                )
                .unwrap();
        }
        assert_eq!(store.blob_count(), 5);
        assert_eq!(store.handle_count(), 5);
        assert_eq!(store.total_bytes(), 5 * BlobClass::S.capacity());

        store.expire(NOW + 3601);
        assert_eq!(store.blob_count(), 0);
        assert_eq!(store.handle_count(), 0);
        assert_eq!(store.total_bytes(), 0);
    }

    #[test]
    fn class_sizes_match_the_spec() {
        assert_eq!(BlobClass::S.capacity(), 4096);
        assert_eq!(BlobClass::M.capacity(), 256 * 1024);
        assert_eq!(BlobClass::L.capacity(), 8 * 1024 * 1024);
        for class in [BlobClass::S, BlobClass::M, BlobClass::L] {
            assert_eq!(BlobClass::from_byte(class.to_byte()), Some(class));
        }
        assert_eq!(BlobClass::from_byte(3), None);
    }
}
