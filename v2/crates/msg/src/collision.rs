//! Collision: two different inputs to which one hash family gives the same
//! digest, kept together as a proof anyone checks with two hashes
//! (spec/stable.md 12.4).
//!
//! A family that gives two inputs one digest no longer tells them apart, and
//! everything signed in it can be forged once that costs little. The proof
//! needs nobody's key and nobody's word: a node that checks it knows the family
//! fell, whoever sent it, so no release and no seat is needed to leave the
//! family. A false proof fails the check and goes no further than the node it
//! reached.

use alloc::vec::Vec;
use n333_crypto::Family;
use n333_wire::decode;
use serde::{Deserialize, Serialize};

/// The most bytes either input may have (FROZEN, version 1): a published
/// collision of a Merkle-Damgard or sponge hash is a shared prefix and a few
/// blocks, well within it, and a proof fits one Items frame on a board.
pub const COLLISION_SIDE: usize = 8192;

/// Two inputs of one digest in one family, and the epoch it was raised in.
///
/// The two are in byte order, so one pair raised in one epoch has one
/// encoding.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Collision {
    /// The family's number ([`Family::number`]).
    pub family: u8,
    /// The epoch the proof was first raised in, as its raiser's node counted
    /// it: the switch it starts is a fixed number of epochs after it, so every
    /// node that holds the proof names the same epoch, whenever it got it.
    pub epoch: u64,
    /// The input whose bytes sort first.
    pub first: Vec<u8>,
    /// The other input.
    pub second: Vec<u8>,
}

impl Collision {
    /// The proof that `a` and `b` collide in `family`, raised in `epoch`, in
    /// canonical order; `None` unless it checks ([`Self::check`]).
    #[must_use]
    pub fn of(family: Family, epoch: u64, a: &[u8], b: &[u8]) -> Option<Self> {
        let (first, second) = if a <= b { (a, b) } else { (b, a) };
        let c = Self { family: family.number(), epoch, first: first.to_vec(), second: second.to_vec() };
        c.check().map(|_| c)
    }

    /// The family this proves broken, if it holds: a family this build
    /// knows, two different inputs in byte order within [`COLLISION_SIDE`],
    /// one plain digest ([`Family::digest`]) of both.
    #[must_use]
    pub fn check(&self) -> Option<Family> {
        let family = Family::from_number(self.family)?;
        let sized = self.first.len() <= COLLISION_SIDE && self.second.len() <= COLLISION_SIDE;
        (sized && self.first < self.second && family.digest(&self.first) == family.digest(&self.second)).then_some(family)
    }

    /// Reads an encoded proof.
    #[must_use]
    pub fn from_bytes(bytes: &[u8]) -> Option<Self> {
        decode(bytes).ok()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn two_inputs_of_two_digests_prove_nothing() {
        assert_eq!(Collision::of(Family::Sha2, 7, b"one", b"two"), None);
        let same = Collision { family: Family::Sha2.number(), epoch: 7, first: b"one".to_vec(), second: b"one".to_vec() };
        assert_eq!(same.check(), None, "one input twice is no collision");
        let unknown = Collision { family: 0, epoch: 7, first: Vec::new(), second: b"x".to_vec() };
        assert_eq!(unknown.check(), None, "a family this build does not know proves nothing");
    }
}
