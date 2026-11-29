//! Bodies of the frames that make up a conversation.

use crate::item::Item;
use alloc::vec::Vec;
use n333_crypto::Digest;
use n333_wire::{Caps, Identity};
use serde::{Deserialize, Serialize};

/// The protocol version this build speaks.
pub const VERSION: u16 = 1;

/// First frame each way on every connection.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Hello {
    /// The network: its epoch length in seconds (19,980 for the main network, a few
    /// seconds for a test network). Nodes of different networks part at once.
    pub net: u32,
    /// The genesis identity of the network, if this node belongs to one yet.
    pub genesis: Option<Identity>,
    /// The protocol version.
    pub version: u16,
    /// Capability numbers, with one GREASE value.
    pub caps: Caps,
    /// The identity speaking on this connection, if it has one yet.
    pub identity: Option<Identity>,
    /// The sender's current epoch, so a clock far off is noticed.
    pub epoch: u64,
}

/// One identity's leaf of one epoch with its whole path: 712 bytes at height 20.
///
/// Pushed by the identity to its contacts and to the identities nearest it, and kept
/// by whoever receives it, so anybody can pull it from them. Unsigned: only the seed
/// holder can make the leaf, and the path checks it against the identity's root.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Leaf {
    /// The identity.
    pub identity: Identity,
    /// The epoch.
    pub epoch: u64,
    /// The leaf of that epoch.
    pub leaf: Digest,
    /// Its siblings bottom-up (the tree height of them).
    pub path: Vec<Digest>,
}

/// One identity a node asks for, and how much of the path it needs.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Want {
    /// The identity.
    pub identity: Identity,
    /// How many of the lowest siblings to send: the tree height for the whole path,
    /// fewer when the asker holds an earlier path of the same tree
    /// (`n333_presence::lower_needed`).
    pub lower: u8,
}

/// A node asks for the leaves of `epoch` it lacks.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Pull {
    /// The epoch.
    pub epoch: u64,
    /// The identities, in the order the answer refers to.
    pub want: Vec<Want>,
}

/// One leaf in answer to a [`Pull`].
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Answer {
    /// Its position in the pull's list (4 bytes instead of a 32-byte identity).
    pub at: u32,
    /// The leaf.
    pub leaf: Digest,
    /// The lowest siblings asked for.
    pub lower: Vec<Digest>,
}

/// The leaves a node holds of what was pulled; what it lacks is left out.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Leaves {
    /// The epoch pulled.
    pub epoch: u64,
    /// The answers.
    pub answers: Vec<Answer>,
}

/// What a node asks a peer of its network for, besides leaves and records.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Ask {
    /// The peer's seen periods (asked of the contact an invitation named).
    pub ages: bool,
    /// The bytes of `333.txt` (asked by a node that does not hold them yet).
    pub file: bool,
}

/// How long the answering node has seen one identity.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Age {
    /// The identity.
    pub identity: Identity,
    /// The epoch the node first saw it.
    pub first_seen: u64,
}

/// The answering node's seen periods, which the asker may take as the start of its
/// own (design 2.5, layer 2; program default: only from an invitation's contact).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Ages {
    /// One per watched identity.
    pub ages: Vec<Age>,
}

/// The bytes of `333.txt`. The program holds only their hash (SPEC 2.1), so a node
/// gets them from a peer and checks them.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct File {
    /// The bytes.
    pub bytes: Vec<u8>,
}

/// One coded symbol of a rateless invertible Bloom lookup table.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Symbol {
    /// XOR of the ids mapped to this symbol.
    pub sum: u64,
    /// XOR of their checksums.
    pub check: u64,
    /// How many ids are mapped here (negative after subtracting a larger set).
    pub count: i64,
}

/// Coded symbols `start .. start + symbols.len()` of the sender's set.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Symbols {
    /// Index of the first symbol.
    pub start: u32,
    /// The symbols.
    pub symbols: Vec<Symbol>,
}

/// The receiver of Symbols answers: more symbols, or the decoded difference.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Difference {
    /// Not decoded yet: send more symbols.
    pub more: bool,
    /// Ids the answering side lacks; the other side sends those items.
    pub want: Vec<u64>,
    /// How many Items frames follow with what the other side lacks.
    pub frames: u32,
}

/// Sent before the first Symbols by a node that samples (spec/sample.md): both
/// sides then reconcile only the address records whose sample keys lie nearer
/// `centre` than `reach`, with the batch records and proofs of those identities.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Range {
    /// The centre of the part of the key space.
    pub centre: u64,
    /// Keys at this distance from the centre and farther are left out.
    pub reach: u64,
}

/// Sent right after its Hello by a node that dialled an identity it found at an
/// address (its Hello then lists capability 4): one node can run several
/// identities at one address, and it answers as the one named here if it runs it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Show {
    /// The identity the dialler expects.
    pub identity: Identity,
}

/// Records, sent after a Difference.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Items {
    /// The records.
    pub items: Vec<Item>,
}

/// Polite end of a connection.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Bye;

#[cfg(test)]
mod tests {
    use super::*;
    use n333_wire::{decode, encode};

    #[test]
    fn bodies_round_trip() {
        let h = Hello { net: 19_980, genesis: None, version: VERSION, caps: Caps::ours(3), identity: Some(Identity([1; 32])), epoch: 9 };
        assert_eq!(decode::<Hello>(&encode(&h)), Ok(h));
        let a = Ages { ages: alloc::vec![Age { identity: Identity([3; 32]), first_seen: 7 }] };
        assert_eq!(decode::<Ages>(&encode(&a)), Ok(a));
        let f = File { bytes: alloc::vec![1, 2, 3] };
        assert_eq!(decode::<File>(&encode(&f)), Ok(f));
        let k = Ask { ages: true, file: false };
        assert_eq!(decode::<Ask>(&encode(&k)), Ok(k));
        let s = Symbols { start: 0, symbols: alloc::vec![Symbol { sum: 1, check: 2, count: -1 }] };
        assert_eq!(decode::<Symbols>(&encode(&s)), Ok(s));
        let p = Pull { epoch: 5, want: alloc::vec![Want { identity: Identity([4; 32]), lower: 1 }] };
        assert_eq!(decode::<Pull>(&encode(&p)), Ok(p));
    }

    #[test]
    fn leaf_sizes_match_the_design() {
        // Design 2.2: a whole leaf proof is 712 bytes at height 20 with an 8-byte
        // epoch (postcard's varint epoch makes it 709); one leaf on, an answer to a
        // watcher is about 72.
        let epoch = 90_000_000;
        let full = Leaf { identity: Identity([1; 32]), epoch, leaf: [2; 32], path: alloc::vec![[3; 32]; 20] };
        let n = encode(&full).len();
        assert!((709..=718).contains(&n), "{n}");
        let one = Leaves { epoch, answers: alloc::vec![Answer { at: 1000, leaf: [2; 32], lower: alloc::vec![[3; 32]] }] };
        let per = encode(&one).len() - encode(&Leaves { epoch, answers: alloc::vec![] }).len();
        assert!((66..=72).contains(&per), "{per}");
    }
}
