//! Checking presence values: one hash for a watched identity whose last value
//! this node holds, the identity's age in hashes for one it sees the first time,
//! within a budget per peer and per epoch.
//!
//! The first check of an identity is the only long one, and it is the only work
//! a stranger can make this node do for the price of a 74-byte frame: made-up
//! values for identities whose address records it got in (each costing their age
//! to refute) would otherwise turn a trickle of frames into all of this node's
//! time. So no identity is older than the network (its genesis's creation epoch,
//! [`FIRST_DAY`] until that is known), and every check longer than
//! [`FREE_STEPS`] draws its steps from the sender's share of this epoch and from
//! the epoch's whole. What is left over waits for the next epoch's budget; a node
//! that watches an identity steadily never spends any of it.

use crate::accept::Outcome;
use crate::command::ConnId;
use crate::engine::Engine;
use crate::journal::Journal;
use crate::platform::Platform;
use alloc::collections::BTreeMap;
use n333_presence::{Tweak, Value, position};
use n333_rules::{FIRST_DAY, epoch_at};
use n333_wire::Identity;

/// Checks of at most this many steps are free: a node that watches an identity
/// steadily hashes one step an epoch, two after a missed one, and a node back
/// from a few days away a few dozen.
pub(crate) const FREE_STEPS: u32 = 64;

/// Steps of long checks an epoch per identity the node may watch (K): 2^17, the
/// first check of an identity 83 years old. All peers together may make a node
/// hash K times this in one epoch. A small node (K = 300) gets 39 million steps,
/// about 5.4 minutes of an ESP32-S3 through esp-hal's SHA driver (8.3 us a step,
/// measured 2026-11-30: 158,000 steps in 1.3 s), 1.6% of a 333-minute epoch: it
/// checks all 300 identities of a 10-year-old network in its first epoch (4.7
/// million steps), of a 100-year-old one in two. A PC (K = 3,000) gets ten times
/// that, seconds of its time.
pub(crate) const STEPS_PER_WATCHED: u64 = 1 << 17;

/// One peer may spend this share of the epoch's whole (an eighth: 4.9 million
/// steps at K = 300, 31 first checks of a 100-year-old identity), so a few honest
/// peers answering a pull can fill it and one liar cannot.
const PEER_PARTS: u64 = 8;

/// The epoch's whole for a node that watches up to `watch` identities.
pub(crate) fn epoch_steps(watch: usize) -> u64 {
    u64::try_from(watch.max(1)).unwrap_or(u64::MAX).saturating_mul(STEPS_PER_WATCHED)
}

/// The most peers whose spending one epoch remembers; past this, new peers share
/// one account (the epoch's whole still bounds them).
const MAX_PAYERS: usize = 1024;

/// The storage key of the genesis's creation epoch, once known.
pub(crate) const FLOOR_KEY: &str = "floor";

/// Who a check is done for: the sender of the value.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) enum Payer {
    /// A peer that said who it is.
    Peer(Identity),
    /// A peer that did not, by its connection.
    Conn(ConnId),
    /// Past [`MAX_PAYERS`].
    Rest,
}

/// This epoch's spending, and the creation epoch of the genesis.
#[derive(Clone, Debug, Default)]
pub(crate) struct Checks {
    epoch: u64,
    spent: u64,
    peers: BTreeMap<Payer, u64>,
    /// Long checks not done this run for want of budget (for measurement).
    pub(crate) deferred: u64,
    /// Steps of long checks done this run (for measurement).
    pub(crate) steps: u64,
    /// The genesis's creation epoch, once its document was seen.
    pub(crate) genesis_created: Option<u64>,
}

impl Checks {
    /// Takes `steps` from `payer`'s share and the epoch's `whole`; whether there
    /// was room. A check longer than a whole share is let through once an
    /// epoch, when the share is untouched, so that every identity can be checked.
    fn draw(&mut self, epoch: u64, payer: Payer, steps: u32, whole: u64) -> bool {
        if steps <= FREE_STEPS {
            return true;
        }
        if self.epoch != epoch {
            self.epoch = epoch;
            self.spent = 0;
            self.peers.clear();
        }
        let payer = if self.peers.len() >= MAX_PAYERS && !self.peers.contains_key(&payer) { Payer::Rest } else { payer };
        let used = self.peers.get(&payer).copied().unwrap_or(0);
        let steps = u64::from(steps);
        let fits = |used: u64, cap: u64| used == 0 || used.saturating_add(steps) <= cap;
        if !fits(used, whole / PEER_PARTS) || !fits(self.spent, whole) {
            self.deferred += 1;
            return false;
        }
        self.peers.insert(payer, used.saturating_add(steps));
        self.spent = self.spent.saturating_add(steps);
        self.steps = self.steps.saturating_add(steps);
        true
    }
}

impl<J: Journal, P: Platform> Engine<J, P> {
    /// For measurement: the steps of long presence checks done in this run, and
    /// how many long checks waited for budget.
    #[must_use]
    pub const fn long_checks(&self) -> (u64, u64) {
        (self.checks.steps, self.checks.deferred)
    }

    /// The earliest epoch an identity of this network may have been made in.
    pub(crate) fn floor(&self) -> u64 {
        epoch_at(FIRST_DAY, self.cfg.net).max(self.checks.genesis_created.unwrap_or(0))
    }

    /// Notes the genesis's creation epoch from its document (once).
    pub(crate) fn note_genesis(&mut self, created: u64) {
        if self.checks.genesis_created.is_none() {
            self.checks.genesis_created = Some(created);
            self.journal.put(FLOOR_KEY, &created.to_be_bytes());
        }
    }

    /// The payer of a check of a value that came on `conn`.
    pub(crate) fn payer(&self, conn: ConnId) -> Payer {
        self.conns.get(&conn).and_then(|c| c.peer.as_ref()).and_then(|h| h.identity).map_or(Payer::Conn(conn), Payer::Peer)
    }

    /// Checks that `value` is `id`'s chain value of `epoch`: it hashes down to the
    /// newest value held of the same batch, or else to the batch's anchor (or a
    /// newer value held hashes down to it), under the identity's newest key and
    /// chain (`crate::rotate`). `Err(Pending)` while the identity or the batch's
    /// anchor is unknown, or the check waits for budget.
    pub(crate) fn check_value(&mut self, payer: Payer, id: &Identity, epoch: u64, value: &Value) -> Result<(), Outcome> {
        let inc = self.inception_of(id).ok_or(Outcome::Pending)?;
        if inc.created < self.floor() {
            return Err(Outcome::Refused("identity older than the network"));
        }
        let at = inc.leaf_at(epoch).ok_or(Outcome::Refused("epoch before the identity"))?;
        let (key, first, anchor, suite) = self.chain_start(id, &inc, epoch)?;
        let held = self.watch.find(id).and_then(|(_, e)| e.held()).and_then(|(he, hv)| Some((inc.leaf_at(he)?, hv)));
        let (base, base_at) = match held {
            Some((h, hv)) if h.batch == at.batch => (hv, position(h.index)),
            _ if at.batch == first => (anchor, 0),
            _ => (self.batches.get(&(*id, at.batch)).ok_or(Outcome::Pending)?.0, 0),
        };
        let p = position(at.index);
        if !self.checks.draw(self.epoch, payer, p.abs_diff(base_at), epoch_steps(self.cfg.watch)) {
            return Err(Outcome::Pending);
        }
        let tweak = Tweak::in_suite(suite, &key, at.batch);
        let ok = if p >= base_at { tweak.walk(*value, p, base_at) == base } else { tweak.walk(base, base_at, p) == *value };
        if ok { Ok(()) } else { Err(Outcome::Refused("chain value does not reach the one held")) }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A small node's epoch whole (K = 300).
    fn small() -> u64 {
        epoch_steps(300)
    }

    #[test]
    fn free_checks_cost_nothing_and_long_ones_are_bounded() {
        let mut c = Checks::default();
        let (a, b) = (Payer::Conn(1), Payer::Conn(2));
        for _ in 0..1000 {
            assert!(c.draw(5, a, FREE_STEPS, small()));
        }
        assert_eq!(c.steps, 0, "steady watching is free");
        let long = 1_580u32;
        let mut n = 0u64;
        while c.draw(5, a, long, small()) {
            n += 1;
        }
        assert_eq!(n, small() / PEER_PARTS / u64::from(long), "one peer's share");
        assert!(c.draw(5, b, long, small()), "another peer still has its own");
        assert!(c.draw(6, a, long, small()), "the next epoch renews it");
        let huge = u32::try_from(small() / PEER_PARTS * 2).unwrap();
        assert!(c.draw(7, a, huge, small()), "a check longer than a share, once");
        assert!(!c.draw(7, a, huge, small()));
    }

    #[test]
    fn many_peers_together_stop_at_the_epoch_whole() {
        for watch in [300, 3_000] {
            let whole = epoch_steps(watch);
            let mut c = Checks::default();
            let long = 158_000u32;
            let mut total = 0u64;
            for k in 0..10_000u32 {
                for _ in 0..100 {
                    if c.draw(9, Payer::Conn(u64::from(k)), long, whole) {
                        total += u64::from(long);
                    }
                }
            }
            assert!(total <= whole, "{total}");
            assert!(total + u64::from(long) > whole, "the whole is used");
            assert!(c.peers.len() <= MAX_PAYERS + 1);
        }
        assert!(epoch_steps(300) >= 300 * 15_800, "a small node checks K identities of a 10-year-old network in one epoch");
    }
}
