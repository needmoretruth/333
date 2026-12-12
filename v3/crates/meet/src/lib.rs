//! Meeting points: where nodes of a network meet, run by anyone.
//!
//! A meeting point holds no identity and belongs to no network. A visitor names a
//! network by its genesis and may leave its own signed address record; the meeting
//! point keeps the record only if its signature checks on that network and its
//! address is the address the visit came from, and answers with the records of
//! recent visitors. So a meeting point can leave records out, pick which to send,
//! or stop running, but it cannot make a record: a record is signed by its identity,
//! and the node at the address must show that identity when dialled. It does learn
//! the address of every visitor; that is the price of using one, and why a node
//! uses meeting points only as one entry source among several.
//!
//! [`check`] is the one check of a record both sides run: the meeting point before
//! keeping it, the node before dialling it.

#![no_std]
#![forbid(unsafe_code)]
#![cfg_attr(test, allow(clippy::unwrap_used, clippy::expect_used, clippy::indexing_slicing, clippy::panic))]

extern crate alloc;

use alloc::vec::Vec;
use core::net::{IpAddr, SocketAddr};
use n333_crypto::{PublicKey, domain};
use n333_msg::{Address, MEET_MAX, bound, open_signed};
use n333_wire::{Identity, Prefix};

/// Records a meeting point keeps per network (program default; about two megabytes).
pub const PER_NETWORK: usize = 64;

/// Networks a meeting point keeps records of; the least recently visited goes.
pub const NETWORKS: usize = 4;

/// Records from one IP address per network, so one address cannot fill the board.
pub const PER_HOST: usize = 2;

/// A signature check: key, domain, body, scheme, signature.
pub trait Verify: FnMut(&PublicKey, &[u8], &[u8], u8, &[u8]) -> bool {}
impl<F: FnMut(&PublicKey, &[u8], &[u8], u8, &[u8]) -> bool> Verify for F {}

/// A record that passed [`check`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Checked {
    /// The signer.
    pub id: Identity,
    /// The address it stated.
    pub addr: SocketAddr,
    /// The epoch of the statement.
    pub epoch: u64,
}

/// Why a record was not taken.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Refusal {
    /// It does not read as an address record with an identity document.
    Malformed,
    /// It states no dialable `IP:PORT`.
    NotDialable,
    /// Its signature does not check on the named network, or the identity is not
    /// one the network takes.
    Signature,
    /// Its address is not the address the visit came from.
    OtherAddress,
}

/// Checks a signed address record on the network of `genesis`: it reads, names a
/// faithful identity, states `IP:PORT`, and is signed by that identity over the
/// address domain bound to the genesis.
///
/// # Errors
/// The [`Refusal`].
pub fn check(genesis: &Identity, record: &[u8], verify: &mut impl Verify) -> Result<Checked, Refusal> {
    let o = open_signed::<Address>(record).map_err(|_| Refusal::Malformed)?;
    let doc = o.body.document().ok_or(Refusal::Malformed)?;
    let addr: SocketAddr = o.body.addr.as_deref().and_then(|a| a.parse().ok()).ok_or(Refusal::NotDialable)?;
    let id = doc.identity();
    let dom = bound(domain::REC_ADDR, genesis);
    if id.prefix() != Prefix::Faithful || !verify(&doc.key, &dom, &o.signed.body, o.signed.scheme, &o.signed.signature) {
        return Err(Refusal::Signature);
    }
    Ok(Checked { id, addr, epoch: o.body.epoch })
}

struct Kept {
    rec: Checked,
    seq: u64,
    bytes: Vec<u8>,
}

/// What a meeting point holds.
#[derive(Default)]
pub struct Board {
    nets: Vec<(Identity, u64, Vec<Kept>)>,
    seq: u64,
}

impl Board {
    /// An empty board.
    #[must_use]
    pub const fn new() -> Self {
        Self { nets: Vec::new(), seq: 0 }
    }

    /// A visitor from `from` leaves `record` for the network of `genesis`.
    ///
    /// # Errors
    /// The [`Refusal`]; nothing is kept then.
    pub fn visit(&mut self, genesis: &Identity, from: IpAddr, record: &[u8], verify: &mut impl Verify) -> Result<(), Refusal> {
        let rec = check(genesis, record, verify)?;
        if rec.addr.ip().to_canonical() != from.to_canonical() {
            return Err(Refusal::OtherAddress);
        }
        self.seq += 1;
        let seq = self.seq;
        let Some(kept) = self.network(genesis, seq) else {
            return Ok(());
        };
        if kept.iter().any(|k| k.rec.id == rec.id && k.rec.epoch > rec.epoch) {
            return Ok(());
        }
        kept.retain(|k| k.rec.id != rec.id);
        if kept.iter().filter(|k| k.rec.addr.ip() == rec.addr.ip()).count() >= PER_HOST {
            // The oldest record of this address makes room.
            if let Some(at) = kept.iter().position(|k| k.rec.addr.ip() == rec.addr.ip()) {
                kept.remove(at);
            }
        }
        if kept.len() >= PER_NETWORK {
            kept.remove(0);
        }
        kept.push(Kept { rec, seq, bytes: record.to_vec() });
        Ok(())
    }

    /// The records kept of a network, newest first, at most [`MEET_MAX`].
    #[must_use]
    pub fn answer(&self, genesis: &Identity) -> Vec<Vec<u8>> {
        let Some((_, _, kept)) = self.nets.iter().find(|(g, _, _)| g == genesis) else {
            return Vec::new();
        };
        let mut newest: Vec<&Kept> = kept.iter().collect();
        newest.sort_unstable_by_key(|k| core::cmp::Reverse(k.seq));
        newest.into_iter().take(MEET_MAX).map(|k| k.bytes.clone()).collect()
    }

    /// How many records it keeps in all.
    #[must_use]
    pub fn len(&self) -> usize {
        self.nets.iter().map(|(_, _, k)| k.len()).sum()
    }

    /// Whether it keeps none.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }

    /// The records of a network, made room for when new; `None` never happens.
    fn network(&mut self, genesis: &Identity, seq: u64) -> Option<&mut Vec<Kept>> {
        if !self.nets.iter().any(|(g, _, _)| g == genesis) {
            if self.nets.len() >= NETWORKS
                && let Some(old) = self.nets.iter().enumerate().min_by_key(|(_, n)| n.1).map(|(i, _)| i)
            {
                self.nets.remove(old);
            }
            self.nets.push((*genesis, seq, Vec::new()));
        }
        let net = self.nets.iter_mut().find(|(g, _, _)| g == genesis)?;
        net.1 = seq;
        Some(&mut net.2)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use n333_crypto::{SecretKey, Seed, hash_parts};
    use n333_msg::seal;
    use n333_wire::{Inception, encode};

    fn fake(key: &PublicKey, dom: &[u8], body: &[u8]) -> alloc::vec::Vec<u8> {
        hash_parts(b"test.sign", &[&key.0, dom, body]).to_vec()
    }

    fn verify(key: &PublicKey, dom: &[u8], body: &[u8], _: u8, sig: &[u8]) -> bool {
        fake(key, dom, body) == sig
    }

    /// A faithful identity document (ground like a vanity identity: the nonce moves
    /// until the hash starts with 333).
    fn doc(k: u8) -> (Inception, PublicKey) {
        let key = SecretKey::derive(&Seed::from_bytes([k; 32]), 0).public();
        let mut inc = Inception { created: 1, height: 5, key, anchor: [k; 32], next: [0; 32], recovery: None, bridges: None, after: None, nonce: 0 };
        while inc.identity().prefix() != Prefix::Faithful {
            inc.nonce += 1;
        }
        (inc, key)
    }

    fn record(genesis: &Identity, k: u8, addr: &str) -> alloc::vec::Vec<u8> {
        let (inc, key) = doc(k);
        let a = Address { rule: 1, epoch: 3, inception: inc.to_bytes().to_vec(), addr: Some(addr.into()), key: None, only: false, offers: Vec::new() };
        encode(&seal(&a, |b| (1, fake(&key, &bound(domain::REC_ADDR, genesis), b))))
    }

    #[test]
    fn keeps_only_records_signed_on_the_network_from_their_own_address() {
        let (g, other) = (Identity([1; 32]), Identity([2; 32]));
        let mut board = Board::new();
        let from: IpAddr = "10.0.0.5".parse().unwrap();
        let mut v = verify;
        assert_eq!(board.visit(&g, from, &record(&g, 1, "10.0.0.5:3333"), &mut v), Ok(()));
        assert_eq!(board.visit(&g, from, &record(&g, 2, "10.0.0.6:3333"), &mut v), Err(Refusal::OtherAddress));
        assert_eq!(board.visit(&g, from, &record(&other, 3, "10.0.0.5:3334"), &mut v), Err(Refusal::Signature));
        let mut forged = record(&g, 4, "10.0.0.5:3335");
        let last = forged.len() - 1;
        forged[last] ^= 1;
        assert_eq!(board.visit(&g, from, &forged, &mut v), Err(Refusal::Signature));
        assert_eq!(board.answer(&g).len(), 1);
        assert!(board.answer(&other).is_empty());
        // One address keeps at most PER_HOST records.
        for k in 5..10 {
            board.visit(&g, from, &record(&g, k, &alloc::format!("10.0.0.5:{}", 4000 + u16::from(k))), &mut v).unwrap();
        }
        assert_eq!(board.answer(&g).len(), PER_HOST);
    }
}
