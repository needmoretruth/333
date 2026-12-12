//! Making crossings (spec/stable.md 12.4): from a switch's epoch each local
//! identity signs one with all its bridges and goes on under a new name in the
//! new suite; before a switch an identity of document version 1 moves to a
//! document with bridges, signed by its key, or by its backup's recovery key
//! to one the backup alone makes ([`move_record`]).
//!
//! The new document is made from the identity's roots and old document alone,
//! so every machine of the identity, early or late, signs the same claim. It
//! is stored under the old name, and a restart opens the identity under it.

use crate::engine::Engine;
use crate::journal::Journal;
use crate::local::Local;
use crate::platform::Platform;
use crate::recover::{KeySign, deterministic, key_proof};
use alloc::vec::Vec;
use n333_crypto::bridge::{Roots, sign_all};
use n333_crypto::{BRIDGE_FAMILIES, Backup, SecretKey, Suite, domain};
use n333_msg::{Crossing, Item, Proof, bound, open_canonical, proofs, seal_proofs};
use n333_wire::{Identity, Inception, Kind, encode};

/// The storage key of the document a local identity's crossing made.
fn crossed_key(id: &Identity) -> alloc::string::String {
    alloc::format!("crossed-{id}")
}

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
            let Some(next) = local.reopen(doc) else {
                break;
            };
            local = next;
        }
        local
    }

    /// On a build that names a switch, each live local identity of document
    /// version 1 moves to one with bridges before the switch's epoch, and from
    /// a switch's epoch each one not on its suite crosses with all the bridges
    /// the network holds for it. It goes on
    /// under the new name even when the record comes too late for others to
    /// take: they know it as a new name then.
    pub(crate) fn cross_own(&mut self, epoch: u64) {
        let Some(network) = self.genesis.filter(|_| self.cfg.cross_here) else {
            return;
        };
        for i in 0..self.locals.len() {
            let Some(l) = self.locals.get(i).filter(|_| self.live(i)) else {
                continue;
            };
            let upgrade = l.inception.version() == 1 && self.cfg.switch.is_some_and(|s| epoch < s.epoch);
            let to = match self.cfg.switch.filter(|s| epoch >= s.epoch && l.suite() != s.suite) {
                _ if upgrade => (l.suite(), epoch),
                Some(s) if self.bridges_now(&l.id, &l.inception) == l.roots().map(Roots::commitments) => (s.suite, s.epoch),
                _ => continue,
            };
            let generation = self.generation(&l.id);
            // The nonce a search found ahead keeps the name's mark (4.4).
            let Some((epoch, nonce)) = self.nonce_for(&l.id, upgrade, to.1) else {
                continue;
            };
            let Self { locals, platform, cfg, .. } = self;
            let Some(l) = locals.get(i) else {
                continue;
            };
            let to = Move { suite: to.0, epoch, generation, network: &network, rule: cfg.rule, nonce };
            let Some((bytes, next, marks)) = crossing_with(l, &to, &mut |k, d, b| Some(platform.sign(k, d, b))) else {
                continue;
            };
            let old = l.id;
            self.take(&Item { kind: Kind::Crossing.number(), bytes });
            self.journal.put(&Local::chain_key(&next.id, 0), &marks);
            self.journal.put(&crossed_key(&old), &next.inception.to_bytes());
            self.rename_local(i, next);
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
    fn rename_local(&mut self, i: usize, next: Local) {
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
