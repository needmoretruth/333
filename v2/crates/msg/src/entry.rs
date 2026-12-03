//! Bodies of the messages that find the network: DHT lookups, meeting points and
//! the same-network beacon.

use crate::item::Item;
use alloc::string::String;
use alloc::vec::Vec;
use n333_crypto::Digest;
use n333_wire::{DecodeError, Identity, decode, encode};
use serde::{Deserialize, Serialize};

/// A node asks a DHT node for the nodes it knows nearest `target` and for the
/// records it holds of the identity `target`, if it is one.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Find {
    /// The target: an identity, or any 32 bytes when only nodes are wanted.
    pub target: Digest,
}

/// A DHT node: an identity at a dialable address. Unsigned: the asker computes the
/// routing id from the address itself, and the node there must show the identity
/// in its Hello.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Peer {
    /// The identity.
    pub identity: Identity,
    /// `IP:PORT`.
    pub addr: String,
}

/// The answer to a [`Find`].
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Found {
    /// The target asked for.
    pub target: Digest,
    /// At most eight nodes nearest the target in routing-id distance.
    pub peers: Vec<Peer>,
    /// Records of the target identity the node holds (its address record), which
    /// the asker checks like any record.
    pub items: Vec<Item>,
}

/// The most records a meeting point sends in one answer: about one megabyte, half a
/// frame.
pub const MEET_MAX: usize = 32;

/// A visit to a meeting point: which network the visitor looks for, and the
/// visitor's own signed address record if others can dial it.
///
/// A meeting point needs no identity and is no member of anything: anyone runs
/// one. It keeps a visitor's record only if the record's address is the address the
/// visit came from and its signature checks on the named network, and it learns
/// every visitor's address.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Meet {
    /// The network: its genesis identity.
    pub genesis: Identity,
    /// The visitor's signed address record (the bytes of a record of kind 102).
    pub visit: Option<Vec<u8>>,
}

/// A meeting point's answer: signed address records of recent visitors of that
/// network, at most [`MEET_MAX`]. The meeting point can leave records out or pick
/// which to send, but cannot make one: each is signed by its identity on the
/// network, and the node at the address must show that identity.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Met {
    /// The records.
    pub records: Vec<Vec<u8>>,
}

/// FROZEN: the first bytes of a same-network beacon datagram, so a beacon is never
/// mistaken for another program's broadcast.
pub const BEACON_MAGIC: [u8; 4] = *b"333b";

/// A same-network beacon: a node that takes connections says, by UDP broadcast on
/// its own network segment, which 333 network it is on and where to dial it (the
/// datagram's source address with this port). Unsigned: the node that answers there
/// must show the identity and the genesis in its Hello.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Beacon {
    /// The epoch length of the network.
    pub net: u32,
    /// The genesis identity.
    pub genesis: Identity,
    /// The identity of the node.
    pub identity: Identity,
    /// The TCP port it takes connections on.
    pub port: u16,
}

impl Beacon {
    /// The datagram: the magic, then the body.
    #[must_use]
    pub fn to_bytes(&self) -> Vec<u8> {
        let mut out = BEACON_MAGIC.to_vec();
        out.extend(encode(self));
        out
    }

    /// Reads a datagram.
    ///
    /// # Errors
    /// [`DecodeError`] when the magic or the body is wrong.
    pub fn from_bytes(bytes: &[u8]) -> Result<Self, DecodeError> {
        match bytes.split_at_checked(4) {
            Some((magic, body)) if magic == BEACON_MAGIC => decode(body),
            _ => Err(DecodeError::Malformed),
        }
    }
}

/// The body of a Punch frame (spec/entry.md section 11): how a node behind a
/// router is reached through its door, a node others can dial.
///
/// Addresses here are the ones the door saw each connection come from, never one
/// a node states about itself: a dialler cannot make a node dial a third party,
/// and no machine information crosses.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Punch {
    /// First frame of a connection a node behind a router opened: hold it open as
    /// the door of `identity`, the sender's first identity.
    Hold(Identity),
    /// The answer to a Hold: the door is open, and the sender's connection came
    /// from this address.
    Open(String),
    /// First frame of a dialler's connection: introduce me to `identity`, whose
    /// record names this node as its door.
    Ask(Identity),
    /// Dial this address now, from the port of the connection this frame came on:
    /// sent at once to both sides, each given the other's.
    Dial(String),
    /// No door is held for the identity asked, or there is no room for another.
    Shut,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bodies_round_trip() {
        let f = Found { target: [1; 32], peers: alloc::vec![Peer { identity: Identity([2; 32]), addr: "10.0.0.1:3333".into() }], items: alloc::vec![] };
        assert_eq!(decode::<Found>(&encode(&f)), Ok(f));
        let m = Meet { genesis: Identity([3; 32]), visit: Some(alloc::vec![1, 2]) };
        assert_eq!(decode::<Meet>(&encode(&m)), Ok(m));
        let b = Beacon { net: 19_980, genesis: Identity([4; 32]), identity: Identity([5; 32]), port: 3333 };
        assert_eq!(Beacon::from_bytes(&b.to_bytes()), Ok(b));
        assert!(Beacon::from_bytes(b"333x").is_err());
        for p in [
            Punch::Hold(Identity([6; 32])),
            Punch::Open("203.0.113.9:40000".into()),
            Punch::Ask(Identity([7; 32])),
            Punch::Dial("1.2.3.4:5".into()),
            Punch::Shut,
        ] {
            assert_eq!(decode::<Punch>(&encode(&p)), Ok(p));
        }
        // The variant is its index (postcard): FROZEN with the kind number.
        assert_eq!(encode(&Punch::Shut), alloc::vec![4]);
    }
}
