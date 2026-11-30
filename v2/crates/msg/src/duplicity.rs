//! Equivocation: two signed records of one identity with the same sequence number
//! and different content, kept together as a proof anyone can check.
//!
//! A node keeps the first record it saw for a sequence number (first seen wins,
//! as in KERI) and never replaces it. When a second, different one arrives, the pair
//! is the proof: it names the identity, needs nobody's word, and spreads like any
//! other record, so everybody can see that the identity said two things. It changes
//! no count: counting is by leaves (design 2.3).

use crate::records::{Address, Batch, open_signed};
use alloc::vec::Vec;
use n333_wire::{Identity, Kind, Signed, decode};
use serde::{Deserialize, Serialize};

/// Two records of one kind that contradict each other.
///
/// The two are in byte order, so one pair has one encoding and one item id.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Equivocation {
    /// The kind number of both records.
    pub kind: u16,
    /// The record whose bytes sort first.
    pub first: Vec<u8>,
    /// The other record.
    pub second: Vec<u8>,
}

/// What a valid equivocation proves: who signed both, and the sequence number they
/// share. The signatures are checked by the caller against the identity's key.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Duplicity {
    /// The identity that signed both.
    pub identity: Identity,
    /// The sequence number both carry (an address's epoch, a batch's number).
    pub sequence: u64,
    /// The two signed envelopes, for checking their signatures.
    pub signed: [Signed; 2],
}

/// The signer and sequence number of a record of a kind that has one.
fn sequence_of(kind: u16, bytes: &[u8]) -> Option<(Identity, u64, Signed)> {
    match Kind::from_number(kind)? {
        Kind::Address => open_signed::<Address>(bytes).ok().and_then(|o| Some((o.body.identity()?, o.body.epoch, o.signed))),
        Kind::Batch => open_signed::<Batch>(bytes).ok().map(|o| (o.body.identity, u64::from(o.body.batch), o.signed)),
        _ => None,
    }
}

impl Equivocation {
    /// The proof made of records `a` and `b` of `kind`, in canonical order; `None`
    /// unless they contradict each other ([`Self::check`]).
    #[must_use]
    pub fn of(kind: u16, a: &[u8], b: &[u8]) -> Option<Self> {
        let (first, second) = if a <= b { (a, b) } else { (b, a) };
        let e = Self { kind, first: first.to_vec(), second: second.to_vec() };
        e.check().map(|_| e)
    }

    /// What this proves, if it is well formed: both records of a kind with a
    /// sequence number, by one identity, with one sequence number, different bodies,
    /// and in byte order.
    #[must_use]
    pub fn check(&self) -> Option<Duplicity> {
        let (id_a, seq_a, sig_a) = sequence_of(self.kind, &self.first)?;
        let (id_b, seq_b, sig_b) = sequence_of(self.kind, &self.second)?;
        let ordered = self.first < self.second;
        (id_a == id_b && seq_a == seq_b && sig_a.body != sig_b.body && ordered).then_some(Duplicity { identity: id_a, sequence: seq_a, signed: [sig_a, sig_b] })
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
    use crate::records::seal;
    use n333_wire::{Inception, encode};

    fn doc() -> Inception {
        let mut b = [7u8; n333_wire::INCEPTION_LEN];
        b[0] = 1; // version
        b[9] = 10; // height
        Inception::from_bytes(&b).unwrap()
    }

    fn address(epoch: u64, addr: &str) -> Vec<u8> {
        let a = Address { rule: 1, epoch, inception: doc().to_bytes().to_vec(), addr: Some(addr.into()), key: None, only: false, offers: Vec::new() };
        encode(&seal(&a, |b| (1, b.to_vec())))
    }

    #[test]
    fn two_bodies_one_sequence_is_a_proof() {
        let (a, b) = (address(5, "10.0.0.1:1"), address(5, "10.0.0.2:1"));
        let e = Equivocation::of(Kind::Address.number(), &b, &a).unwrap();
        let d = e.check().unwrap();
        assert_eq!((d.identity, d.sequence), (doc().identity(), 5));
        assert_eq!(Equivocation::of(Kind::Address.number(), &a, &b), Some(e.clone()), "one pair, one encoding");
        assert_eq!(Equivocation::from_bytes(&encode(&e)), Some(e));
    }

    #[test]
    fn anything_else_is_not() {
        let (a, c) = (address(5, "10.0.0.1:1"), address(6, "10.0.0.2:1"));
        assert!(Equivocation::of(Kind::Address.number(), &a, &c).is_none(), "different sequence numbers");
        assert!(Equivocation::of(Kind::Address.number(), &a, &a).is_none(), "the same record twice");
        assert!(Equivocation::of(Kind::Batch.number(), &a, &c).is_none(), "records of another kind");
        let swapped = Equivocation { kind: Kind::Address.number(), first: address(5, "10.0.0.2:1"), second: address(5, "10.0.0.1:1") };
        assert!(swapped.check().is_none(), "not in byte order");
    }
}
