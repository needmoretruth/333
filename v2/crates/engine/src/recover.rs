//! Recoveries and retirements: the backup moving an identity to a new key
//! generation, or ending it for good (spec/stable.md 12.5).
//!
//! The backup's recovery bridges (one per family of
//! `n333_crypto::BRIDGE_FAMILIES`, committed to by the document) sign the
//! record's claim with leaf `k` for generation `k`,
//! or the retirement leaf; the new key signs the whole record. A node takes it
//! only with the signature of every recovery bridge, before a switch and after
//! it alike: no break of one family moves an identity.

use crate::accept::Outcome;
use crate::engine::Engine;
use crate::journal::{Journal, Log};
use crate::local::Local;
use crate::platform::Platform;
use crate::rotate::Turn;
use alloc::vec::Vec;
use n333_crypto::bridge::{RETIRE_LEAF, sign_all};
use n333_crypto::{BRIDGE_FAMILIES, Backup, Digest, SecretKey, Suite, domain, sign};
use n333_msg::{Item, Moved, Proof, Recovery, bound, in_order, item_id, listed, open_canonical, open_signed, proofs, proofs_of, seal_proofs};
use n333_wire::{Identity, Inception, Kind, Prefix, Signed, encode};

/// A recovery record and, for a move, the identity's new local half and the
/// checkpoints of its first chain to store under [`Local::chain_key`].
pub type Made = (Vec<u8>, Option<(Local, Vec<u8>)>);

/// What a recovery is made of besides the backup.
#[derive(Clone, Copy, Debug)]
pub struct Order<'a> {
    /// The identity's document.
    pub inception: &'a Inception,
    /// The commitments to its recovery bridges (`Engine::pledges`).
    pub recovery: &'a [Digest; 2],
    /// The generation to move to (one more than the network holds), or
    /// `None` to retire.
    pub generation: Option<u8>,
    /// The suite the network runs on in `epoch`.
    pub suite: Suite,
    /// The epoch it is made in.
    pub epoch: u64,
    /// The network's genesis.
    pub genesis: &'a Identity,
    /// The rule number to write.
    pub rule: u16,
}

/// Makes the record `333-nano rotate` (a generation) or `retire` (none) sends.
/// `None` when the backup's recovery bridges are not the ones `order` names,
/// or the generation is out of range (1 to 30).
///
/// The same backup and generation make the same claim on any machine and in
/// any epoch, for every node of the identity: a leaf of the recovery bridges
/// never signs two messages.
#[must_use]
pub fn recovery_record(backup: &Backup, order: &Order<'_>) -> Option<Made> {
    recovery_with(backup, order, &mut deterministic)
}

/// A signer of key proofs: the key, the bound domain and the body, to the
/// scheme number and the signature.
pub type KeySign<'a> = &'a mut dyn FnMut(&SecretKey, &[u8], &[u8]) -> Option<(u8, Vec<u8>)>;

/// Signs deterministically (FIPS 205's deterministic variant takes PK.seed as
/// its randomness), so a record made again is the same record.
pub(crate) fn deterministic(key: &SecretKey, dom: &[u8], body: &[u8]) -> Option<(u8, Vec<u8>)> {
    let randomness = *key.public().0.first_chunk::<32>()?;
    Some((key.scheme().number(), sign(key, dom, body, randomness).ok()?.0.into_vec()))
}

/// [`recovery_record`] with the new key's proof made by `key_sign` (a
/// simulation's stand-in signer).
#[must_use]
pub fn recovery_with(backup: &Backup, order: &Order<'_>, key_sign: KeySign<'_>) -> Option<Made> {
    let roots = backup.recovery_roots();
    if roots.commitments() != *order.recovery {
        return None;
    }
    let (generation, local) = match order.generation {
        Some(k) if (1..RETIRE_LEAF).contains(&u32::from(k)) => {
            let seed = backup.recovery_seed(k, order.suite);
            (k, Some(Local::recovered(seed, backup.roots_after(k), *order.inception, order.suite, order.epoch)?))
        }
        Some(_) => return None,
        None => (0, None),
    };
    let to = match &local {
        Some((l, anchor, _)) => {
            let bridges = listed(&l.roots()?.commitments());
            Some(Moved { suite: order.suite.number(), key: l.public().0.to_vec(), anchor: anchor.to_vec(), bridges })
        }
        None => None,
    };
    let body = Recovery { rule: order.rule, inception: order.inception.to_bytes().to_vec(), generation, epoch: order.epoch, to };
    let dom = bound(domain::REC_RECOVER, order.genesis);
    let mut all = proofs(sign_all(&roots, &BRIDGE_FAMILIES, body.leaf(), &dom, &body.claim())?);
    if let Some((l, _, _)) = &local {
        all.push(key_proof(l, &bound(domain::REC_RECOVER_KEY, order.genesis), &encode(&body), key_sign)?);
    }
    Some((encode(&seal_proofs(&body, &all)), local.map(|(l, _, marks)| (l, marks))))
}

/// The new key's signature over a record's body.
pub(crate) fn key_proof(local: &Local, dom: &[u8], body: &[u8], key_sign: KeySign<'_>) -> Option<Proof> {
    let (scheme, signature) = key_sign(local.key(), dom, body)?;
    Some(Proof { scheme, public: local.public().0.to_vec(), signature })
}

/// The [`Turn`] a recovery makes, stored at `at` with item id `item`.
fn turn_of(r: &Recovery, inc: &Inception, at: u32, item: u64) -> Option<Turn> {
    let head = match r.to {
        Some(_) => Some(r.head()?),
        None => None,
    };
    let leaf = inc.leaf_at(r.epoch)?;
    Some(Turn {
        epoch: r.epoch,
        head: head.map(|(_, key, anchor)| (key, leaf.batch, anchor)),
        at,
        item,
        key: 0,
        suite: head.map_or(Suite::One, |h| h.0),
        generation: r.generation,
        bridges: r.to.as_ref().map_or([[0; 32]; 2], |m| in_order(&m.bridges)),
    })
}

impl<J: Journal, P: Platform> Engine<J, P> {
    /// Takes a recovery or retirement.
    pub(crate) fn take_recovery(&mut self, bytes: &[u8]) -> Outcome {
        let Ok(o) = open_canonical::<Recovery>(bytes) else {
            return Outcome::Refused("malformed recovery");
        };
        let (r, signed) = (&o.body, &o.signed);
        let Some(inc) = r.document() else {
            return Outcome::Refused("malformed identity document");
        };
        let id = inc.identity();
        // A document a crossing made after a recovery starts at that
        // generation: its leaf signed already, so a move goes past it.
        let leaf = r.to.is_none() || ((1..RETIRE_LEAF).contains(&u32::from(r.generation)) && r.generation > inc.generation());
        if !leaf || !self.rule_known(r.rule) || r.epoch > self.epoch + 1 || id.prefix() != Prefix::Faithful || inc.created < self.floor() {
            return Outcome::Refused("recovery fails its checks");
        }
        if let Err(o) = self.admit_document(&id, &inc) {
            return o;
        }
        let item = item_id(Kind::Recovery.number(), bytes);
        let Some(turn) = turn_of(r, &inc, 0, item).filter(|t| t.head.is_none() || t.suite == self.suite_at(r.epoch)) else {
            return Outcome::Refused("recovery fails its checks");
        };
        if let Some(t) = self.turns.get(&id) {
            if turn.rank() <= t.rank() {
                return Outcome::Known;
            }
        } else if self.watch.find(&id).is_none() {
            // Its address (which carries the sample key) comes first.
            return Outcome::Pending;
        }
        if self.genesis.is_none() {
            return Outcome::Pending;
        }
        if !self.recovery_signed(&inc, r, signed) {
            return Outcome::Refused("recovery signature");
        }
        self.take_turn(id, turn, bytes)
    }

    /// Whether every recovery bridge `inc` committed to signed `r`'s claim, and
    /// for a move its new key the whole record.
    fn recovery_signed(&mut self, inc: &Inception, r: &Recovery, signed: &Signed) -> bool {
        let (Some(pledges), Some(proofs)) = (self.pledges(inc), proofs_of(signed)) else {
            return false;
        };
        let key = r.head().map(|(suite, key, _)| (key, suite));
        let key = key.as_ref().map(|(k, s)| (k, *s, domain::REC_RECOVER_KEY, &signed.body[..]));
        if r.to.is_some() && key.is_none() {
            return false;
        }
        self.proven(&pledges.recovery, r.leaf(), domain::REC_RECOVER, &r.claim(), &proofs, key)
    }

    /// The waiting recoveries of `id` whose recovery bridges signed them:
    /// each item, the bridges and the key it names.
    pub(crate) fn pending_recoveries(&mut self, id: &Identity) -> Vec<(Item, [Digest; 2], (n333_crypto::PublicKey, Suite))> {
        let kind = Kind::Recovery.number();
        let waiting: Vec<Item> = self.pending.iter().filter(|i| i.kind == kind).cloned().collect();
        let mut out = Vec::new();
        for item in waiting {
            let Some((o, inc)) = open_signed::<Recovery>(&item.bytes).ok().and_then(|o| Some((o.clone(), o.body.document()?))) else {
                continue;
            };
            let Some(to) = o.body.to.as_ref().filter(|_| inc.identity() == *id) else {
                continue;
            };
            let Some((suite, key, _)) = o.body.head() else {
                continue;
            };
            if self.recovery_signed(&inc, &o.body, &o.signed) {
                out.push((item, in_order(&to.bridges), (key, suite)));
            }
        }
        out
    }

    /// The newest recovery kept of each identity (each was checked when it
    /// was taken, so not again).
    pub(crate) fn load_recoveries(&mut self) {
        for at in self.journal.positions(Log::Rotation) {
            let Some(b) = self.journal.read(Log::Rotation, at) else {
                continue;
            };
            let Some((r, inc)) = open_signed::<Recovery>(&b).ok().and_then(|o| Some((o.body.clone(), o.body.document()?))) else {
                continue;
            };
            let (id, item) = (inc.identity(), item_id(Kind::Recovery.number(), &b));
            let Some(t) = turn_of(&r, &inc, at, item) else {
                continue;
            };
            if self.turns.get(&id).is_none_or(|held| t.rank() > held.rank()) {
                self.hold_turn(id, t);
            }
        }
    }
}
