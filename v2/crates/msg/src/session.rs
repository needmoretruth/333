//! Bodies of the frames that make up a conversation.

use crate::item::Item;
use alloc::vec::Vec;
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
    /// The rule numbers the sender is ready for (rule activation counts these).
    pub ready: Vec<u16>,
}

/// A verifier asks the prover for its presence proof of `epoch`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Ask {
    /// The epoch.
    pub epoch: u64,
    /// The asking verifier (must be drawn for the prover).
    pub verifier: Identity,
    /// The prover asked.
    pub prover: Identity,
}

/// A prover's presence proof of `epoch`, answering an Ask or presented unasked by
/// a prover behind a router.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Presence {
    /// The epoch.
    pub epoch: u64,
    /// The verifier it is for.
    pub verifier: Identity,
    /// The prover.
    pub prover: Identity,
    /// The proof (`Proof::to_bytes`).
    pub proof: Vec<u8>,
}

/// A newcomer asks to be enrolled.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct JoinRequest {
    /// The newcomer's identity document.
    pub inception: Vec<u8>,
    /// The epoch of the proof (the newcomer's current epoch).
    pub epoch: u64,
    /// The newcomer's presence proof of `epoch`: it holds the seed.
    pub proof: Vec<u8>,
}

/// Why a join request was refused.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Refusal {
    /// The identity does not start with `333`.
    Prefix,
    /// The identity starts with `666` or `111` (SPEC 4.3).
    Heresy,
    /// The document or proof does not check out, or the epoch is wrong.
    Invalid,
    /// The member has enrolled as many newcomers as it may this epoch.
    Busy,
    /// The member is not enrolled itself.
    NotMember,
}

/// The answer to a join request.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct JoinAnswer {
    /// The genesis identity of the network.
    pub genesis: Identity,
    /// The enrollment record, or why not.
    pub result: Result<Item, Refusal>,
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
        let h = Hello { net: 19_980, genesis: None, version: VERSION, caps: Caps::ours(3), identity: Some(Identity([1; 32])), epoch: 9, ready: alloc::vec![1] };
        assert_eq!(decode::<Hello>(&encode(&h)), Ok(h));
        let j = JoinAnswer { genesis: Identity([2; 32]), result: Err(Refusal::Heresy) };
        assert_eq!(decode::<JoinAnswer>(&encode(&j)), Ok(j));
        let s = Symbols { start: 0, symbols: alloc::vec![Symbol { sum: 1, check: 2, count: -1 }] };
        assert_eq!(decode::<Symbols>(&encode(&s)), Ok(s));
    }
}
