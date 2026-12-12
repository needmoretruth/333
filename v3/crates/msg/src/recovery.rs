//! Recovery records: the backup moves an identity of document version 2 to a
//! new key generation, or ends it (spec/stable.md 12.5).
//!
//! The document commits to a recovery bridge in each family of
//! `n333_crypto::BRIDGE_FAMILIES`, made from the backup, which no node holds.
//! Leaf `k` of each signs the move to generation `k`, leaf
//! `n333_crypto::bridge::RETIRE_LEAF` the retirement. What a leaf signs (the
//! [`Claim`]) depends on the backup, `k` and the suite alone, not on the
//! document: every node of the identity, made again on any machine and in any
//! epoch, signs the same bytes, so a one-time leaf never signs two messages
//! (one backup moves or retires all the identity's nodes at once). The new key then signs the whole record, epoch and
//! anchor included. A node takes the record only with the bridges of every
//! family that stands, before a switch and after it alike.

use crate::crossing::Bridge;
use alloc::vec::Vec;
use n333_crypto::{Digest, PUBLIC_KEY_LEN, PublicKey, Suite};
use n333_wire::{Identity, Inception, encode};
use serde::{Deserialize, Serialize};

/// Where a recovery moves an identity.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Moved {
    /// The suite of the new key and chain (the network's suite at the time).
    pub suite: u16,
    /// The new key.
    pub key: Vec<u8>,
    /// The anchor of the new chain of the batch the record's epoch falls in.
    pub anchor: Vec<u8>,
    /// The node's new bridges, from the backup.
    pub bridges: Vec<Bridge>,
}

/// A recovery or retirement, sealed with proofs (`crate::seal_proofs`): the
/// recovery bridges over the [`Claim`] under `bound("333.v2.rec.recover",
/// genesis)`, and for a recovery the new key over the whole body under
/// `bound("333.v2.rec.recover.key", genesis)`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Recovery {
    /// The rule number this record was made under.
    pub rule: u16,
    /// The identity document: the record checks on its own.
    pub inception: Vec<u8>,
    /// The key generation it moves to (1 to 30); the recovery bridges' leaf.
    pub generation: u8,
    /// The epoch it was made in: leaves of earlier epochs are refused after it.
    pub epoch: u64,
    /// `None`: the identity is retired for good.
    pub to: Option<Moved>,
}

/// What the recovery bridges sign: everything of a recovery that follows from
/// the backup and the generation.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Claim {
    /// The generation; the retirement leaf for a retirement.
    pub generation: u8,
    /// The new suite, key and bridges; empty for a retirement.
    pub suite: u16,
    /// The new key.
    pub key: Vec<u8>,
    /// The new bridges.
    pub bridges: Vec<Bridge>,
}

impl Recovery {
    /// The identity document, if it reads.
    #[must_use]
    pub fn document(&self) -> Option<Inception> {
        Inception::from_bytes(&self.inception)
    }

    /// The identity the record is about.
    #[must_use]
    pub fn identity(&self) -> Option<Identity> {
        self.document().map(|d| d.identity())
    }

    /// The leaf of the recovery bridges this record is signed with.
    #[must_use]
    pub fn leaf(&self) -> u32 {
        if self.to.is_some() { u32::from(self.generation) } else { n333_crypto::bridge::RETIRE_LEAF }
    }

    /// The bytes the recovery bridges sign.
    #[must_use]
    pub fn claim(&self) -> Vec<u8> {
        let (suite, key, bridges) = self.to.as_ref().map_or((0, Vec::new(), Vec::new()), |m| (m.suite, m.key.clone(), m.bridges.clone()));
        let generation = if self.to.is_some() { self.generation } else { 0 };
        encode(&Claim { generation, suite, key, bridges })
    }

    /// The new suite, key and anchor, when this build knows the suite and the
    /// bytes have its lengths.
    #[must_use]
    pub fn head(&self) -> Option<(Suite, PublicKey, Digest)> {
        let m = self.to.as_ref()?;
        let key = <[u8; PUBLIC_KEY_LEN]>::try_from(&m.key[..]).ok()?;
        Some((Suite::from_number(m.suite)?, PublicKey(key), <Digest>::try_from(&m.anchor[..]).ok()?))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_claim_leaves_out_the_epoch_and_the_anchor() {
        let to = Moved { suite: 1, key: alloc::vec![1; 64], anchor: alloc::vec![2; 32], bridges: Vec::new() };
        let r = Recovery { rule: 2, inception: alloc::vec![3; 242], generation: 4, epoch: 100, to: Some(to.clone()) };
        let later = Recovery { epoch: 200, to: Some(Moved { anchor: alloc::vec![5; 32], ..to }), ..r.clone() };
        assert_eq!(r.claim(), later.claim(), "made again later, the bridges sign the same bytes");
        assert_ne!(r.claim(), Recovery { generation: 5, ..r.clone() }.claim());
        let retired = Recovery { to: None, ..r.clone() };
        assert_eq!(retired.leaf(), n333_crypto::bridge::RETIRE_LEAF);
        assert_eq!(retired.claim(), Recovery { generation: 9, epoch: 7, ..retired.clone() }.claim());
        assert_eq!(r.claim(), Recovery { inception: alloc::vec![4; 242], ..r.clone() }.claim(), "every node of the identity signs the same");
        assert_eq!(r.leaf(), 4);
    }
}
