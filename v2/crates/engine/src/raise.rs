//! Leaving a hash family with no release (spec/stable.md 12.4): a proof that
//! the family the network signs and chains in gives two inputs one digest
//! names the switch by itself.
//!
//! Anyone raises the proof; every node checks it with two hashes, keeps it,
//! passes it on to every node it talks to and reconciles at once with one
//! more, so it reaches all of them within minutes and every node started
//! later at its first connection. The switch
//! is [`LEAD`] epochs after the epoch the proof names, not after the moment a
//! node first saw it: every node that holds the proof names the same epoch.
//! Of several proofs the earliest switch wins on every node, so all that hold
//! the same proofs agree whatever order they came in. The suite is the next
//! one whose family has no proof against it; when every suite after the
//! current one has fallen too, nothing changes, as a switch to a fallen
//! family would gain nothing. A release's switch (or a lab's setting) still
//! stands where it is earlier.
//!
//! A false proof fails the check where it lands and is not passed on. A true
//! one raised with an old epoch brings the switch closer, never past what a
//! release names; whoever holds a real collision could forge the family's
//! records anyway, so the sooner the network leaves it the better.

use crate::accept::Outcome;
use crate::command::{ConnId, Event};
use crate::config::Switch;
use crate::engine::Engine;
use crate::journal::Journal;
use crate::platform::Platform;
use alloc::collections::BTreeMap;
use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;
use n333_crypto::{Family, Suite};
use n333_msg::{Collision, Item, Items};
use n333_wire::{Frame, Kind, encode};

/// Epochs from the epoch a collision proof names to the switch it starts
/// (FROZEN, version 1): time for the proof to reach every node and for each
/// to make its identities' crossings ahead, as a release's switch gives
/// (about a day on the main network).
pub const LEAD: u64 = 4;

/// The suites in the order a network leaves them.
const SUITES: [Suite; 2] = [Suite::One, Suite::Two];

/// The families a proof may be held for, one each.
const FAMILIES: [Family; 3] = [Family::Sha2, Family::Sha3, Family::Blake2s];

/// The storage key of the proof held against `family`.
fn key(family: Family) -> String {
    format!("collision-{}", family.number())
}

/// The proofs a store holds, read by key with `get`, each against the family
/// it was kept for.
fn held(get: impl Fn(&str) -> Option<Vec<u8>>) -> Vec<(Family, Collision)> {
    FAMILIES.into_iter().filter_map(|f| Some((f, get(&key(f)).and_then(|b| Collision::from_bytes(&b)).filter(|c| c.check() == Some(f))?))).collect()
}

/// The switch a node goes by with `given` from its release or setting and the
/// proofs its store holds, read by key with `get`: the one the engine settles
/// on as it starts, for a program that makes an identity or a node beside it.
#[must_use]
pub fn stored_switch(given: Option<Switch>, get: impl Fn(&str) -> Option<Vec<u8>>) -> Option<Switch> {
    earlier(given, raised_switch(held(get).iter().map(|(_, c)| c)))
}

/// The switch that proofs `held` name by themselves: to the first suite
/// whose family has no valid proof against it, [`LEAD`] epochs after the
/// earliest epoch named against a suite before it. `None` while the first
/// suite stands, or when every suite has fallen.
#[must_use]
pub fn raised_switch<'a>(held: impl IntoIterator<Item = &'a Collision>) -> Option<Switch> {
    let mut first: BTreeMap<Family, u64> = BTreeMap::new();
    for c in held {
        if let Some(f) = c.check() {
            let e = first.entry(f).or_insert(c.epoch);
            *e = (*e).min(c.epoch);
        }
    }
    let fell = |s: &Suite| first.get(&s.family()).copied();
    let at = SUITES.iter().position(|s| fell(s).is_none())?;
    let from = SUITES.get(..at)?.iter().filter_map(fell).min()?;
    Some(Switch { epoch: from.saturating_add(LEAD), suite: *SUITES.get(at)? })
}

/// The earlier of two switches.
fn earlier(a: Option<Switch>, b: Option<Switch>) -> Option<Switch> {
    match (a, b) {
        (Some(a), Some(b)) => Some(if b.epoch < a.epoch { b } else { a }),
        (a, b) => a.or(b),
    }
}

impl<J: Journal, P: Platform> Engine<J, P> {
    /// The switch this node goes by: its release's (or its setting's), or the
    /// one collision proofs name, whichever comes first.
    #[must_use]
    pub const fn switch(&self) -> Option<Switch> {
        self.cfg.switch
    }

    /// Raises a proof that `a` and `b` collide in `family`, named in this
    /// epoch, as if it came from the network: whether it holds (taken now, or
    /// one as early held already).
    pub fn raise_collision(&mut self, family: Family, a: &[u8], b: &[u8]) -> bool {
        let Some(c) = Collision::of(family, self.epoch, a, b) else {
            return false;
        };
        let outcome = self.take(&Item { kind: Kind::Collision.number(), bytes: encode(&c) });
        matches!(outcome, Outcome::Stored | Outcome::Known)
    }

    /// Takes a collision proof: kept when it holds and names an earlier epoch
    /// for its family than the one held, then passed on and the switch
    /// settled.
    pub(crate) fn take_collision(&mut self, bytes: &[u8]) -> Outcome {
        let Some(c) = Collision::from_bytes(bytes) else {
            return Outcome::Refused("not a collision proof");
        };
        let Some(family) = c.check() else {
            return Outcome::Refused("the two inputs do not collide");
        };
        if self.collisions.get(&family).is_some_and(|h| (h.epoch, &h.first, &h.second) <= (c.epoch, &c.first, &c.second)) {
            return Outcome::Known;
        }
        self.journal.put(&key(family), &encode(&c));
        self.collisions.insert(family, c);
        self.settle_switch();
        self.log(Event::Collision { family: family.number(), switch: self.cfg.switch });
        let open: Vec<ConnId> = self.conns.iter().filter(|(_, c)| c.peer.is_some()).map(|(id, _)| *id).collect();
        for conn in open {
            self.send_collisions(conn);
        }
        // A reconciliation now, rather than in up to a third of an epoch: its
        // Hello carries the proof to one more neighbour, which does the same,
        // so it crosses the network in seconds a hop.
        self.next_reconcile = self.next_reconcile.min(self.now);
        Outcome::Stored
    }

    /// Sends every proof held to `conn`, once its Hello came, when it takes
    /// records of a switch.
    pub(crate) fn send_collisions(&mut self, conn: ConnId) {
        if self.collisions.is_empty() || !self.takes_bridges(conn) {
            return;
        }
        let items = self.collisions.values().map(|c| Item { kind: Kind::Collision.number(), bytes: encode(c) }).collect();
        self.send(conn, &Frame::of(Kind::Items.number(), &Items { items }));
    }

    /// Reads the proofs kept and settles the switch they name.
    pub(crate) fn load_collisions(&mut self) {
        let journal = &self.journal;
        self.collisions = held(|k| journal.get(k)).into_iter().collect();
        self.settle_switch();
    }

    /// The switch from the release's and the proofs', whichever is earlier.
    fn settle_switch(&mut self) {
        self.cfg.switch = earlier(self.given_switch, raised_switch(self.collisions.values()));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_switch_needs_the_first_suite_fallen_and_a_later_one_standing() {
        let proof = |family: Family, epoch| Collision { family: family.number(), epoch, first: Vec::new(), second: Vec::new() };
        // Unchecked proofs (these do not collide) name nothing.
        assert_eq!(raised_switch(&[proof(Family::Sha2, 3)]), None);
        assert_eq!(earlier(Some(Switch { epoch: 9, suite: Suite::Two }), Some(Switch { epoch: 7, suite: Suite::Two })).map(|s| s.epoch), Some(7));
        assert_eq!(earlier(None, Some(Switch { epoch: 7, suite: Suite::Two })).map(|s| s.epoch), Some(7));
    }
}
