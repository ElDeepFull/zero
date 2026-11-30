//! Padding: make every payload look the same size on the wire.
//!
//! Spec 0002, AC-5: wire size must not reveal object size. The relay only accepts blobs of
//! exactly a class capacity, so the client pads before sending. The padding is a 4 byte big endian
//! length prefix followed by the payload, then zero fill to the capacity.
//!
//! Zero fill is fine: the padding sits *outside* the encrypted payload (the relay receives an
//! opaque padded blob; whatever is inside is already ciphertext or a signature envelope). If a
//! future instantiation ever puts plaintext inside, this module is the place that must change.
//!
//! The length prefix is not a side channel either: it is inside the blob, after the layer the
//! relay can read. What the relay sees is always exactly `capacity` bytes.

/// Format overhead: the length prefix.
pub const PREFIX_LEN: usize = 4;

/// Why a payload could not be padded or unpadded.
#[derive(Debug, PartialEq, Eq)]
pub enum PaddingError {
    /// The payload does not fit in the class.
    TooLarge {
        /// Size of the payload.
        len: usize,
        /// Largest payload this class can carry.
        max: usize,
    },
    /// The blob is shorter than the class capacity.
    WrongLength {
        /// Length received.
        actual: usize,
        /// Class capacity.
        expected: usize,
    },
    /// The length prefix claims more bytes than the blob contains.
    BadLengthPrefix {
        /// Claimed length.
        claimed: usize,
        /// Space actually available.
        available: usize,
    },
}

impl core::fmt::Display for PaddingError {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        match self {
            PaddingError::TooLarge { len, max } => {
                write!(
                    f,
                    "payload of {len} bytes exceeds the {max} byte class limit"
                )
            }
            PaddingError::WrongLength { actual, expected } => {
                write!(
                    f,
                    "blob is {actual} bytes, class requires exactly {expected}"
                )
            }
            PaddingError::BadLengthPrefix { claimed, available } => write!(
                f,
                "length prefix claims {claimed} bytes but only {available} are available"
            ),
        }
    }
}

impl std::error::Error for PaddingError {}

/// Largest payload a class of `capacity` bytes can carry.
pub const fn max_payload_for(capacity: usize) -> usize {
    capacity - PREFIX_LEN
}

/// Pad `payload` into a blob of exactly `capacity` bytes.
pub fn pad(payload: &[u8], capacity: usize) -> Result<Vec<u8>, PaddingError> {
    let max = max_payload_for(capacity);
    if payload.len() > max {
        return Err(PaddingError::TooLarge {
            len: payload.len(),
            max,
        });
    }
    let mut out = Vec::with_capacity(capacity);
    out.extend_from_slice(&(payload.len() as u32).to_be_bytes());
    out.extend_from_slice(payload);
    out.resize(capacity, 0);
    Ok(out)
}

/// Recover the payload from a padded blob.
///
/// Rejects blobs whose length is not exactly the capacity, so a peer cannot send a "short" blob
/// and smuggle information in its size.
pub fn unpad(blob: &[u8], capacity: usize) -> Result<&[u8], PaddingError> {
    if blob.len() != capacity {
        return Err(PaddingError::WrongLength {
            actual: blob.len(),
            expected: capacity,
        });
    }
    let mut len_bytes = [0u8; PREFIX_LEN];
    len_bytes.copy_from_slice(&blob[..PREFIX_LEN]);
    let claimed = u32::from_be_bytes(len_bytes) as usize;
    let available = capacity - PREFIX_LEN;
    if claimed > available {
        return Err(PaddingError::BadLengthPrefix { claimed, available });
    }
    Ok(&blob[PREFIX_LEN..PREFIX_LEN + claimed])
}

/// `true` when `blob` is a well formed padded blob of the given capacity.
pub fn is_well_formed(blob: &[u8], capacity: usize) -> bool {
    unpad(blob, capacity).is_ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    const CAP: usize = 4096;

    #[test]
    fn roundtrip() {
        let payload = b"hello zero";
        let blob = pad(payload, CAP).unwrap();
        assert_eq!(blob.len(), CAP);
        assert_eq!(unpad(&blob, CAP).unwrap(), payload);
    }

    #[test]
    fn empty_payload_roundtrips() {
        let blob = pad(b"", CAP).unwrap();
        assert_eq!(blob.len(), CAP);
        assert!(unpad(&blob, CAP).unwrap().is_empty());
    }

    #[test]
    fn maximum_payload_roundtrips() {
        let payload = vec![0x5Au8; max_payload_for(CAP)];
        let blob = pad(&payload, CAP).unwrap();
        assert_eq!(blob.len(), CAP);
        assert_eq!(unpad(&blob, CAP).unwrap(), payload.as_slice());
    }

    #[test]
    fn oversized_payload_is_rejected() {
        let payload = vec![0u8; max_payload_for(CAP) + 1];
        assert_eq!(
            pad(&payload, CAP).unwrap_err(),
            PaddingError::TooLarge {
                len: max_payload_for(CAP) + 1,
                max: max_payload_for(CAP)
            }
        );
    }

    #[test]
    fn short_blob_is_rejected() {
        assert_eq!(
            unpad(&[0u8; 100], CAP).unwrap_err(),
            PaddingError::WrongLength {
                actual: 100,
                expected: CAP
            }
        );
    }

    #[test]
    fn long_blob_is_rejected() {
        let blob = vec![0u8; CAP + 1];
        assert!(matches!(
            unpad(&blob, CAP),
            Err(PaddingError::WrongLength { .. })
        ));
    }

    #[test]
    fn absurd_length_prefix_is_rejected() {
        let mut blob = vec![0u8; CAP];
        blob[..4].copy_from_slice(&(u32::MAX).to_be_bytes());
        assert!(matches!(
            unpad(&blob, CAP),
            Err(PaddingError::BadLengthPrefix { .. })
        ));
    }

    #[test]
    fn different_payload_lengths_produce_same_size_blobs() {
        // The whole point of AC-5.
        let short = pad(b"a", CAP).unwrap();
        let long = pad(&vec![7u8; 2000], CAP).unwrap();
        assert_eq!(short.len(), long.len());
    }

    #[test]
    fn padding_bytes_are_zero() {
        let blob = pad(b"hi", CAP).unwrap();
        assert!(blob[PREFIX_LEN + 2..].iter().all(|b| *b == 0));
    }

    #[test]
    fn well_formed_helper_agrees_with_unpad() {
        let good = pad(b"x", CAP).unwrap();
        assert!(is_well_formed(&good, CAP));
        assert!(!is_well_formed(&good, CAP * 2));
    }
}
