//! Making crossings (spec/stable.md 12.4): from a switch's epoch each local
//! identity signs one with all its bridges and goes on under a new name in the
//! new suite; before a switch an identity of document version 1 moves to a
//! document with bridges, signed by its key, or by its backup's recovery key
//! to one the backup alone makes ([`move_record`]).
//!
//! The new document is made from the identity's roots and old document alone,
//! so every machine of the identity, early or late, signs the same claim. It
//! is stored under the old name, and a restart opens the identity under it.

use crate::accept::Outcome;
use crate::command::Event;
use crate::engine::Engine;
use crate::journal::Journal;
use crate::local::Local;
use crate::making::next_move;
use crate::platform::Platform;
use crate::recover::{KeySign, deterministic, key_proof};
use alloc::vec::Vec;
use n333_crypto::bridge::sign_all;
use n333_crypto::{BRIDGE_FAMILIES, Backup, SecretKey, Suite, domain};
use n333_msg::{Crossing, Item, Proof, bound, open_canonical, proofs, seal_proofs};
use n333_wire::{Identity, Inception, Kind, encode};

/// The storage key of the document a local identity's crossing made.
pub(crate) fn crossed_key(id: &Identity) -> alloc::string::String {
    alloc::format!("crossed-{id}")
}

/// A crossing's record, the identity it goes on as and the checkpoints of
/// its first chain.
type Parts = (Vec<u8>, Local, Vec<u8>);

/// What a crossing is made of besides the identity.
#[derive(Clone, Copy, Debug)]
pub struct Move<'a> {
    /// The suite it crosses to (a document of version 1 stays in the one it
    /// runs on).
    pub suite: Suite,
    /// The epoch the new name runs from: the switch's.
    pub epoch: u64,
    /// The key generation the identity is at (`Engine::generation`).
    pub generation: u8,
    /// The network.
    pub network: &'a Identity,
    /// The rule number to write.
    pub rule: u16,
    /// The nonce of the new document, when a search found one ahead that
    /// keeps the name's mark (spec/stable.md 4.4); else the first that makes
    /// a name the network takes.
    pub nonce: Option<u64>,
}

/// The crossing `local` signs: the record, the new local half and the
/// checkpoints of its first chain (stored under `Local::chain_key(id, 0)`).
/// Deterministic: the same identity crosses the same way on any machine.
#[must_use]
pub fn crossing_record(local: &Local, to: &Move<'_>) -> Option<(Vec<u8>, Local, Vec<u8>)> {
    crossing_with(local, to, &mut deterministic)
}

/// [`crossing_record`] with the keys' proofs made by `key_sign`.
#[must_use]
pub fn crossing_with(local: &Local, to: &Move<'_>, key_sign: KeySign<'_>) -> Option<(Vec<u8>, Local, Vec<u8>)> {
    let v1 = local.inception.version() == 1;
    let (next, marks) = if v1 { local.upgraded(to.epoch, to.nonce)? } else { local.cross(to.suite, to.epoch, to.generation, to.nonce)? };
    let body = Crossing { rule: to.rule, inception: local.inception.to_bytes().to_vec(), epoch: to.epoch, to: next.inception.to_bytes().to_vec() };
    let claim = bound(domain::REC_CROSS, to.network);
    let mut all = if v1 {
        alloc::vec![key_proof(local, &claim, &body.claim(), key_sign)?]
    } else {
        proofs(sign_all(local.roots()?, &BRIDGE_FAMILIES, 0, &claim, &body.claim())?)
    };
    all.push(key_proof(&next, &bound(domain::REC_CROSS_KEY, to.network), &encode(&body), key_sign)?);
    Some((encode(&seal_proofs(&body, &all)), next, marks))
}

/// The move by the backup of `old`, a document of version 1, to the document
/// [`Local::moved`] makes (spec/stable.md 12.4): `key`, the key `old`'s `next`
/// commits to, signs the claim, and the new key the whole record. Taken
/// before a switch, above a move its node key signed. `to.generation` is not
/// read: the new document is of generation 1. Returns the record, the new
/// local half and its first chain's checkpoints (stored under
/// `Local::chain_key(id, 0)`); `None` when `key` is not the one `old` commits
/// to.
#[must_use]
pub fn move_record(key: &SecretKey, backup: &Backup, old: &Inception, to: &Move<'_>) -> Option<(Vec<u8>, Local, Vec<u8>)> {
    move_with(key, backup, old, to, &mut deterministic)
}

/// [`move_record`] with the keys' proofs made by `key_sign`.
#[must_use]
pub fn move_with(key: &SecretKey, backup: &Backup, old: &Inception, to: &Move<'_>, key_sign: KeySign<'_>) -> Option<(Vec<u8>, Local, Vec<u8>)> {
    if old.version() != 1 || key.public().commitment() != old.next {
        return None;
    }
    let (next, marks) = Local::moved(backup, old, to.suite, to.epoch, to.nonce)?;
    let body = Crossing { rule: to.rule, inception: old.to_bytes().to_vec(), epoch: to.epoch, to: next.inception.to_bytes().to_vec() };
    let (scheme, signature) = key_sign(key, &bound(domain::REC_CROSS_RECOVERY, to.network), &body.claim())?;
    let mut all = alloc::vec![Proof { scheme, public: key.public().0.to_vec(), signature }];
    all.push(key_proof(&next, &bound(domain::REC_CROSS_KEY, to.network), &encode(&body), key_sign)?);
    Some((encode(&seal_proofs(&body, &all)), next, marks))
}

impl<J: Journal, P: Platform> Engine<J, P> {
    /// The documents the crossings of local identity `id` made, oldest first:
    /// what an identity file's document goes on as (a restart, `333-nano
    /// rotate`, an archive that signs as the node's identity).
    #[must_use]
    pub fn crossed_documents(&self, id: &Identity) -> Vec<Inception> {
        let mut out: Vec<Inception> = Vec::new();
        let mut at = *id;
        // One upgrade and one crossing a switch: the walk is short.
        while out.len() < 16 {
            let Some(next) = self.journal.get(&crossed_key(&at)).and_then(|b| Inception::from_bytes(&b)) else {
                break;
            };
            at = next.identity();
            out.push(next);
        }
        out
    }

    /// The newest document of a local identity whose file holds `inc`.
    #[must_use]
    pub fn newest_document(&self, inc: &Inception) -> Inception {
        self.crossed_documents(&inc.identity()).last().copied().unwrap_or(*inc)
    }

    /// `local` under the documents its crossings made (a restart).
    pub(crate) fn reopen_crossed(&self, mut local: Local) -> Local {
        for doc in self.crossed_documents(&local.id) {
            // A move made where the keys are now leaves this copy of them silent.
            local = local.follow(doc);
        }
        local
    }

    /// On a build that names a switch, each live local identity of document
    /// version 1 moves to one with bridges before the switch's epoch, and from
    /// a switch's epoch each one not on its suite crosses with all the bridges
    /// the network holds for it. It goes on
    /// under the new name even when the record comes too late for others to
    /// take: they know it as a new name then. A crossing made ahead is taken
    /// as it is; with [`crate::Config::apart`] none is made here, so the loop
    /// never stops for one ([`Self::next_job`]).
    pub(crate) fn cross_own(&mut self, epoch: u64) {
        let (Some(network), Some(switch)) = (self.genesis.filter(|_| self.cfg.cross_here), self.cfg.switch) else {
            return;
        };
        for i in 0..self.locals.len() {
            let Some(l) = self.locals.get(i).filter(|_| self.live(i)) else {
                continue;
            };
            let Some((suite, at)) = next_move(&l.inception, l.suite(), switch, epoch).filter(|(_, at)| *at <= epoch) else {
                continue;
            };
            let v1 = l.inception.version() == 1;
            if !v1 && self.bridges_now(&l.id, &l.inception) != l.bridge_commitments() {
                continue;
            }
            let generation = self.generation(&l.id);
            // The nonce a search found ahead keeps the name's mark (4.4).
            let Some((at, nonce)) = self.nonce_for(&l.id, v1, at) else {
                continue;
            };
            let Some(((bytes, next, marks), address)) = self.crossing_of(i, (suite, at), generation, nonce, &network) else {
                continue;
            };
            let Some(l) = self.locals.get(i) else {
                continue;
            };
            let old = l.id;
            let new = (next.id, next.suite().number());
            // An identity first heard of after the switch (made in the old
            // suite by a build that did not know it) was never watched under
            // its old name, so taking its crossing says nothing: say it here,
            // as the node's own log is where its user learns the new name.
            if !matches!(self.take(&Item { kind: Kind::Crossing.number(), bytes }), Outcome::Stored) {
                self.log(Event::Crossed { identity: old, to: new.0, suite: new.1 });
            }
            self.platform.step("own crossing taken");
            self.journal.put(&Local::chain_key(&next.id, 0), &marks);
            self.journal.put(&crossed_key(&old), &next.inception.to_bytes());
            self.platform.step("own crossing saved");
            self.rename_local(i, next);
            self.platform.step("renamed");
            // Signed ahead: the address record refresh finds it stated.
            if let Some(bytes) = address {
                self.take(&Item { kind: Kind::Address.number(), bytes });
            }
        }
    }

    /// The crossing of local identity `i` to (suite, epoch) `to`: the one made
    /// ahead when it still fits, with the new name's first address record;
    /// else, without [`crate::Config::apart`], one made here. `None` when one
    /// could not be made ahead (nor is here), or is still to be.
    fn crossing_of(&mut self, i: usize, to: (Suite, u64), generation: u8, nonce: Option<u64>, network: &Identity) -> Option<(Parts, Option<Vec<u8>>)> {
        let l = self.locals.get(i)?;
        let ready = match self.made.remove(&l.id) {
            // It could not be made ahead: nor here.
            Some(None) => {
                self.made.insert(l.id, None);
                return None;
            }
            Some(Some(r)) => Some(r).filter(|r| r.fits(l, to.0, to.1, generation, nonce)),
            None => None,
        };
        match ready {
            Some(mut r) => {
                let address = r.address();
                Some((r.parts(), address))
            }
            None if self.cfg.apart => None,
            None => {
                let to = Move { suite: to.0, epoch: to.1, generation, network, rule: self.cfg.rule, nonce };
                let platform = &mut self.platform;
                Some((crossing_with(l, &to, &mut |k, d, b| Some(platform.sign(k, d, b)))?, None))
            }
        }
    }

    /// A crossing of a local identity made elsewhere (a board's, by the
    /// computer that made it): takes `record` and goes on as `next`, the
    /// identity whose document it carries, as [`Self::cross_own`] does with
    /// its own. `false` when no local identity is `next`'s ancestor or the
    /// record does not carry `next`'s document.
    pub fn go_on_as(&mut self, record: Vec<u8>, next: Local) -> bool {
        let carries = open_canonical::<Crossing>(&record).is_ok_and(|o| o.body.to.as_slice() == next.inception.to_bytes().as_ref());
        let Some((old, i)) = next.inception.ancestor().and_then(|old| Some((old, *self.local_ids.get(&old)?))) else {
            return false;
        };
        if !carries {
            return false;
        }
        self.take(&Item { kind: Kind::Crossing.number(), bytes: record });
        self.journal.put(&crossed_key(&old), &next.inception.to_bytes());
        self.rename_local(i, next);
        true
    }

    /// Local identity `i` goes on as `next`.
    pub(crate) fn rename_local(&mut self, i: usize, next: Local) {
        let new = next.id;
        let Some(slot) = self.locals.get_mut(i) else {
            return;
        };
        let old = core::mem::replace(slot, next).id;
        self.local_ids.remove(&old);
        self.local_ids.insert(new, i);
        self.own_addr.remove(&old);
        self.own_key.remove(&old);
        self.dht.table.remove(&new);
        self.recenter();
        self.refresh_kin();
    }
}
