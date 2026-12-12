//! Crossings and the proofs of one-time bridges (spec/stable.md 12).
//!
//! An identity of document version 2 or 3 holds a one-time bridge in each of
//! `n333_crypto::BRIDGE_FAMILIES`. On the day the network leaves the suite it
//! runs on, the identity signs a crossing with every bridge: it carries a new
//! document in the new suite, whose name is made in the new suite's families
//! and which names the old one as its ancestor, its new key, chain and next
//! bridges. The nodes that take it in its window move what they hold of the
//! old name to the new one; any other node knows only the new name. A record
//! signed by bridges carries their signatures as [`Proof`]s in the envelope's
//! signature field, under scheme [`PROOFS`].

use crate::records::seal;
use alloc::vec::Vec;
use n333_crypto::Digest;
use n333_wire::{Identity, Inception, Signed, decode, encode};
use serde::{Deserialize, Serialize};

/// FROZEN: the envelope scheme number of a record whose signature field is a
/// postcard list of [`Proof`]s rather than one signature.
pub const PROOFS: u8 = 5;

/// One bridge: its family's number and the commitment to its public key
/// (`n333_crypto::bridge::commitment`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Bridge {
    /// The family (`n333_crypto::Family::number`).
    pub family: u8,
    /// `H_f("333.v2.bridge", public key)` in that family.
    pub commitment: Digest,
}

/// One signature in a record signed by several keys.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Proof {
    /// The scheme (3, 4: a bridge of SHA-3, of BLAKE2s; 1, 2: an SLH-DSA key).
    pub scheme: u8,
    /// The public key that signed.
    pub public: Vec<u8>,
    /// The signature.
    pub signature: Vec<u8>,
}

/// A crossing, sealed with proofs ([`seal_proofs`]): every bridge the
/// identity holds over the [`Crossing::claim`] under `bound("333.v2.rec.cross",
/// network)` with leaf 0 (for a document of version 1, which holds none: its
/// key), and the new document's key over the whole body under
/// `bound("333.v2.rec.cross.key", network)`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Crossing {
    /// The rule number this record was made under.
    pub rule: u16,
    /// The document of the name it leaves: the record checks on its own.
    pub inception: Vec<u8>,
    /// The switch's epoch: the first the new name runs in.
    pub epoch: u64,
    /// The new document. Any later release's document format: this build
    /// reads the versions it knows (`n333_wire::Inception::from_bytes`) and
    /// carries the rest.
    pub to: Vec<u8>,
}

/// What the bridges of a crossing sign: its epoch and the new document. The
/// new document is made from the bridges' roots and the old document alone,
/// so every machine of one identity signs the same bytes, and a one-time leaf
/// never signs two messages.
#[derive(Serialize)]
struct CrossClaim<'a> {
    epoch: u64,
    to: &'a [u8],
}

impl Crossing {
    /// The bytes its bridges sign.
    #[must_use]
    pub fn claim(&self) -> Vec<u8> {
        encode(&CrossClaim { epoch: self.epoch, to: &self.to })
    }

    /// The new document, if this build reads its version.
    #[must_use]
    pub fn next(&self) -> Option<Inception> {
        Inception::from_bytes(&self.to)
    }

    /// The document of the name it leaves, if it reads.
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

/// `body` sealed with `proofs`, each over the body's bytes or a part of them
/// (the record kind says which).
#[must_use]
pub fn seal_proofs<T: Serialize>(body: &T, proofs: &[Proof]) -> Signed {
    seal(body, |_| (PROOFS, encode(&proofs)))
}

/// The proofs of a record sealed by [`seal_proofs`]; `None` for any other.
#[must_use]
pub fn proofs_of(signed: &Signed) -> Option<Vec<Proof>> {
    if signed.scheme != PROOFS {
        return None;
    }
    decode(&signed.signature).ok()
}

/// The proofs as `n333_crypto::bridge::all_signed` reads them.
#[must_use]
pub fn proof_view(proofs: &[Proof]) -> Vec<n333_crypto::bridge::Proof<'_>> {
    proofs.iter().map(|p| (p.scheme, &p.public[..], &p.signature[..])).collect()
}

/// Proofs from `(scheme, public, signature)` triples.
#[must_use]
pub fn proofs(made: Vec<n333_crypto::bridge::Made>) -> Vec<Proof> {
    made.into_iter().map(|(scheme, public, signature)| Proof { scheme, public, signature }).collect()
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
    }

    /// What a crossing moves to is not limited to what this build knows: a
    /// later release can carry a document of a later format (here 2,100
    /// bytes, room for an ML-DSA-65 key of 1,952 and a 48-byte commitment to
    /// another presence proof). The bridges' signatures cover it and check
    /// the same; this build carries the record and does not take it.
    #[test]
    fn a_crossing_can_name_any_later_suite() {
        use crate::records::{bound, open_canonical};
        use n333_crypto::bridge::{Roots, all_signed, sign_all};
        use n333_crypto::{BRIDGE_FAMILIES, Family, domain};
        let roots = Roots::from_secret(&[9; 32]);
        let to = alloc::vec![9; 2100];
        let body = Crossing { rule: 2, inception: alloc::vec![7; 242], epoch: 90_000_000, to };
        let dom = bound(domain::REC_CROSS, &Identity([0x33; 32]));
        let made = sign_all(&roots, &BRIDGE_FAMILIES, 0, &dom, &body.claim()).unwrap();
        let bytes = encode(&seal_proofs(&body, &proofs(made)));
        let Ok(opened) = open_canonical::<Crossing>(&bytes) else { panic!("the record does not read back") };
        assert_eq!(opened.body, body);
        let got = proofs_of(&opened.signed).unwrap();
        let required: Vec<(Family, Digest)> = BRIDGE_FAMILIES.into_iter().zip(roots.commitments()).collect();
        assert!(all_signed(&required, &proof_view(&got), 0, &dom, &opened.body.claim()));
        assert!(!all_signed(&required, &proof_view(&got[..1]), 0, &dom, &opened.body.claim()), "every family signs");
        assert!(opened.body.next().is_none(), "this build does not read that format");
    }
}
