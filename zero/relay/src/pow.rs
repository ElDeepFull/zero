//! Proof of work: rate limiting without knowing who is asking.
//!
//! The relay cannot rate limit by address, because it deliberately never learns one. It charges
//! computation instead. The client receives a challenge, finds a nonce such that
//! `BLAKE3(challenge_id || payload_digest || nonce)` has at least `difficulty` leading zero bits,
//! and submits the solution with the blob.
//!
//! Properties that matter:
//!
//! - The challenge is **bound to the payload**: a solution for one blob does not authorize another.
//! - Each challenge is **single use**: replay is rejected, so the cost cannot be amortized.
//! - The challenge **expires**, so a precomputed stock of solutions goes stale.
//! - Difficulty **scales with load**, so an operator can raise the price during an attack without
//!   changing the protocol.

use crate::handle::Handle;
use std::collections::HashMap;

/// Default work factor: 16 leading zero bits, roughly 65k hashes, a fraction of a second.
pub const DEFAULT_DIFFICULTY_BITS: u8 = 16;

/// Ceiling, for the worst case load. 24 bits is roughly 16M hashes, seconds of work.
pub const MAX_DIFFICULTY_BITS: u8 = 24;

/// A challenge issued by the relay.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PowChallenge {
    /// Random identifier, unique per challenge, single use.
    pub id: [u8; 16],
    /// Required leading zero bits.
    pub difficulty: u8,
    /// Unix seconds.
    pub issued_at: u64,
    /// Unix seconds.
    pub expires_at: u64,
}

/// A solved challenge, submitted with the blob.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PowSolution {
    /// The challenge that was solved.
    pub challenge_id: [u8; 16],
    /// The nonce that satisfies the difficulty.
    pub nonce: u64,
}

/// Issues and verifies challenges. Keeps only a bounded set of live challenges.
#[derive(Debug)]
pub struct PowVerifier {
    live: HashMap<[u8; 16], PowChallenge>,
    used: HashMap<[u8; 16], u64>,
    ttl_secs: u64,
    max_live: usize,
}

impl PowVerifier {
    /// A verifier that keeps at most `max_live` challenges alive for `ttl_secs`.
    pub fn new(ttl_secs: u64, max_live: usize) -> Self {
        Self {
            live: HashMap::new(),
            used: HashMap::new(),
            ttl_secs,
            max_live,
        }
    }

    /// Issue a challenge. `load` is the relay's recent utilisation in `0.0..=1.0`.
    pub fn issue(&mut self, now: u64, load: f32, entropy: [u8; 16]) -> PowChallenge {
        self.issue_with_base(now, load, entropy, DEFAULT_DIFFICULTY_BITS)
    }

    /// Issue a challenge with an operator chosen base difficulty.
    pub fn issue_with_base(
        &mut self,
        now: u64,
        load: f32,
        entropy: [u8; 16],
        base: u8,
    ) -> PowChallenge {
        self.sweep(now);
        // Bound memory: a flood of challenge requests must not grow the table without limit.
        while self.live.len() >= self.max_live {
            if let Some(oldest) = self.live.values().min_by_key(|c| c.issued_at).map(|c| c.id) {
                self.live.remove(&oldest);
            } else {
                break;
            }
        }
        let challenge = PowChallenge {
            id: entropy,
            difficulty: difficulty_for_load_with_base(load, base),
            issued_at: now,
            expires_at: now + self.ttl_secs,
        };
        self.live.insert(challenge.id, challenge.clone());
        challenge
    }

    /// Verify a solution against the payload it claims to authorize.
    ///
    /// Order matters: expiry and replay are checked before hashing, so a stale or reused
    /// challenge costs the relay nothing.
    pub fn verify(
        &mut self,
        challenge_id: &[u8; 16],
        payload: &[u8],
        solution: &PowSolution,
        now: u64,
    ) -> Result<(), PowError> {
        if &solution.challenge_id != challenge_id {
            return Err(PowError::WrongChallenge);
        }
        if self.used.contains_key(challenge_id) {
            return Err(PowError::Replayed);
        }
        let challenge = self
            .live
            .get(challenge_id)
            .ok_or(PowError::UnknownChallenge)?
            .clone();
        if now >= challenge.expires_at {
            return Err(PowError::Expired);
        }
        if !satisfies(payload, &challenge.id, solution.nonce, challenge.difficulty) {
            return Err(PowError::InsufficientWork);
        }
        // Consume the challenge and remember its id until its own expiry, then forget it.
        self.live.remove(challenge_id);
        self.used.insert(*challenge_id, challenge.expires_at);
        Ok(())
    }

    /// Number of live challenges, for tests and operator metrics.
    pub fn live_count(&self) -> usize {
        self.live.len()
    }

    /// Drop expired challenges and used ids.
    pub fn sweep(&mut self, now: u64) {
        self.live.retain(|_, c| now < c.expires_at);
        self.used.retain(|_, expires_at| now < *expires_at);
    }
}

/// Difficulty for a given load: linear from the default to the ceiling.
pub fn difficulty_for_load(load: f32) -> u8 {
    difficulty_for_load_with_base(load, DEFAULT_DIFFICULTY_BITS)
}

/// Difficulty for a given load, starting from an operator chosen base instead of the default.
pub fn difficulty_for_load_with_base(load: f32, base: u8) -> u8 {
    let load = load.clamp(0.0, 1.0);
    let base = base.clamp(1, MAX_DIFFICULTY_BITS);
    let span = (MAX_DIFFICULTY_BITS - base) as f32;
    base + (span * load).round() as u8
}

/// True when `BLAKE3(challenge_id || len(payload) || payload || nonce)` has enough leading zeros.
///
/// The payload length is included so two different payloads of different length cannot share a
/// prefix ambiguity; the payload itself is hashed rather than trusted.
pub fn satisfies(payload: &[u8], challenge_id: &[u8; 16], nonce: u64, difficulty: u8) -> bool {
    let mut hasher = blake3::Hasher::new();
    hasher.update(challenge_id);
    hasher.update(&(payload.len() as u64).to_be_bytes());
    hasher.update(payload);
    hasher.update(&nonce.to_be_bytes());
    leading_zero_bits(hasher.finalize().as_bytes()) >= difficulty
}

/// Solve a challenge. Returns `None` if the search budget is exhausted.
pub fn solve(payload: &[u8], challenge: &PowChallenge, max_attempts: u64) -> Option<PowSolution> {
    for nonce in 0..max_attempts {
        if satisfies(payload, &challenge.id, nonce, challenge.difficulty) {
            return Some(PowSolution {
                challenge_id: challenge.id,
                nonce,
            });
        }
    }
    None
}

/// Count leading zero bits in a byte string.
pub fn leading_zero_bits(bytes: &[u8]) -> u8 {
    let mut count = 0u8;
    for byte in bytes {
        if *byte == 0 {
            count = count.saturating_add(8);
        } else {
            return count.saturating_add(byte.leading_zeros() as u8);
        }
    }
    count
}

/// Why a proof of work was rejected.
#[derive(Debug, PartialEq, Eq)]
pub enum PowError {
    /// The solution names a different challenge than the one presented.
    WrongChallenge,
    /// The challenge was never issued, or already swept.
    UnknownChallenge,
    /// The challenge expired.
    Expired,
    /// The challenge was already spent.
    Replayed,
    /// The nonce does not meet the required difficulty.
    InsufficientWork,
}

impl core::fmt::Display for PowError {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        let text = match self {
            PowError::WrongChallenge => "solution does not match the challenge",
            PowError::UnknownChallenge => "unknown challenge",
            PowError::Expired => "challenge expired",
            PowError::Replayed => "challenge already used",
            PowError::InsufficientWork => "insufficient work",
        };
        f.write_str(text)
    }
}

impl std::error::Error for PowError {}

/// Handle a client links a submission to, for the caller's convenience.
pub type ChallengeScope = Handle;

#[cfg(test)]
mod tests {
    use super::*;

    fn verifier() -> PowVerifier {
        PowVerifier::new(300, 1024)
    }

    fn easy_challenge(verifier: &mut PowVerifier) -> PowChallenge {
        let mut c = verifier.issue(1_000, 0.0, [7u8; 16]);
        // Keep the test fast: 8 bits is ~256 attempts.
        c.difficulty = 8;
        verifier.live.insert(c.id, c.clone());
        c
    }

    #[test]
    fn solve_and_verify() {
        let mut v = verifier();
        let challenge = easy_challenge(&mut v);
        let payload = b"padded blob bytes";
        let solution = solve(payload, &challenge, 100_000).expect("solvable");
        v.verify(&challenge.id, payload, &solution, 1_001).unwrap();
    }

    #[test]
    fn replay_is_rejected() {
        let mut v = verifier();
        let challenge = easy_challenge(&mut v);
        let payload = b"blob";
        let solution = solve(payload, &challenge, 100_000).unwrap();
        v.verify(&challenge.id, payload, &solution, 1_001).unwrap();
        assert_eq!(
            v.verify(&challenge.id, payload, &solution, 1_002),
            Err(PowError::Replayed)
        );
    }

    #[test]
    fn solution_is_bound_to_the_payload() {
        let mut v = verifier();
        let challenge = easy_challenge(&mut v);
        let solution = solve(b"payload one", &challenge, 100_000).unwrap();
        assert_eq!(
            v.verify(&challenge.id, b"payload two", &solution, 1_001),
            Err(PowError::InsufficientWork)
        );
    }

    #[test]
    fn expiry_is_enforced() {
        let mut v = verifier();
        let challenge = easy_challenge(&mut v);
        let payload = b"blob";
        let solution = solve(payload, &challenge, 100_000).unwrap();
        assert_eq!(
            v.verify(&challenge.id, payload, &solution, challenge.expires_at),
            Err(PowError::Expired)
        );
    }

    #[test]
    fn unknown_challenge_is_rejected() {
        let mut v = verifier();
        let solution = PowSolution {
            challenge_id: [1u8; 16],
            nonce: 0,
        };
        assert_eq!(
            v.verify(&[1u8; 16], b"blob", &solution, 1_000),
            Err(PowError::UnknownChallenge)
        );
    }

    #[test]
    fn mismatched_challenge_id_is_rejected() {
        let mut v = verifier();
        let challenge = easy_challenge(&mut v);
        let solution = PowSolution {
            challenge_id: [9u8; 16],
            nonce: 0,
        };
        assert_eq!(
            v.verify(&challenge.id, b"blob", &solution, 1_000),
            Err(PowError::WrongChallenge)
        );
    }

    #[test]
    fn difficulty_scales_with_load() {
        assert_eq!(difficulty_for_load(0.0), DEFAULT_DIFFICULTY_BITS);
        assert_eq!(difficulty_for_load(1.0), MAX_DIFFICULTY_BITS);
        assert_eq!(difficulty_for_load(0.5), 20);
        // Clamped at both ends.
        assert_eq!(difficulty_for_load(-1.0), DEFAULT_DIFFICULTY_BITS);
        assert_eq!(difficulty_for_load(9.0), MAX_DIFFICULTY_BITS);
    }

    #[test]
    fn live_challenges_are_bounded() {
        let mut v = PowVerifier::new(300, 4);
        for i in 0..10u8 {
            let mut id = [0u8; 16];
            id[0] = i;
            v.issue(1_000 + i as u64, 0.0, id);
        }
        assert_eq!(v.live_count(), 4);
    }

    #[test]
    fn sweep_drops_expired() {
        let mut v = verifier();
        v.issue(1_000, 0.0, [1u8; 16]);
        assert_eq!(v.live_count(), 1);
        v.sweep(1_000 + 301);
        assert_eq!(v.live_count(), 0);
    }

    #[test]
    fn leading_zero_bits_counts_correctly() {
        assert_eq!(leading_zero_bits(&[0x00, 0x00, 0x80]), 16);
        assert_eq!(leading_zero_bits(&[0x00, 0x01]), 15);
        assert_eq!(leading_zero_bits(&[0x80]), 0);
        assert_eq!(leading_zero_bits(&[0x00, 0x00, 0x00]), 24);
    }

    #[test]
    fn zero_difficulty_needs_no_work() {
        assert!(satisfies(b"x", &[0u8; 16], 0, 0));
    }
}
