//! Items: records as set reconciliation sees them.

use alloc::vec::Vec;
use n333_crypto::{domain, hash_parts};
use serde::{Deserialize, Serialize};

/// One record as exchanged: its kind number and its exact bytes.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Item {
    /// The record's kind number (`n333_wire::Kind::number`).
    pub kind: u16,
    /// The record's bytes: an encoded `Signed`, or an encoded `LiveProof`.
    pub bytes: Vec<u8>,
}

impl Item {
    /// The short id of this item in set reconciliation.
    #[must_use]
    pub fn id(&self) -> u64 {
        item_id(self.kind, &self.bytes)
    }
}

/// The short id of an item: the first eight bytes of `H("333.v2.item", kind, bytes)`.
///
/// FROZEN. Sixty-four bits: two different records collide with probability 2^-64
/// per pair, far below anything a set of a few hundred thousand records meets, and a
/// deliberate collision only hides one record from one exchange (the next exchange
/// with another peer still carries it).
#[must_use]
pub fn item_id(kind: u16, bytes: &[u8]) -> u64 {
    let d = hash_parts(domain::ITEM, &[&kind.to_be_bytes(), bytes]);
    let [a, b, c, e, f, g, h, i, ..] = d;
    u64::from_be_bytes([a, b, c, e, f, g, h, i])
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn kind_is_part_of_the_id() {
        assert_ne!(item_id(100, b"x"), item_id(101, b"x"));
        let it = Item { kind: 100, bytes: b"x".to_vec() };
        assert_eq!(it.id(), item_id(100, b"x"));
    }
}
