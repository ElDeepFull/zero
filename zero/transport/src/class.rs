//! Operation classes, and the isolation each one demands.
//!
//! Spec 0002, AC-6: distinct operation classes use distinct circuits, so a single relay observes
//! at most one class of traffic for a client session. The class is not selected by the caller at
//! the call site: it is a property of the operation, and the transport maps it to an isolation
//! token that lives for the process lifetime.
//!
//! Arti's `IsolationToken` has a single constructor that draws fresh randomness; it cannot be
//! built from a caller supplied value. That is the right design here, and simpler than the seeded
//! scheme an earlier draft carried: the transport creates one token per class at startup, so the
//! classes are isolated from each other and the tokens are unguessable. Nothing to derive, nothing
//! for a caller to get wrong.

/// What the client is doing on the network.
///
/// The five classes are deliberately fixed. A caller cannot invent a sixth, because a class is
/// also a privacy boundary: two operations that share a class can share a circuit, and everything
/// that shares a circuit can be correlated by whoever sees it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum OperationClass {
    /// Publishing a post, a media blob, or a profile update.
    Publish,
    /// Fetching public bundles: feed, profile, thread.
    Read,
    /// Direct messages and their delivery.
    DirectMessage,
    /// Name resolution and relay manifest fetches.
    Discovery,
    /// Circuit bootstrap and directory consensus.
    Bootstrap,
}

impl OperationClass {
    /// All classes, in stable order.
    pub const ALL: [OperationClass; 5] = [
        OperationClass::Publish,
        OperationClass::Read,
        OperationClass::DirectMessage,
        OperationClass::Discovery,
        OperationClass::Bootstrap,
    ];

    /// Stable label, used in operator metrics and in the isolation token derivation.
    pub const fn label(self) -> &'static str {
        match self {
            OperationClass::Publish => "publish",
            OperationClass::Read => "read",
            OperationClass::DirectMessage => "dm",
            OperationClass::Discovery => "discovery",
            OperationClass::Bootstrap => "bootstrap",
        }
    }

    /// Index in `ALL`, used as the isolation slot.
    pub const fn index(self) -> usize {
        match self {
            OperationClass::Publish => 0,
            OperationClass::Read => 1,
            OperationClass::DirectMessage => 2,
            OperationClass::Discovery => 3,
            OperationClass::Bootstrap => 4,
        }
    }

    /// Parse a label.
    pub fn from_label(label: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|c| c.label() == label)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn all_classes_have_distinct_labels_and_indexes() {
        let mut labels: Vec<&str> = OperationClass::ALL.iter().map(|c| c.label()).collect();
        labels.sort_unstable();
        labels.dedup();
        assert_eq!(labels.len(), 5);

        let mut indexes: Vec<usize> = OperationClass::ALL.iter().map(|c| c.index()).collect();
        indexes.sort_unstable();
        assert_eq!(indexes, vec![0, 1, 2, 3, 4]);
    }

    #[test]
    fn labels_round_trip() {
        for class in OperationClass::ALL {
            assert_eq!(OperationClass::from_label(class.label()), Some(class));
        }
        assert_eq!(OperationClass::from_label("unknown"), None);
    }
}
