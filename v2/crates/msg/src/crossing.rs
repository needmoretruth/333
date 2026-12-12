//! The records of leaving a hash family: bridge records and crossings
//! (spec/stable.md 12).
//!
//! An identity holds a one-time bridge in each family it does not run on. A
//! document of version 2 carries their commitments; an identity of version 1
//! (or one that rotated, or one that wants a family added) states them in a
//! bridge record signed by its current key while that key's family holds. On
//! the day the network leaves a family, the identity signs a crossing with one
//! bridge: from that epoch it runs on the suite the crossing names, with the
//! key, chain and next bridges the crossing carries. Its name does not change.

use alloc::vec::Vec;
use n333_crypto::{Digest, PUBLIC_KEY_LEN, PublicKey, Suite};
use n333_wire::{Identity, Inception};
use serde::{Deserialize, Serialize};

/// One bridge: its family's number and the commitment to its public key
/// (`n333_crypto::bridge::commitment`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Bridge {
    /// The family (`n333_crypto::Family::number`).
    pub family: u8,
    /// `H_f("333.v2.bridge", public key)` in that family.
    pub commitment: Digest,
}

/// An identity's bridges, signed by its current key under
/// `bound("333.v2.rec.bridge", genesis)`. The newest of an identity wins; a
/// node keeps the epoch it first took the bridges in, since after a switch
/// only bridges it held before the switch carry a crossing.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Bridges {
    /// The rule number this record was made under.
    pub rule: u16,
    /// The identity document: the record checks on its own.
    pub inception: Vec<u8>,
    /// The epoch it was made in; of two, the later wins.
    pub epoch: u64,
    /// The bridges, one per family; families this build does not know are
    /// carried and not used.
    pub bridges: Vec<Bridge>,
}

/// Where a crossing moves an identity.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Next {
    /// The suite (`n333_crypto::Suite::number`): how the identity signs and
    /// how it proves presence from now on. Any suite of the release that names
    /// the switch; nothing in the document named it in advance, and the bytes
    /// below have the lengths that suite gives them.
    pub suite: u16,
    /// The signing key in the suite's scheme (64 bytes for suites 1 and 2).
    pub key: Vec<u8>,
    /// The suite's commitment to its presence proofs; for suites 1 and 2 the
    /// 32-byte anchor of the chain, in the suite's family under the new key,
    /// of the batch the crossing's epoch falls in.
    pub anchor: Vec<u8>,
    /// The bridges for the next crossing.
    pub bridges: Vec<Bridge>,
    /// Commitments to one-time recovery bridges made from the backup, for a
    /// rotation after a switch (spec/stable.md 12.6); empty when the node that
    /// crossed did not hold them.
    pub recovery: Vec<Bridge>,
}

/// A crossing, signed by the bridge it names under
/// `bound("333.v2.rec.cross", genesis)`, its scheme number naming the family
/// (3 SHA-3, 4 BLAKE2s).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Crossing {
    /// The rule number this record was made under.
    pub rule: u16,
    /// The identity document: the record checks on its own.
    pub inception: Vec<u8>,
    /// The first epoch the identity runs on the new suite; leaves of earlier
    /// epochs are not taken under it.
    pub epoch: u64,
    /// The bridge's public key (60 bytes), which hashes to a commitment the
    /// identity holds.
    pub bridge: Vec<u8>,
    /// The suite, key, chain and bridges it moves to.
    pub to: Next,
}

impl Bridges {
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
}

impl Next {
    /// The suite, its key and its chain's anchor, when this build knows the
    /// suite and the bytes have its lengths.
    #[must_use]
    pub fn head(&self) -> Option<(Suite, PublicKey, Digest)> {
        let key = <[u8; PUBLIC_KEY_LEN]>::try_from(&self.key[..]).ok()?;
        let anchor = <Digest>::try_from(&self.anchor[..]).ok()?;
        Some((Suite::from_number(self.suite)?, PublicKey(key), anchor))
    }
}

impl Crossing {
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
}

/// The commitments of `bridges` in the order of `n333_crypto::BRIDGE_FAMILIES`
/// (zero for a family missing).
#[must_use]
pub fn in_order(bridges: &[Bridge]) -> [Digest; 2] {
    n333_crypto::BRIDGE_FAMILIES.map(|f| bridges.iter().find(|b| b.family == f.number()).map_or([0; 32], |b| b.commitment))
}

/// `commitments` in the order of `n333_crypto::BRIDGE_FAMILIES` as a list.
#[must_use]
pub fn listed(commitments: &[Digest; 2]) -> Vec<Bridge> {
    n333_crypto::BRIDGE_FAMILIES.iter().zip(commitments).map(|(f, c)| Bridge { family: f.number(), commitment: *c }).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bridges_list_and_order_round_trip() {
        let c = [[1; 32], [2; 32]];
        assert_eq!(in_order(&listed(&c)), c);
        assert_eq!(in_order(&[]), [[0; 32]; 2]);
        let next = Next { suite: 2, key: alloc::vec![7; 64], anchor: alloc::vec![0; 32], bridges: listed(&c), recovery: Vec::new() };
        assert_eq!(next.head().map(|(s, _, _)| s), Some(Suite::Two));
        assert!(Next { suite: 9, ..next.clone() }.head().is_none(), "a suite this build does not know");
        assert!(Next { key: alloc::vec![7; 63], ..next }.head().is_none());
    }

    /// What a crossing moves to is not limited to what this build knows: a
    /// later release can name a suite with another signature (here a key of
    /// 1,952 bytes, an ML-DSA-65 key's size) and another presence proof (a
    /// 48-byte commitment). The bridge's signature covers it and checks the
    /// same; this build carries the record and does not take it.
    #[test]
    fn a_crossing_can_name_any_later_suite() {
        use crate::records::{bound, open_canonical, seal};
        use n333_crypto::bridge::{Roots, scheme_of, sign, verify};
        use n333_crypto::{Family, domain};
        let roots = Roots::from_secret(&[9; 32]);
        let to = Next {
            suite: 0x0300,
            key: alloc::vec![5; 1952],
            anchor: alloc::vec![6; 48],
            bridges: listed(&[[1; 32], [2; 32]]),
            recovery: listed(&[[3; 32], [4; 32]]),
        };
        let body = Crossing { rule: 2, inception: alloc::vec![7; 210], epoch: 90_000_000, bridge: roots.public(Family::Blake2s).unwrap_or_default(), to };
        let dom = bound(domain::REC_CROSS, &Identity([0x33; 32]));
        let mut sig = Vec::new();
        let signed = seal(&body, |m| {
            sig = sign(&roots, Family::Blake2s, &dom, m).map(|(_, s)| s).unwrap_or_default();
            (scheme_of(Family::Blake2s).unwrap_or(0), sig.clone())
        });
        let bytes = n333_wire::encode(&signed);
        let Ok(opened) = open_canonical::<Crossing>(&bytes) else { panic!("the record does not read back") };
        assert_eq!(opened.body, body);
        assert!(verify(Family::Blake2s, &body.bridge, &dom, &opened.signed.body, &opened.signed.signature));
        assert!(opened.body.to.head().is_none(), "this build does not know suite 0x0300");
    }
}
