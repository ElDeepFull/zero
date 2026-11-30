//! The relay, and the transport boundary that keeps it honest.
//!
//! `Relay` is the server logic: it owns a [`RelayStore`] and a [`PowVerifier`] and answers three
//! requests (challenge, submit, fetch). `Transport` is the boundary a client talks through. In
//! production that boundary is Tor with per class circuit isolation; in tests it is
//! [`InProcessTransport`], which calls the relay directly.
//!
//! Why the trait exists: the relay must be provably incapable of learning an address, and the
//! cleanest way to express that in code is that the server side never receives one. A transport
//! implementation *could* be handed an address by its own network stack, but it could not pass it
//! into these methods, because there is no parameter for it.
//!
//! # The no fallback rule
//!
//! `InProcessTransport` is for tests and local development only. The shipped client must never
//! instantiate it. It is `#[doc(hidden)]` free but its name says what it is, and the transport
//! crate that replaces it will have no equivalent type reachable from the app.

use crate::handle::Handle;
use crate::pow::{PowChallenge, PowSolution, PowVerifier};
use crate::store::{BlobClass, RelayConfig, RelayError, RelayStore, StoredBlob};

/// A client's request to store one blob.
#[derive(Clone, Debug)]
pub struct SubmitRequest {
    /// The capability the blob is filed under.
    pub handle: Handle,
    /// Size class; the blob length must equal its capacity exactly.
    pub class: BlobClass,
    /// The padded payload.
    pub blob: Vec<u8>,
    /// Proof of work over `blob`.
    pub solution: PowSolution,
    /// Requested time to live in seconds.
    pub ttl_secs: u64,
}

/// Why a transport level call failed.
#[derive(Debug)]
pub enum TransportError {
    /// The relay refused the request.
    Relay(RelayError),
    /// Proof of work was missing, stale, replayed, or too cheap.
    Pow(crate::pow::PowError),
    /// The transport is not connected. The client must surface this, never retry directly.
    Offline,
}

impl core::fmt::Display for TransportError {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        match self {
            TransportError::Relay(e) => write!(f, "relay refused: {e}"),
            TransportError::Pow(e) => write!(f, "proof of work refused: {e}"),
            TransportError::Offline => f.write_str("transport offline"),
        }
    }
}

impl std::error::Error for TransportError {}

impl From<RelayError> for TransportError {
    fn from(e: RelayError) -> Self {
        TransportError::Relay(e)
    }
}

/// The boundary a client talks through. One implementation per transport (Tor, in-process tests).
pub trait Transport {
    /// Ask for a fresh proof of work challenge.
    fn request_challenge(&mut self) -> Result<PowChallenge, TransportError>;
    /// Submit a blob.
    fn submit(&mut self, request: SubmitRequest) -> Result<(), TransportError>;
    /// Fetch every live blob under a handle.
    fn fetch(&mut self, handle: &Handle) -> Result<Option<Vec<StoredBlob>>, TransportError>;
}

/// Server side: the relay itself.
#[derive(Debug)]
pub struct Relay {
    store: RelayStore,
    verifier: PowVerifier,
    config: RelayConfig,
}

impl Relay {
    /// Build a relay with the given limits.
    pub fn new(config: RelayConfig) -> Self {
        let verifier = PowVerifier::new(config.pow_ttl_secs, 4096);
        Self {
            store: RelayStore::new(),
            verifier,
            config,
        }
    }

    /// The operator's limits.
    pub fn config(&self) -> &RelayConfig {
        &self.config
    }

    /// Issue a challenge. `entropy` must be unpredictable; it becomes the challenge id.
    ///
    /// The caller supplies it so this crate needs no random number source of its own, and so a
    /// transport implementation can draw it from the same audited place as everything else.
    pub fn challenge(&mut self, now: u64, load: f32, entropy: [u8; 16]) -> PowChallenge {
        self.verifier
            .issue_with_base(now, load, entropy, self.config.pow_base_difficulty)
    }

    /// Accept a blob if its proof of work verifies and the store accepts it.
    pub fn submit(&mut self, request: SubmitRequest, now: u64) -> Result<(), TransportError> {
        self.verifier
            .verify(
                &request.solution.challenge_id,
                &request.blob,
                &request.solution,
                now,
            )
            .map_err(TransportError::Pow)?;

        self.store.insert(
            &self.config,
            request.handle,
            request.class,
            request.blob,
            request.ttl_secs,
            now,
        )?;
        Ok(())
    }

    /// Serve every live blob under a handle.
    pub fn fetch(
        &mut self,
        handle: &Handle,
        now: u64,
    ) -> Result<Option<Vec<StoredBlob>>, TransportError> {
        Ok(self.store.fetch(handle, now))
    }

    /// Drop expired data. Operators call this on a timer.
    pub fn sweep(&mut self, now: u64) -> usize {
        self.verifier.sweep(now);
        self.store.expire(now)
    }

    /// Storage statistics for operator monitoring.
    pub fn stats(&self) -> RelayStats {
        RelayStats {
            blobs: self.store.blob_count(),
            handles: self.store.handle_count(),
            bytes: self.store.total_bytes(),
        }
    }
}

/// Operator facing counters. Deliberately aggregate only: nothing per handle.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RelayStats {
    /// Live blobs.
    pub blobs: usize,
    /// Handles with at least one live blob.
    pub handles: usize,
    /// Bytes held.
    pub bytes: usize,
}

/// A transport that calls the relay in the same process. Tests and local development only.
#[derive(Debug)]
pub struct InProcessTransport {
    relay: Relay,
    now: u64,
    tick: u64,
}

impl InProcessTransport {
    /// Wrap a relay with a controllable clock.
    pub fn new(config: RelayConfig, now: u64) -> Self {
        Self {
            relay: Relay::new(config),
            now,
            tick: 0,
        }
    }

    /// Access the relay directly, for assertions in tests.
    pub fn relay(&self) -> &Relay {
        &self.relay
    }

    /// Advance the simulated clock.
    pub fn set_time(&mut self, now: u64) {
        self.now = now;
    }

    /// Current simulated time.
    pub fn now(&self) -> u64 {
        self.now
    }

    /// Run the relay's expired data sweep.
    pub fn sweep(&mut self, now: u64) -> usize {
        self.relay.sweep(now)
    }

    fn next_entropy(&mut self) -> [u8; 16] {
        self.tick += 1;
        let mut out = [0u8; 16];
        out[..8].copy_from_slice(&self.tick.to_be_bytes());
        out[8..].copy_from_slice(&self.now.to_be_bytes());
        out
    }
}

impl Transport for InProcessTransport {
    fn request_challenge(&mut self) -> Result<PowChallenge, TransportError> {
        let entropy = self.next_entropy();
        Ok(self.relay.challenge(self.now, 0.0, entropy))
    }

    fn submit(&mut self, request: SubmitRequest) -> Result<(), TransportError> {
        let now = self.now;
        self.relay.submit(request, now)
    }

    fn fetch(&mut self, handle: &Handle) -> Result<Option<Vec<StoredBlob>>, TransportError> {
        let now = self.now;
        self.relay.fetch(handle, now)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::pow::solve;

    fn fast_config() -> RelayConfig {
        RelayConfig {
            // 8 bits keeps the suite quick: roughly 256 hashes per submission.
            pow_base_difficulty: 8,
            max_total_bytes: 64 * 1024 * 1024,
            ..RelayConfig::default()
        }
    }

    fn handle(tag: &[u8]) -> Handle {
        Handle::derive(b"ZERO-RELAY-v1-PUBLIC", &[tag])
    }

    fn padded(class: BlobClass, fill: u8) -> Vec<u8> {
        vec![fill; class.capacity()]
    }

    fn submit_blob(
        transport: &mut InProcessTransport,
        handle: Handle,
        class: BlobClass,
        fill: u8,
    ) -> Result<(), TransportError> {
        let blob = padded(class, fill);
        let challenge = transport.request_challenge()?;
        let solution = solve(&blob, &challenge, 10_000_000).expect("solvable");
        transport.submit(SubmitRequest {
            handle,
            class,
            blob,
            solution,
            ttl_secs: 3600,
        })
    }

    #[test]
    fn end_to_end_submit_and_fetch() {
        let mut t = InProcessTransport::new(fast_config(), 1_000);
        let h = handle(b"author");
        submit_blob(&mut t, h, BlobClass::S, 0x11).unwrap();

        let got = t.fetch(&h).unwrap().expect("present");
        assert_eq!(got.len(), 1);
        assert_eq!(got[0].class, BlobClass::S);
        assert_eq!(got[0].bytes, padded(BlobClass::S, 0x11));
    }

    #[test]
    fn submission_without_challenge_is_refused() {
        let mut t = InProcessTransport::new(fast_config(), 1_000);
        let err = t
            .submit(SubmitRequest {
                handle: handle(b"a"),
                class: BlobClass::S,
                blob: padded(BlobClass::S, 0),
                solution: PowSolution {
                    challenge_id: [0u8; 16],
                    nonce: 0,
                },
                ttl_secs: 3600,
            })
            .unwrap_err();
        assert!(matches!(err, TransportError::Pow(_)));
    }

    #[test]
    fn challenge_cannot_be_reused() {
        let mut t = InProcessTransport::new(fast_config(), 1_000);
        let blob = padded(BlobClass::S, 1);
        let challenge = t.request_challenge().unwrap();
        let solution = solve(&blob, &challenge, 10_000_000).unwrap();

        let request = || SubmitRequest {
            handle: handle(b"a"),
            class: BlobClass::S,
            blob: blob.clone(),
            solution: solution.clone(),
            ttl_secs: 3600,
        };
        t.submit(request()).unwrap();
        let err = t.submit(request()).unwrap_err();
        assert!(matches!(err, TransportError::Pow(_)));
    }

    #[test]
    fn work_is_bound_to_the_exact_blob() {
        let mut t = InProcessTransport::new(fast_config(), 1_000);
        let blob = padded(BlobClass::S, 2);
        let challenge = t.request_challenge().unwrap();
        let solution = solve(&blob, &challenge, 10_000_000).unwrap();

        let mut other = padded(BlobClass::S, 3);
        other[0] = 0xFF;
        let err = t
            .submit(SubmitRequest {
                handle: handle(b"a"),
                class: BlobClass::S,
                blob: other,
                solution,
                ttl_secs: 3600,
            })
            .unwrap_err();
        assert!(matches!(err, TransportError::Pow(_)));
    }

    #[test]
    fn wrong_size_blob_is_refused() {
        let mut t = InProcessTransport::new(fast_config(), 1_000);
        let blob = vec![0u8; 12];
        let challenge = t.request_challenge().unwrap();
        let solution = solve(&blob, &challenge, 10_000_000).unwrap();
        let err = t
            .submit(SubmitRequest {
                handle: handle(b"a"),
                class: BlobClass::S,
                blob,
                solution,
                ttl_secs: 3600,
            })
            .unwrap_err();
        assert!(matches!(
            err,
            TransportError::Relay(RelayError::WrongSize { .. })
        ));
    }

    #[test]
    fn fetch_after_expiry_returns_none() {
        let mut t = InProcessTransport::new(fast_config(), 1_000);
        let h = handle(b"author");
        submit_blob(&mut t, h, BlobClass::S, 9).unwrap();
        t.set_time(1_000 + 3601);
        assert!(t.fetch(&h).unwrap().is_none());
    }

    #[test]
    fn stats_are_aggregate_only() {
        let mut t = InProcessTransport::new(fast_config(), 1_000);
        submit_blob(&mut t, handle(b"a"), BlobClass::S, 1).unwrap();
        submit_blob(&mut t, handle(b"b"), BlobClass::S, 2).unwrap();
        let stats = t.relay().stats();
        assert_eq!(stats.blobs, 2);
        assert_eq!(stats.handles, 2);
        assert_eq!(stats.bytes, 2 * BlobClass::S.capacity());
    }

    #[test]
    fn sweep_clears_expired_and_challenges() {
        let mut t = InProcessTransport::new(fast_config(), 1_000);
        submit_blob(&mut t, handle(b"a"), BlobClass::S, 1).unwrap();
        let removed = t.sweep(1_000 + 100_000);
        assert_eq!(removed, 1);
    }

    #[test]
    fn challenge_difficulty_respects_the_configured_base() {
        let mut t = InProcessTransport::new(
            RelayConfig {
                pow_base_difficulty: 20,
                ..RelayConfig::default()
            },
            1_000,
        );
        let challenge = t.request_challenge().unwrap();
        assert!(challenge.difficulty >= 20);
    }
}
