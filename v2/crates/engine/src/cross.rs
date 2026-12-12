//! Taking crossings: how a node learns that an identity left a suite without
//! changing its name (spec/stable.md 12.4).
//!
//! An identity holds a one-time bridge in each family of
//! `n333_crypto::BRIDGE_FAMILIES`: its document's (or the pinned genesis's),
//! or those its newest recovery or crossing named. On the switch day it signs
//! one crossing with all of them; a node takes it only with every signature,
//! so a break of one family, the one left or one of the bridges', forges
//! none. The crossing names the next bridges, so the move repeats.

use crate::accept::Outcome;
use crate::engine::Engine;
use crate::journal::{Journal, Log};
use crate::platform::Platform;
use crate::rotate::Turn;
use alloc::vec::Vec;
use n333_crypto::bridge::{commitment, family_of};
use n333_crypto::{Digest, Suite, domain};
use n333_msg::{Crossing, Item, Proof, in_order, item_id, open_canonical, open_signed, proofs_of};
use n333_wire::{Identity, Inception, Kind, Prefix, Signed};

/// Whether `proofs` carry a bridge of every commitment in `bridges` (their
/// signatures were checked when the record was taken).
fn by_bridges(proofs: &[Proof], bridges: &[Digest; 2]) -> bool {
    crate::pledge::required(bridges).iter().all(|(f, c)| proofs.iter().any(|p| family_of(p.scheme) == Some(*f) && commitment(*f, &p.public) == *c))
}

impl<J: Journal, P: Platform> Engine<J, P> {
    /// The bridges a crossing of `id` must be signed by now: those its newest
    /// turn named, else those of its document. `None` once retired.
    pub(crate) fn bridges_now(&self, id: &Identity, inc: &Inception) -> Option<[Digest; 2]> {
        match self.turns.get(id) {
            Some(Turn { head: None, .. }) => None,
            Some(t) => Some(t.bridges),
            None => self.pledges(inc).map(|p| p.bridges),
        }
    }

    /// The turn a crossing makes of the identity as this node holds it, when
    /// it fits the switch; `Err` with the outcome otherwise.
    fn crossing_turn(&self, c: &Crossing, inc: &Inception, item: u64) -> Result<Turn, Outcome> {
        let fails = Outcome::Refused("crossing fails its checks");
        let s = self.cfg.switch.ok_or(fails)?;
        let id = inc.identity();
        let (suite, key, anchor) = c.to.head().filter(|(suite, _, _)| *suite == s.suite).ok_or(fails)?;
        let fits = self.rule_known(c.rule) && c.epoch == s.epoch && c.epoch <= self.epoch + 1;
        let at = inc.leaf_at(c.epoch).filter(|_| fits && id.prefix() == Prefix::Faithful && inc.created >= self.floor()).ok_or(fails)?;
        let held = self.turns.get(&id);
        if held.is_some_and(|t| t.head.is_none() || t.suite == suite) {
            return Err(Outcome::Known);
        }
        let generation = held.map_or(0, |t| t.generation);
        let bridges = in_order(&c.to.bridges);
        Ok(Turn { epoch: c.epoch, head: Some((key, at.batch, anchor)), at: 0, item, key: 0, suite, kind: Kind::Crossing, generation, bridges })
    }

    /// Whether every bridge `id` holds now signed `c`'s claim and its new key
    /// the whole record.
    fn crossing_signed(&mut self, id: &Identity, inc: &Inception, c: &Crossing, signed: &Signed) -> bool {
        self.bridges_now(id, inc).is_some_and(|b| self.crossing_signed_by(&b, c, signed))
    }

    /// Whether every bridge in `bridges` signed `c`'s claim and its new key
    /// the whole record.
    fn crossing_signed_by(&mut self, bridges: &[Digest; 2], c: &Crossing, signed: &Signed) -> bool {
        let (Some(proofs), Some((suite, key, _))) = (proofs_of(signed), c.to.head()) else {
            return false;
        };
        self.proven(bridges, 0, domain::REC_CROSS, &c.claim(), &proofs, Some((&key, suite, domain::REC_CROSS_KEY, &signed.body)))
    }

    /// Takes a crossing: from its epoch on, the identity signs with the key and
    /// reveals the chain it names, in its suite.
    pub(crate) fn take_crossing(&mut self, bytes: &[u8]) -> Outcome {
        let Ok(o) = open_canonical::<Crossing>(bytes) else {
            return Outcome::Refused("malformed crossing");
        };
        let Some(inc) = o.body.document() else {
            return Outcome::Refused("malformed identity document");
        };
        let id = inc.identity();
        if let Err(o) = self.admit_document(&id, &inc) {
            return o;
        }
        let turn = match self.crossing_turn(&o.body, &inc, item_id(Kind::Crossing.number(), bytes)) {
            Ok(t) => t,
            Err(outcome) => return outcome,
        };
        if let Some(t) = self.turns.get(&id) {
            if turn.rank() <= t.rank() {
                return Outcome::Known;
            }
        } else if self.watch.find(&id).is_none() {
            return Outcome::Pending;
        }
        if self.genesis.is_none() {
            return Outcome::Pending;
        }
        // Signed by other bridges than the identity holds here: by those a
        // recovery or crossing this node has not seen yet names, or forged.
        // It waits; only the record before it makes it count.
        let named = self.bridges_now(&id, &inc).zip(proofs_of(&o.signed)).is_some_and(|(b, p)| by_bridges(&p, &b));
        if !named {
            return Outcome::Pending;
        }
        if !self.crossing_signed(&id, &inc, &o.body, &o.signed) {
            return Outcome::Refused("crossing signature");
        }
        self.take_turn(id, turn, bytes)
    }

    /// The waiting crossings of `id` that fit the switch.
    pub(crate) fn pending_crossings(&self, id: &Identity) -> Vec<(Item, Crossing, Signed)> {
        let kind = Kind::Crossing.number();
        let of_id = |item: &Item| {
            let o = open_signed::<Crossing>(&item.bytes).ok()?;
            (o.body.document()?.identity() == *id).then(|| (item.clone(), o.body, o.signed))
        };
        self.pending.iter().filter(|i| i.kind == kind).filter_map(of_id).collect()
    }

    /// The next of `waiting` signed by `bridges`: its item, and the bridges
    /// and key it names.
    pub(crate) fn crossing_after(
        &mut self,
        bridges: &[Digest; 2],
        waiting: &[(Item, Crossing, Signed)],
    ) -> Option<(Item, [Digest; 2], (n333_crypto::PublicKey, Suite))> {
        for (item, c, signed) in waiting {
            let Some((suite, key, _)) = c.to.head() else {
                continue;
            };
            if self.crossing_signed_by(bridges, c, signed) {
                return Some((item.clone(), in_order(&c.to.bridges), (key, suite)));
            }
        }
        None
    }

    /// The crossings kept, in the order they were taken, after the
    /// recoveries: each one counts when it was signed by the bridges its
    /// identity holds at that point (checked when it was taken, so only the
    /// commitments are compared).
    pub(crate) fn load_crossings(&mut self) {
        for at in self.journal.positions(Log::Crossing) {
            let Some(b) = self.journal.read(Log::Crossing, at) else {
                continue;
            };
            let Some((o, inc)) = open_signed::<Crossing>(&b).ok().and_then(|o| Some((o.clone(), o.body.document()?))) else {
                continue;
            };
            let id = inc.identity();
            let (Some(bridges), Some(proofs)) = (self.bridges_now(&id, &inc), proofs_of(&o.signed)) else {
                continue;
            };
            let Ok(t) = self.crossing_turn(&o.body, &inc, item_id(Kind::Crossing.number(), &b)) else {
                continue;
            };
            if by_bridges(&proofs, &bridges) && self.turns.get(&id).is_none_or(|held| t.rank() > held.rank()) {
                self.hold_turn(id, Turn { at, ..t });
            }
        }
    }
}
