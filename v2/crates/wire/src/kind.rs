//! Frame kind numbers.

/// What a frame is.
///
/// FROZEN: the numbers. New kinds take new numbers; a node that does not know a
/// number skips the frame and keeps the connection (design section 10.2). Records
/// (enrollment, witness, testimony, address, live proof, batch) have kind numbers too: they are
/// what set reconciliation exchanges, and the number is part of a record's item id.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Kind {
    /// First frame on every connection: network, version, capabilities, identity.
    Hello,
    /// A verifier asks a prover for its presence proof of an epoch.
    Ask,
    /// A prover's presence proof of an epoch, asked for or presented.
    Presence,
    /// A newcomer asks a member to enroll it.
    JoinRequest,
    /// A member's answer to a join request: the enrollment, or a refusal.
    JoinAnswer,
    /// Coded symbols of set reconciliation.
    Symbols,
    /// The decoded difference: ids wanted, and the items the other side lacks.
    Difference,
    /// Records sent in answer to a Difference.
    Items,
    /// Polite end of a connection.
    Bye,
    /// Record: an enrollment, signed by the member who brings a newcomer in.
    Enrollment,
    /// Record: one verifier's signed root over every prover it saw in an epoch.
    Witness,
    /// Record: where an identity can be reached, signed by it.
    Address,
    /// Record: a presence proof that keeps an identity on the live roll (unsigned).
    LiveProof,
    /// Record: one prover's place in a witness: its presence proof and the path to
    /// the signed root (unsigned; the witness carries the signature).
    Testimony,
    /// Record: the root of an identity's next presence batch, signed by it.
    Batch,
}

impl Kind {
    /// Every kind, for tests and for building lookup tables.
    pub const ALL: [Self; 15] = [
        Self::Hello,
        Self::Ask,
        Self::Presence,
        Self::JoinRequest,
        Self::JoinAnswer,
        Self::Symbols,
        Self::Difference,
        Self::Items,
        Self::Bye,
        Self::Enrollment,
        Self::Witness,
        Self::Address,
        Self::LiveProof,
        Self::Testimony,
        Self::Batch,
    ];

    /// The number on the wire.
    #[must_use]
    pub const fn number(self) -> u16 {
        match self {
            Self::Hello => 1,
            Self::Ask => 2,
            Self::Presence => 3,
            Self::JoinRequest => 4,
            Self::JoinAnswer => 5,
            Self::Symbols => 6,
            Self::Difference => 7,
            Self::Items => 8,
            Self::Bye => 9,
            Self::Enrollment => 100,
            Self::Witness => 101,
            Self::Address => 102,
            Self::LiveProof => 103,
            Self::Testimony => 104,
            Self::Batch => 105,
        }
    }

    /// The kind a number names, if this build knows it.
    #[must_use]
    pub fn from_number(number: u16) -> Option<Self> {
        Self::ALL.into_iter().find(|k| k.number() == number)
    }

    /// Whether frames of this kind are records (exchanged by set reconciliation).
    #[must_use]
    pub const fn is_record(self) -> bool {
        self.number() >= 100
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn numbers_are_unique_and_round_trip() {
        for k in Kind::ALL {
            assert_eq!(Kind::from_number(k.number()), Some(k));
            assert_eq!(Kind::ALL.iter().filter(|j| j.number() == k.number()).count(), 1);
        }
        assert_eq!(Kind::from_number(0), None);
        assert_eq!(Kind::from_number(9999), None);
    }
}
