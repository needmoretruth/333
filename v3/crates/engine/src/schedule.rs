//! Time: what a node does as an epoch begins and while it runs.

use crate::apart::What;
use crate::command::Event;
use crate::conn::{Conn, Purpose};
use crate::engine::{Engine, Push};
use crate::journal::Journal;
use crate::platform::Platform;
use alloc::vec::Vec;
use n333_msg::Address;
use n333_roll::NONE;
use n333_rules::{Mark, RESIGN_AGE, closes, epoch_at, epoch_start};
use n333_wire::{Identity, Kind};

/// Connections a node keeps open at once for its own errands.
const MAX_OUTGOING: usize = 16;

/// The most records a node signs in one tick. A signature takes a third of a
/// second on a PC and the loop does nothing else meanwhile: a node running a
/// thousand identities that signed them all at once stood still for minutes,
/// missed its own epochs and was counted absent by its peers. Spread out, a
/// thousand addresses take about four minutes of ticks.
const SIGNS_PER_TICK: usize = 2;

/// The longest wait between two tries of a first contact, in seconds.
const MOST_BACKOFF: u64 = 300;

/// The wait before try `tries + 1` of a first contact: 2, 4, 8 ... seconds, up to
/// five minutes, and never longer than `cap` (the epoch-fraction rhythm the rest
/// of the protocol keeps). First contacts run on the clock, not on the epoch: at
/// the real epoch length a fraction of an epoch is an hour or more.
pub(crate) fn backoff(tries: u32, cap: u64) -> u64 {
    1u64.checked_shl(tries.saturating_add(1)).unwrap_or(u64::MAX).min(MOST_BACKOFF).min(cap).max(1)
}

/// The storage key of the observation record (the watch table's snapshot).
pub(crate) const WATCH_KEY: &str = "watch";

/// The storage key of the newest checked chain value of each watched identity.
pub(crate) const VALUES_KEY: &str = "values";

impl<J: Journal, P: Platform> Engine<J, P> {
    /// The time is now `now` (unix seconds). Call it often (twice a second is plenty).
    pub fn tick(&mut self, now: u64) {
        self.now = now;
        let epoch = epoch_at(now, self.cfg.net);
        if epoch != self.epoch || self.began != Some(epoch) {
            self.begin_epoch(epoch);
        }
        self.platform.step("epoch");
        self.refresh_address(epoch);
        self.chain_batches(epoch);
        self.platform.step("records");
        self.try_join();
        self.try_enter();
        self.top_up_neighbours();
        self.platform.step("neighbours");
        self.work_pushes();
        self.due_pulls();
        self.gather();
        self.platform.step("pushes and pulls");
        self.maybe_reconcile();
        self.drive_lookups();
        self.platform.step("reconcile and lookups");
    }

    fn begin_epoch(&mut self, epoch: u64) {
        let continuous = self.began.is_some_and(|b| b.checked_add(1) == Some(epoch));
        if !continuous {
            // This run did not see the start of this epoch: it covers the next one whole.
            self.ran_from = epoch + 1;
        }
        if self.began.is_some() {
            let ended = core::mem::take(&mut self.opened);
            self.log(ended.event(self.epoch));
        }
        self.epoch = epoch;
        self.keep_leaving(epoch);
        self.watch.advance(epoch);
        if let Some(c) = closes(epoch).filter(|c| continuous && *c >= self.ran_from) {
            self.watch.ran(c);
            let present = self.watch.counted(c);
            let absent = self.watch.iter().filter(|e| self.watch.mark(e, c) == Mark::Absent).count();
            self.log(Event::Closed { epoch: c, present, absent });
        }
        self.began = Some(epoch);
        self.platform.step("epoch close");
        self.cross_own(epoch);
        self.platform.step("epoch own crossing");
        self.settle_crossings();
        self.platform.step("epoch crossings settled");
        let keep_from = epoch.saturating_sub(2);
        for old in self.journal.epochs().into_iter().filter(|e| *e < keep_from) {
            self.journal.forget(old);
        }
        self.platform.step("epoch forget");
        self.prune();
        self.trim_sample();
        self.prune_tags();
        self.platform.step("epoch prune");
        self.publish_own();
        self.platform.step("epoch own leaves");
        self.renew_neighbours(epoch);
        self.plan_pushes();
        self.plan_lookups();
        self.nb.round = 0;
        self.platform.step("epoch plans");
        let snapshot = self.watch.snapshot();
        self.journal.put(WATCH_KEY, &snapshot);
        let values = self.watch.values();
        self.journal.put(VALUES_KEY, &values);
        self.platform.step("epoch watch saved");
        let active = self.watch.counted(epoch.saturating_sub(1));
        self.log(Event::Epoch { epoch, active });
    }

    /// This epoch's pushes: the neighbours (pinned first), and each local identity's
    /// DHT holders (the dialable nodes whose routing ids are nearest it, where
    /// pullers look).
    pub(crate) fn plan_pushes(&mut self) {
        self.pushes.clear();
        // The nodes that sample an identity are those whose centre lies near its
        // sample key: the holders of the key (spec/sample.md). A retired one is
        // pushed while its retirement is fresh.
        let keys: Vec<u64> = self
            .locals
            .iter()
            .filter_map(|l| self.watch.find(&l.id).map(|(_, m)| m.key).or_else(|| self.fresh_rotation(&l.id, true).and(self.turns.get(&l.id)).map(|t| t.key)))
            .chain(self.praying_guests().iter().filter_map(|id| self.watch.find(id).map(|(_, m)| m.key)))
            .collect();
        if !self.cfg.push || self.genesis.is_none() || !self.has_file || keys.is_empty() {
            return;
        }
        let mut targets: Vec<Identity> = self.nb.chosen.clone();
        for key in keys {
            for id in self.holders(&crate::find::key_target(key), self.cfg.holders) {
                if !targets.contains(&id) {
                    targets.push(id);
                }
            }
        }
        self.pushes = targets.into_iter().map(|target| Push { target, addr: None, done: false, busy: false, last_try: 0 }).collect();
    }

    /// States each local identity's address when there is none, it changed, or
    /// this node ran through none of the last [`RESIGN_AGE`] epochs and its record
    /// is as old (the nodes that sample it let it go after the record life; a new
    /// record goes out with its pushes and is fresh on its own). A running
    /// identity's leaves keep its record in the samples (spec/sample.md 2). At most
    /// once an epoch, so this node never signs two addresses for one
    /// epoch, and at most [`SIGNS_PER_TICK`] a tick. Reads no record: the epoch
    /// and address stated are kept in memory. An identity's first record makes it
    /// watched, so its leaf of the epoch is stored then too (a Tor node signs its
    /// first record only with its onion).
    pub(crate) fn refresh_address(&mut self, epoch: u64) {
        if self.genesis.is_none() || !self.has_file || self.doors.hold || (self.cfg.address_later && self.cfg.listen.is_none()) {
            return;
        }
        let mut signed = 0;
        for local in 0..self.locals.len() {
            if signed == SIGNS_PER_TICK {
                break;
            }
            let Some(id) = self.locals.get(local).map(|l| l.id).filter(|_| self.live(local)) else {
                continue;
            };
            // One on another thread already: its record is stated when it comes.
            if self.signing(&id, Kind::Address) || self.signing(&id, Kind::Where) {
                continue;
            }
            let stated = self.watch.find(&id).map_or(NONE, |(_, m)| m.stated);
            if stated != NONE {
                let stated = u64::from(stated);
                let caps: Vec<u16> = self.offers_of(local).iter().map(|o| o.cap).collect();
                let rest =
                    self.own_key.get(&id).is_some_and(|k| *k == (self.stated_key(local), self.states_only(local))) && self.serving.offered_right(&id, &caps);
                let same = rest && self.own_addr.get(&id).is_some_and(|a| *a == self.stated_addr(local));
                let back = self.back_from_away(stated, epoch);
                if stated >= epoch || same && !back {
                    continue;
                }
                // Only the address moved: a where record keeps the sample key (`crate::moved`).
                if let Some(done) = (rest && !back).then(|| self.sign_where(local, id, epoch)).flatten() {
                    signed += usize::from(done);
                    continue;
                }
            }
            let Some(inception) = self.locals.get(local).map(|l| l.inception.to_bytes().to_vec()) else {
                continue;
            };
            let offers = self.offers_of(local);
            let (addr, key, only) = (self.stated_addr(local), self.stated_key(local), self.states_only(local));
            let a = Address { rule: self.cfg.rule, epoch, inception, addr, key, only, offers };
            signed += usize::from(self.sign_record(local, What::Address(a)));
        }
    }

    /// Whether this node ran through none of the [`RESIGN_AGE`] epochs before
    /// `epoch` and its record of epoch `stated` is that old too.
    fn back_from_away(&self, stated: u64, epoch: u64) -> bool {
        let (ran, base) = (self.watch.ran_window(), self.watch.base());
        epoch >= stated.saturating_add(RESIGN_AGE) && !(epoch.saturating_sub(RESIGN_AGE)..epoch).any(|e| ran.get(base, e))
    }

    /// Commits each local identity's next presence batch half a batch before it
    /// begins: makes its chain, stores the checkpoints, signs a batch record with
    /// the anchor. One a tick (a chain of 2^20 steps is a second's work).
    fn chain_batches(&mut self, epoch: u64) {
        for local in 0..self.locals.len() {
            let Some(l) = self.locals.get(local).filter(|_| self.live(local)) else {
                continue;
            };
            let (id, inc) = (l.id, l.inception);
            let Some(at) = inc.leaf_at(epoch) else {
                continue;
            };
            let next = at.batch.saturating_add(1);
            let half = (1u64 << inc.height) / 2;
            if epoch + half < inc.batch_start(next)
                || self.batches.contains_key(&(id, next))
                || self.watch.find(&id).is_none()
                || self.signing(&id, Kind::Batch)
            {
                continue;
            }
            let rule = self.cfg.rule;
            self.sign_record(local, What::Batch { rule, batch: next });
            return;
        }
    }

    fn try_join(&mut self) {
        let cap = u64::from(self.cfg.net / 4).max(1);
        let now = self.now;
        // On its network by another way: an inviter that is away is not dialled for ever.
        if self.genesis.is_some() && self.entry.last_contact.is_some() && self.joining.as_ref().is_some_and(|j| !j.busy) {
            self.joining = None;
        }
        let Some(j) = self.joining.as_mut() else {
            return;
        };
        if j.busy || (j.last_try != 0 && now < j.last_try + backoff(j.tries, cap)) {
            return;
        }
        if j.last_try != 0 {
            j.tries = j.tries.saturating_add(1);
        }
        j.busy = true;
        j.last_try = now;
        let addr = j.addr.clone();
        self.connect(addr, Conn::outbound(0, Purpose::Join));
    }

    fn outgoing(&self) -> usize {
        self.conns.values().filter(|c| c.purpose != Purpose::Inbound).count()
    }

    /// Works the pushes, a sixteenth of an epoch in (so clocks a little behind have
    /// begun the epoch too), retrying each eighth of an epoch.
    fn work_pushes(&mut self) {
        let len = u64::from(self.cfg.net);
        let interval = (len / 8).max(1);
        if self.now < epoch_start(self.epoch, self.cfg.net) + len / 16 {
            return;
        }
        for i in 0..self.pushes.len() {
            if self.outgoing() >= MAX_OUTGOING {
                return;
            }
            let now = self.now;
            let Some((target, at)) =
                self.pushes.get(i).filter(|p| !p.done && !p.busy && (p.last_try == 0 || now >= p.last_try + interval)).map(|p| (p.target, p.addr.clone()))
            else {
                continue;
            };
            let Some(addr) = at.or_else(|| self.address_of(&target)) else {
                continue;
            };
            if let Some(p) = self.pushes.get_mut(i) {
                p.last_try = now;
                p.busy = true;
            }
            self.connect(addr, Conn::outbound(0, Purpose::Push(target)));
        }
    }

    /// The record of an identity new to this node says it seals only. The nodes
    /// that do not seal cannot take its pushes, so they hear of it only when they
    /// reconcile with a node that has its record: a quarter epoch or more later
    /// (the mixed lab counted it 4 to 8 s after the others). This node brings its
    /// next reconciliation forward, to a neighbour that does not seal: one moved,
    /// none added, and never sooner than a sixteenth of an epoch after the last.
    pub(crate) fn heard_sealed_only(&mut self) {
        let soonest = self.reconciled.saturating_add((u64::from(self.cfg.net) / 16).max(1));
        self.next_reconcile = self.next_reconcile.min(soonest);
        self.to_plain = true;
    }

    /// Marks a reconciliation taken now and draws when the next one is due (a
    /// quarter epoch and up to an eighth more); gives back the randomness drawn,
    /// for the choice of peer.
    fn schedule_reconcile(&mut self) -> [u8; 32] {
        let r = self.platform.random();
        let len = u64::from(self.cfg.net);
        let [.., hi, lo] = r;
        let jitter = u64::from(u16::from_be_bytes([hi, lo])) % (len / 8).max(1);
        self.next_reconcile = self.now + (len / 4).max(1) + jitter;
        self.reconciled = self.now;
        r
    }

    /// Whether a push connection opening now carries this node's next
    /// reconciliation: when one is due, and not when it is to go to a neighbour
    /// that does not seal (`heard_sealed_only`). A push to a neighbour or a holder
    /// is as good a partner as the one `maybe_reconcile` draws, and a push needs
    /// no reconciliation of its own: before, every push reconciled, 8 to 16 an
    /// epoch where a quarter epoch's rhythm asks four.
    pub(crate) fn take_due_reconcile(&mut self) -> bool {
        if self.now < self.next_reconcile || self.to_plain {
            return false;
        }
        self.schedule_reconcile();
        true
    }

    /// Now and then, pulls from and reconciles with one peer drawn by this node's
    /// own randomness: in turn a neighbour and a holder of its centre (whose
    /// sample is nearly its own, so their difference is small).
    fn maybe_reconcile(&mut self) {
        if self.now < self.next_reconcile || self.genesis.is_none() || self.watch.is_empty() || self.locals.is_empty() {
            return;
        }
        let [a, b, c, d, .., hi, _] = self.schedule_reconcile();
        let plain: Vec<Identity> = if core::mem::take(&mut self.to_plain) {
            self.nb.chosen.iter().filter(|n| self.reachable.contains_key(n) && !self.keys.contains_key(n)).copied().collect()
        } else {
            Vec::new()
        };
        let near = if self.watch.reach() == u64::MAX || hi & 1 == 0 {
            Vec::new()
        } else {
            self.holders(&crate::find::key_target(self.watch.centre()), self.cfg.holders).into_iter().filter(|h| !self.is_local(h)).collect()
        };
        let from = if !plain.is_empty() {
            &plain
        } else if near.is_empty() {
            &self.nb.chosen
        } else {
            &near
        };
        let n = u32::try_from(from.len()).unwrap_or(u32::MAX).max(1);
        let pick = usize::try_from(u32::from_be_bytes([a, b, c, d]) % n).unwrap_or(0);
        let Some(peer) = from.get(pick).copied() else {
            return;
        };
        if let Some(addr) = self.address_of(&peer) {
            self.connect(addr, Conn::outbound(0, Purpose::Reconcile(peer)));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::backoff;
    use alloc::vec::Vec;

    #[test]
    fn first_contacts_back_off_in_seconds_up_to_five_minutes() {
        let waits: Vec<u64> = (0..10).map(|t| backoff(t, 19_980 / 4)).collect();
        assert_eq!(waits, [2, 4, 8, 16, 32, 64, 128, 256, 300, 300]);
        assert_eq!(backoff(9, 5), 5, "a short test epoch caps it");
        assert_eq!(backoff(u32::MAX, 0), 1);
    }
}
