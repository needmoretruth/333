//! The sample: which K identities a node watches once it knows more, and its
//! estimate of the whole network (spec/sample.md).
//!
//! The table keeps the identities whose sample keys lie nearest this node's
//! centre, and one bound, the reach: every fresh identity nearer than it that this
//! node heard of is in the table. Admitting a nearer one when the table is full
//! pushes the farthest out and pulls the reach in to it; a record farther than the
//! reach is not taken. A table that never had to leave anybody out has the reach
//! `u64::MAX` and counts the network exactly.
//!
//! An identity stays in the sample while this node counted it present within the
//! record life, however old its record. An old record of an identity this node
//! has not counted yet comes in outside the sample (it counts against nothing and
//! pushes nobody out) and joins the sample with the identity's first leaf. So a
//! record replayed long after its identity stopped never takes anybody's place.
//! Entries outside the sample stay while the table holds at most K (an identity's
//! address is still a way back to the network after a long outage, and one that
//! is off for a few epochs is not fetched again); past K, old records whose leaf
//! did not come within [`GRACE`] epochs go first, then the longest unseen.

use crate::watch::{Entry, NONE, Watch};
use alloc::vec::Vec;
use n333_rules::{alive, distance, estimate, fresh, standing};
use n333_wire::Identity;

/// Epochs an entry outside the sample is kept for its identity's leaf: its whole
/// first epoch watched and the next.
pub(crate) const GRACE: u64 = 2;

/// What taking a new identity's record does to the table.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Admit {
    /// There is room, or the record is old and waits outside the sample for its
    /// identity's leaf: add it.
    Room,
    /// The table was full: this farthest entry left, add the new one.
    Evicted(Entry),
    /// It stays out: stale, beyond the reach, or farther than everybody held.
    Refused,
}

/// The estimate of one epoch (spec/sample.md 4): over nodes, each document one.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Estimate {
    /// Nodes estimated present in the epoch.
    pub present: u64,
    /// Nodes estimated standing (C3) by this node's record now: the believers.
    pub believers: u64,
    /// Fresh identities the estimate rests on (the sample).
    pub held: u32,
    /// Whether nobody was left out, so `present` is a count, not an estimate.
    pub exact: bool,
}

impl Watch {
    /// The centre the sample is the nearest of.
    #[must_use]
    pub const fn centre(&self) -> u64 {
        self.centre
    }

    /// The reach: every fresh identity nearer than this that the node heard of is
    /// in the table (`u64::MAX`: nobody was left out).
    #[must_use]
    pub const fn reach(&self) -> u64 {
        self.reach
    }

    /// Moves the centre; the table then starts over as a sample of everybody it
    /// holds ([`Self::trim`] brings it back to K).
    pub fn set_centre(&mut self, centre: u64) {
        if centre != self.centre {
            self.centre = centre;
            self.reach = u64::MAX;
        }
    }

    /// Whether `e` is in the sample of `epoch`: its address record is fresh, or
    /// this node counted it present within the record life (`n333_rules::alive`).
    #[must_use]
    pub fn in_sample(e: &Entry, epoch: u64) -> bool {
        let seen = if e.value_epoch == NONE { 0 } else { u64::from(e.value_epoch) };
        e.stated != NONE && alive(u64::from(e.stated), seen, epoch)
    }

    /// How far `e` is from the centre; an entry outside the sample is farthest.
    fn rank(&self, e: &Entry, epoch: u64) -> u64 {
        if Self::in_sample(e, epoch) { distance(e.key, self.centre) } else { u64::MAX }
    }

    /// The entries that count against K: in the sample, and not kept past K by
    /// `extra`.
    pub fn sampled(&self, epoch: u64, extra: impl Fn(&Identity) -> bool) -> usize {
        self.entries.iter().filter(|e| !extra(&e.id) && Self::in_sample(e, epoch)).count()
    }

    /// The entries waiting outside the sample for a leaf.
    fn waiting(&self, epoch: u64, extra: &impl Fn(&Identity) -> bool) -> usize {
        self.entries.iter().filter(|e| !extra(&e.id) && !Self::in_sample(e, epoch)).count()
    }

    /// The farthest entry that counts against K.
    fn farthest(&self, epoch: u64, extra: &impl Fn(&Identity) -> bool) -> Option<(usize, u64)> {
        self.entries
            .iter()
            .enumerate()
            .filter(|(_, e)| !extra(&e.id) && Self::in_sample(e, epoch))
            .map(|(i, e)| (i, self.rank(e, epoch)))
            .max_by_key(|(_, r)| *r)
    }

    /// Removes entry `i`, pulling the reach in to it when it was in the sample.
    fn evict(&mut self, i: usize, rank: u64) -> Option<Entry> {
        if i >= self.entries.len() {
            return None;
        }
        if rank != u64::MAX {
            self.reach = self.reach.min(rank);
        }
        Some(self.entries.remove(i))
    }

    /// What a record of a new identity with sample key `key`, signed in epoch
    /// `stated`, does to the table in epoch `epoch`. Identities `extra` keeps past
    /// K (pinned and local ones) are not asked about. An old record waits outside
    /// the sample, at most K of them at a time.
    pub fn admit(&mut self, key: u64, stated: u64, epoch: u64, extra: impl Fn(&Identity) -> bool) -> Admit {
        let d = distance(key, self.centre);
        if stated > epoch.saturating_add(1) || d >= self.reach {
            return Admit::Refused;
        }
        if !fresh(stated, epoch) {
            return if self.waiting(epoch, &extra) < self.limit { Admit::Room } else { Admit::Refused };
        }
        if self.sampled(epoch, &extra) < self.limit {
            return Admit::Room;
        }
        match self.farthest(epoch, &extra) {
            Some((i, far)) if far > d => self.evict(i, far).map_or(Admit::Refused, Admit::Evicted),
            _ => {
                self.reach = self.reach.min(d);
                Admit::Refused
            }
        }
    }

    /// Notes the newest record of a watched identity: its key and epoch. Returns
    /// whether it stays: a counted entry whose new key fell beyond the reach
    /// leaves the sample (remove it), since nearer ones may have been left out.
    pub fn restate(&mut self, id: &Identity, key: u64, stated: u64, extra: bool) -> bool {
        let reach = self.reach;
        let centre = self.centre;
        let Some(e) = self.find_mut(id) else {
            return false;
        };
        e.key = key;
        e.stated = u32::try_from(stated).unwrap_or(NONE);
        extra || reach == u64::MAX || distance(key, centre) < reach
    }

    /// Removes the entry of `id`.
    pub fn remove(&mut self, id: &Identity) -> Option<Entry> {
        let i = self.entries.binary_search_by(|e| e.id.cmp(id)).ok()?;
        Some(self.entries.remove(i))
    }

    /// At an epoch's start: while the table holds more than K, takes off the
    /// entries outside the sample, old records whose leaf did not come within
    /// [`GRACE`] epochs first, then the longest unseen; then brings the counted
    /// entries back to K, farthest out first (after old records' leaves came, a
    /// restart or a new centre). Returns those that left. A sample that shrank
    /// below half of K (the network got smaller) doubles its reach to take more.
    pub fn trim(&mut self, epoch: u64, extra: impl Fn(&Identity) -> bool) -> Vec<Entry> {
        let mut out = Vec::new();
        let waited = |e: &Entry| e.value_epoch != NONE || u64::from(e.since).saturating_add(GRACE) <= epoch;
        while self.entries.iter().filter(|e| !extra(&e.id)).count() > self.limit {
            let first = self
                .entries
                .iter()
                .enumerate()
                .filter(|(_, e)| !extra(&e.id) && !Self::in_sample(e, epoch) && waited(e))
                .min_by_key(|(_, e)| if e.value_epoch == NONE { 0 } else { u64::from(e.value_epoch) + 1 })
                .map(|(i, _)| i);
            let Some(e) = first.map(|i| self.entries.remove(i)) else {
                break;
            };
            out.push(e);
        }
        while self.sampled(epoch, &extra) > self.limit {
            let Some(e) = self.farthest(epoch, &extra).and_then(|(i, r)| self.evict(i, r)) else {
                break;
            };
            out.push(e);
        }
        let held = self.entries.iter().filter(|e| self.rank(e, epoch) < self.reach).count();
        if self.reach != u64::MAX && held < self.limit / 2 {
            self.reach = self.reach.saturating_mul(2);
        }
        out
    }

    /// The estimate of how many identities were present in `epoch`
    /// ([`n333_rules::estimate`]) from the sample as it is now.
    #[must_use]
    pub fn estimate(&self, epoch: u64) -> Estimate {
        let (mut held, mut far, mut present, mut believers) = (0u64, 0u64, 0u64, 0u64);
        for e in &self.entries {
            let d = self.rank(e, epoch);
            if d == u64::MAX || d >= self.reach {
                continue;
            }
            held += 1;
            far = far.max(d);
            present += u64::from(e.present.get(self.base, epoch));
            believers += u64::from(standing(self.present(e), self.absent(e)));
        }
        let exact = self.reach == u64::MAX;
        let reach = if exact { u64::MAX } else { far };
        Estimate { present: estimate(held, reach, present), believers: estimate(held, reach, believers), held: u32::try_from(held).unwrap_or(u32::MAX), exact }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use n333_rules::RECORD_LIFE;

    fn entry(b: u8, key: u64, stated: u64) -> Entry {
        let mut e = Entry::new(Identity([b; 32]), 99, 0);
        e.key = key;
        e.stated = u32::try_from(stated).unwrap();
        e
    }

    fn none(_: &Identity) -> bool {
        false
    }

    #[test]
    fn nearest_stay_and_the_reach_closes_in() {
        let mut w = Watch::new(2, 100);
        assert_eq!(w.admit(40, 100, 100, none), Admit::Room);
        w.insert(entry(1, 40, 100), true);
        assert_eq!(w.admit(30, 100, 100, none), Admit::Room);
        w.insert(entry(2, 30, 100), true);
        assert_eq!(w.admit(50, 100, 100, none), Admit::Refused, "full, farther than everybody");
        assert_eq!(w.reach(), 50);
        let Admit::Evicted(out) = w.admit(10, 100, 100, none) else { panic!("nearer than the farthest") };
        assert_eq!(out.key, 40);
        assert_eq!(w.reach(), 40);
        w.insert(entry(3, 10, 100), true);
        assert_eq!(w.admit(45, 100, 100, none), Admit::Refused, "beyond the reach");
        assert_eq!(w.admit(5, 500, 400, none), Admit::Refused, "a record from the future");
        assert!(!w.restate(&Identity([2; 32]), 41, 101, false), "moved beyond the reach");
        assert!(w.restate(&Identity([2; 32]), 41, 101, true), "a pinned one stays");
    }

    #[test]
    fn an_old_record_waits_for_its_leaf_and_takes_nobody_s_place() {
        let mut w = Watch::new(2, 400);
        w.insert(entry(1, 40, 400), true);
        w.insert(entry(2, 30, 400), true);
        assert_eq!(w.admit(10, 0, 400, none), Admit::Room, "old: waits outside the sample");
        let mut old = entry(3, 10, 0);
        old.since = 401;
        w.insert(old, true);
        assert_eq!((w.sampled(400, none), w.reach()), (2, u64::MAX), "it counts against nothing");
        assert_eq!(w.estimate(400).held, 2);
        assert!(w.trim(402, none).is_empty(), "kept through its grace");
        let mut ghost = w.clone();
        let gone = ghost.trim(403, none);
        assert_eq!(gone.iter().map(|e| e.key).collect::<Vec<_>>(), [10], "its leaf never came");
        w.find_mut(&Identity([3; 32])).unwrap().hold(402, [7; 32]);
        let out = w.trim(403, none);
        assert_eq!(out.iter().map(|e| e.key).collect::<Vec<_>>(), [40], "counted: in the sample, the farthest leaves");
        assert_eq!(w.reach(), 40);
        let mut quiet = w.clone();
        assert!(quiet.trim(402 + RECORD_LIFE, none).is_empty(), "out of the sample, both stay while the table holds at most K");
        assert_eq!(quiet.estimate(402 + RECORD_LIFE).held, 0);
        quiet.insert(entry(4, 50, 402 + RECORD_LIFE), true);
        quiet.insert(entry(5, 60, 402 + RECORD_LIFE), true);
        let gone = quiet.trim(403 + RECORD_LIFE, none);
        assert_eq!(gone.iter().map(|e| e.key).collect::<Vec<_>>(), [30, 10], "past K: the never counted one, then the longest unseen");
    }

    #[test]
    fn pinned_do_not_count_and_trim_restores_k() {
        let pinned = |id: &Identity| id.0[0] == 9;
        let mut w = Watch::new(2, 100);
        for (b, k) in [(1, 5), (2, 6), (3, 7), (9, 1)] {
            w.insert(entry(b, k, 100), true);
        }
        let out = w.trim(100, pinned);
        assert_eq!(out.iter().map(|e| e.key).collect::<Vec<_>>(), [7]);
        assert_eq!((w.len(), w.reach()), (3, 7));
        assert!(matches!(w.admit(2, 100, 100, pinned), Admit::Evicted(_)));
    }

    #[test]
    fn estimate_reads_reach_and_presence() {
        // 101 keys 2^54 apart: the reach says about 1,024 records, and half of
        // the sample was present.
        let mut w = Watch::new(101, 100);
        for i in 0..101u64 {
            let mut e = entry(0, i << 54, 99);
            e.id.0[..8].copy_from_slice(&i.to_be_bytes());
            if i % 2 == 0 && i < 100 {
                e.present.set(100, 100);
            }
            w.insert(e, true);
        }
        let full = w.estimate(100);
        assert!(full.exact, "nobody left out yet");
        assert_eq!(full.present, 50);
        w.reach = (101 << 54) - 1;
        let e = w.estimate(100);
        assert!(!e.exact);
        assert_eq!(e.held, 101);
        let expect = n333_rules::estimate(101, 100 << 54, 50);
        assert_eq!(e.present, expect);
        assert!((1_000..1_050).contains(&(expect * 101 / 50)), "{expect}");
    }

    /// The believers (spec/stable.md 8) are the nodes standing by C3, from
    /// the same sample and with the same estimator as the present ones.
    #[test]
    fn believers_are_the_standing_nodes_of_the_sample() {
        let mut w = Watch::new(101, 100);
        w.advance(102);
        for epoch in 100..=102 {
            w.ran(epoch);
        }
        // Present in 3, 1 or 2 of the 3 epochs watched: standing, not, standing.
        for i in 0..101u64 {
            let mut e = entry(0, i << 54, 101);
            e.id.0[..8].copy_from_slice(&i.to_be_bytes());
            for epoch in [100, 101, 102].into_iter().take(match i % 3 {
                0 => 3,
                1 => 1,
                _ => 2,
            }) {
                e.present.set(102, epoch);
            }
            w.insert(e, true);
        }
        let full = w.estimate(102);
        assert!(full.exact);
        assert_eq!((full.believers, full.present), (67, 34), "34 of 101 are present in 1 of 3 epochs only");
        w.reach = (101 << 54) - 1;
        let e = w.estimate(102);
        assert_eq!(e.believers, n333_rules::estimate(101, 100 << 54, 67), "the estimator of present nodes, over standing ones");
    }
}
