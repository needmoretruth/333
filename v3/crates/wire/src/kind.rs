//! Frame kind numbers.

/// What a frame is.
///
/// FROZEN: the numbers. New kinds take new numbers, and a number is never used
/// again for something else: 4, 5, 100, 101, 103, 104 and 106 belonged to designs
/// withdrawn before release and stay unused. A node that does not know a number
/// skips the frame and keeps the connection (design section 10.2). Records
/// (address, batch, equivocation) have kind numbers too: they are what set
/// reconciliation exchanges, and the number is part of a record's item id.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Kind {
    /// First frame on every connection: network, genesis, version, capabilities,
    /// identity.
    Hello,
    /// A node asks for the leaves of an epoch it lacks.
    Pull,
    /// One identity's leaf of an epoch (its chain value), pushed.
    Leaf,
    /// Coded symbols of set reconciliation.
    Symbols,
    /// The decoded difference: ids wanted, and the items the other side lacks.
    Difference,
    /// Records sent in answer to a Difference.
    Items,
    /// Polite end of a connection.
    Bye,
    /// The leaves answering a Pull, each its place in the Pull and its chain value.
    Leaves,
    /// A node asks a peer for its seen periods or for `333.txt`.
    Ask,
    /// A node's seen periods, answering an Ask.
    Ages,
    /// The bytes of `333.txt`, answering an Ask.
    File,
    /// A DHT lookup step: the nodes nearest a target, and its records.
    Find,
    /// The answer to a Find.
    Found,
    /// A visit to a meeting point (sent without a Hello: a meeting point has no
    /// identity).
    Meet,
    /// A meeting point's answer: signed address records of recent visitors.
    Met,
    /// Before a reconciliation: the part of the key space the sender samples, so
    /// both sides reconcile only the records it would keep.
    Range,
    /// After a dialler's Hello: the identity it expects at the address it dialled.
    Show,
    /// An archive asks a serving node for what it observed of the identities it
    /// watches (spec/archive.md).
    Recent,
    /// The answer to a Recent: one page of observations, or a refusal.
    Observed,
    /// An asker proves the identity its Hello named, to be served as one this
    /// node has long counted present (spec/archive.md).
    Prove,
    /// An archive asks for part of a file of the snapshot a node offers.
    Take,
    /// The answer to a Take: part of the file, or a refusal.
    Part,
    /// A transport handshake message (n333-seal). A dialler that seals sends one
    /// first, before any Hello; everything after the handshake travels sealed.
    Seal,
    /// A resumption message (n333-seal): a dialler that holds a ticket from an
    /// earlier sealed connection with the node sends one first instead of a Seal.
    Resume,
    /// Through a door (spec/entry.md section 11): a node behind a router asks a
    /// node it can dial to hold the connection, a dialler asks that node to
    /// introduce it, and the node tells both where to dial at once. Sent first on
    /// its connection, without a Hello.
    Punch,
    /// One identity's tag of an epoch (spec/stable.md 11), pushed by the identity
    /// with its leaf to peers that list capability 8.
    Tag,
    /// The tags a node holds of the identities a Pull named, sent before the
    /// pull's last Leaves frame to a peer that lists capability 8.
    Tags,
    /// An archive asks a node that keeps its past windows for what it observed in
    /// one of them (spec/archive.md); answered by an Observed.
    History,
    /// Every frame of a connection between two nodes that carry letters
    /// (spec/messages.md): the first one takes the Hello's place.
    Carry,
    /// Record: an identity on this network and where it can be reached, signed by it.
    Address,
    /// Record: the anchor of an identity's next presence chain, signed by it.
    Batch,
    /// Record: two signed records of one identity with one sequence number and
    /// different content (unsigned: the two signatures are the proof).
    Equivocation,
    /// Record: an identity's recovery key moves it to a new key and presence
    /// chain, or retires it for good (signed by the recovery key).
    Rotation,
    /// Record: where an identity can be reached now, when only its address changed
    /// since its address record (signed by it; it keeps the record's sample key).
    Where,
    /// Record: the backup moves an identity of document version 2 to a new key
    /// generation, or retires it, signed by its recovery bridge of every family
    /// that stands (spec/stable.md 12.5).
    Recovery,
    /// Record: an identity's next suite, signed once by its bridge of every
    /// family that stays (spec/stable.md 12.4).
    Crossing,
    /// Record: two inputs one hash family gives the same digest, signed by
    /// nobody; it proves itself (spec/stable.md 12.4).
    Collision,
    /// Record: a signature under a scheme's canary key, a key nobody holds;
    /// it proves itself as a collision does (spec/stable.md 12.4).
    Forgery,
}

impl Kind {
    /// Every kind, for tests and for building lookup tables.
    pub const ALL: [Self; 38] = [
        Self::Hello,
        Self::Pull,
        Self::Leaf,
        Self::Symbols,
        Self::Difference,
        Self::Items,
        Self::Bye,
        Self::Leaves,
        Self::Ask,
        Self::Ages,
        Self::File,
        Self::Find,
        Self::Found,
        Self::Meet,
        Self::Met,
        Self::Range,
        Self::Show,
        Self::Recent,
        Self::Observed,
        Self::Prove,
        Self::Take,
        Self::Part,
        Self::Seal,
        Self::Resume,
        Self::Punch,
        Self::Tag,
        Self::Tags,
        Self::History,
        Self::Carry,
        Self::Address,
        Self::Batch,
        Self::Equivocation,
        Self::Rotation,
        Self::Where,
        Self::Recovery,
        Self::Crossing,
        Self::Collision,
        Self::Forgery,
    ];

    /// The number on the wire.
    #[must_use]
    pub const fn number(self) -> u16 {
        match self {
            Self::Hello => 1,
            Self::Pull => 2,
            Self::Leaf => 3,
            Self::Symbols => 6,
            Self::Difference => 7,
            Self::Items => 8,
            Self::Bye => 9,
            Self::Leaves => 10,
            Self::Ask => 11,
            Self::Ages => 12,
            Self::File => 13,
            Self::Find => 14,
            Self::Found => 15,
            Self::Meet => 16,
            Self::Met => 17,
            Self::Range => 18,
            Self::Show => 19,
            Self::Recent => 20,
            Self::Observed => 21,
            Self::Prove => 22,
            Self::Take => 23,
            Self::Part => 24,
            Self::Seal => 25,
            Self::Resume => 26,
            Self::Punch => 27,
            Self::Tag => 28,
            Self::Tags => 29,
            Self::History => 30,
            Self::Carry => 31,
            Self::Address => 102,
            Self::Batch => 105,
            Self::Equivocation => 107,
            Self::Rotation => 108,
            Self::Where => 109,
            Self::Recovery => 110,
            Self::Crossing => 111,
            Self::Collision => 112,
            Self::Forgery => 113,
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
        for retired in [4, 5, 100, 101, 103, 104, 106] {
            assert_eq!(Kind::from_number(retired), None);
        }
    }
}
