//! Making crossings: on the switch day every local identity signs one with all
//! its bridges and moves to the new suite (spec/stable.md 12.3).
//!
//! The record is made from the identity's roots alone, so every node of it,
//! early or late, signs the same claim, and a restart walks the crossings again
//! from the roots kept beside the seed.

use crate::accept::Outcome;
use crate::engine::Engine;
use crate::journal::Journal;
use crate::local::Local;
use crate::platform::Platform;
use crate::recover::{KeySign, deterministic, key_proof};
use alloc::vec::Vec;
use n333_crypto::bridge::sign_all;
use n333_crypto::{BRIDGE_FAMILIES, Suite, domain};
use n333_msg::{Crossing, Item, Next, bound, listed, proofs, seal_proofs};
use n333_wire::{Identity, Kind, encode};

/// The storage key of the suites a local identity crossed to, two bytes
/// each: a restart walks them again from the identity's roots.
fn hops_key(id: &Identity) -> alloc::string::String {
    alloc::format!("hops-{id}")
}

/// The crossing `local` signs with all its bridges to `suite` in `epoch` for
/// the network of `genesis`: the record, the new local half and the
/// checkpoints of its chain (stored under [`Local::chain_key`]).
/// Deterministic: the same identity crosses the same way on any machine.
#[must_use]
pub fn crossing_record(local: &Local, suite: Suite, epoch: u64, genesis: &Identity, rule: u16) -> Option<(Vec<u8>, Local, Vec<u8>)> {
    crossing_with(local, suite, epoch, genesis, rule, &mut deterministic)
}

/// [`crossing_record`] with the new key's proof made by `key_sign`.
#[must_use]
pub fn crossing_with(local: &Local, suite: Suite, epoch: u64, genesis: &Identity, rule: u16, key_sign: KeySign<'_>) -> Option<(Vec<u8>, Local, Vec<u8>)> {
    let roots = local.roots()?;
    let (next, anchor, marks) = local.cross(suite, epoch)?;
    let to = Next { suite: suite.number(), key: next.public().0.to_vec(), anchor: anchor.to_vec(), bridges: listed(&next.roots()?.commitments()) };
    let body = Crossing { rule, inception: local.inception.to_bytes().to_vec(), epoch, to };
    let mut all = proofs(sign_all(roots, &BRIDGE_FAMILIES, 0, &bound(domain::REC_CROSS, genesis), &body.claim())?);
    all.push(key_proof(&next, &bound(domain::REC_CROSS_KEY, genesis), &encode(&body), key_sign)?);
    Some((encode(&seal_proofs(&body, &all)), next, marks))
}

impl<J: Journal, P: Platform> Engine<J, P> {
    /// `local` as it is after the crossings this node made of it (a restart).
    /// Crossings made from other roots (before a recovery) are forgotten.
    pub(crate) fn reopen_crossed(&mut self, local: Local) -> Local {
        let Some(hops) = self.journal.get(&hops_key(&local.id)).filter(|h| !h.is_empty()) else {
            return local;
        };
        let mut now = None::<Local>;
        for hop in hops.chunks_exact(2) {
            let next = hop.try_into().ok().map(u16::from_be_bytes).and_then(Suite::from_number).and_then(|s| now.as_ref().unwrap_or(&local).crossed(s));
            now = next;
            if now.is_none() {
                break;
            }
        }
        let key = self.turns.get(&local.id).and_then(|t| t.head).map(|h| h.0);
        match now {
            Some(next) if key == Some(*next.public()) => next,
            _ => {
                self.journal.put(&hops_key(&local.id), &[]);
                local
            }
        }
    }

    /// From the first epoch of a switch each local identity not on the new
    /// suite crosses with all the bridges the network holds for it.
    pub(crate) fn cross_own(&mut self, epoch: u64) {
        let (Some(s), Some(genesis)) = (self.cfg.switch.filter(|s| epoch >= s.epoch), self.genesis) else {
            return;
        };
        for i in 0..self.locals.len() {
            let Some(l) = self.locals.get(i).filter(|l| l.suite() != s.suite && l.roots().is_some() && self.watch.find(&l.id).is_some()) else {
                continue;
            };
            if !self.live(i) || self.bridges_now(&l.id, &l.inception) != l.roots().map(n333_crypto::bridge::Roots::commitments) {
                continue;
            }
            // Signed for the switch's epoch, whenever the node gets to it: a
            // bridge signs once, so every node of the identity, early or late,
            // signs the same bytes.
            let Self { locals, platform, cfg, .. } = self;
            let Some(l) = locals.get(i) else {
                continue;
            };
            let made = crossing_with(l, s.suite, s.epoch, &genesis, cfg.rule, &mut |k, d, b| Some(platform.sign(k, d, b)));
            let Some((bytes, next, marks)) = made else {
                continue;
            };
            let (id, batch) = (next.id, next.inception.leaf_at(s.epoch).map(|a| a.batch));
            let stored = self.take(&Item { kind: Kind::Crossing.number(), bytes }) == Outcome::Stored;
            // Another node of the identity may have crossed first: its record is this one.
            let held = self.turns.get(&id).and_then(|t| t.head).is_some_and(|h| h.0 == *next.public());
            if !stored && !held {
                continue;
            }
            if let Some(batch) = batch {
                self.journal.put(&Local::chain_key(&id, batch), &marks);
            }
            let mut hops = self.journal.get(&hops_key(&id)).unwrap_or_default();
            hops.extend_from_slice(&s.suite.number().to_be_bytes());
            self.journal.put(&hops_key(&id), &hops);
            if let Some(slot) = self.locals.get_mut(i) {
                *slot = next;
            }
        }
    }
}
