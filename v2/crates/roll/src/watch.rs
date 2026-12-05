//! The watch table: the identities this node watches, at most K (design 2.4).

use crate::window::Window;
use alloc::vec::Vec;
use n333_rules::{Mark, mark, received_in_time};
use n333_wire::{FAITHFUL_BYTE, Identity, REFERENCE_LEN};

/// A disk position meaning "no record".
pub const NONE: u32 = u32::MAX;

/// What a node keeps in memory about one identity it watches: 152 bytes.
///
/// Epochs are `u32` here (they are `u64` on the wire): the main network reaches
/// epoch 2^32 in 2.7 million years, and a test network of one-second epochs in 2106.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Entry {
    /// The identity.
    pub id: Identity,
    /// When this node first saw it (or the age it inherited): the seen period
    /// starts here (design 2.5, layers 1 and 2).
    pub first_seen: u32,
    /// The first epoch this node watched it in: an epoch before this is excluded,
    /// never absent.
    pub since: u32,
    /// Where its identity document is on disk.
    pub inception_at: u32,
    /// Where its newest address statement is on disk, or [`NONE`].
    pub address_at: u32,
    /// The epoch of that statement, or [`NONE`]: it stays in the sample while
    /// fresh (spec/sample.md).
    pub stated: u32,
    /// The epoch of [`Self::value`], or [`NONE`] while no value of it was checked.
    pub value_epoch: u32,
    /// The newest chain value of it this node checked: the next one is checked by
    /// hashing it down to this (one hash an epoch), and pulls of this epoch and
    /// earlier ones are answered by hashing this down.
    pub value: [u8; 32],
    /// The epochs this node counted it present in (C1).
    pub present: Window,
    /// The sample key of that statement: its item id (spec/sample.md), kept so
    /// that neither sampling nor reconciliation reads the 30 KB record again.
    pub key: u64,
    /// The key it signs with now, its first eight bytes: documents that sign with
    /// one key are the nodes of one identity (spec/stable.md 4.2), and a node
    /// chooses among identities, not nodes, whom it contacts.
    pub owner: u64,
}

impl Entry {
    /// An identity first seen in `epoch`, its document at `inception_at`. Watching
    /// starts with the next epoch: in the epoch a node learns of an identity it may
    /// have learned too late to receive its leaf, so that epoch can only be present.
    #[must_use]
    pub fn new(id: Identity, epoch: u64, inception_at: u32) -> Self {
        let e = u32::try_from(epoch).unwrap_or(NONE);
        Self {
            id,
            first_seen: e,
            since: e.saturating_add(1),
            inception_at,
            address_at: NONE,
            stated: NONE,
            value_epoch: NONE,
            value: [0; 32],
            present: Window::default(),
            key: 0,
            owner: 0,
        }
    }

    /// The newest checked value and its epoch, if any.
    #[must_use]
    pub fn held(&self) -> Option<(u64, [u8; 32])> {
        (self.value_epoch != NONE).then_some((u64::from(self.value_epoch), self.value))
    }

    /// Notes a checked value of `epoch`; kept if it is newer than the one held.
    pub fn hold(&mut self, epoch: u64, value: [u8; 32]) {
        let Ok(e) = u32::try_from(epoch) else {
            return;
        };
        if e != NONE && (self.value_epoch == NONE || e > self.value_epoch) {
            self.value_epoch = e;
            self.value = value;
        }
    }
}

/// The identities a node watches, sorted by identity, at most `limit` of them
/// besides the pinned and local ones; which ones is the sample's choice
/// (`sample.rs`).
#[derive(Clone, Debug)]
pub struct Watch {
    pub(crate) entries: Vec<Entry>,
    pub(crate) limit: usize,
    pub(crate) base: u64,
    ran: Window,
    pub(crate) centre: u64,
    pub(crate) reach: u64,
}

impl Watch {
    /// An empty table of at most `limit` identities, its windows ending at `base`.
    #[must_use]
    pub const fn new(limit: usize, base: u64) -> Self {
        Self { entries: Vec::new(), limit, base, ran: Window([0; 6]), centre: 0, reach: u64::MAX }
    }

    /// The most identities it holds (K).
    #[must_use]
    pub const fn limit(&self) -> usize {
        self.limit
    }

    /// The epoch the windows end at.
    #[must_use]
    pub const fn base(&self) -> u64 {
        self.base
    }

    /// The entry of `id` and its index.
    #[must_use]
    pub fn find(&self, id: &Identity) -> Option<(usize, &Entry)> {
        let i = self.entries.binary_search_by(|e| e.id.cmp(id)).ok()?;
        Some((i, self.entries.get(i)?))
    }

    /// The entries a pull's `reference` names (almost always one or none; the
    /// table is sorted by identity, so they sit together).
    pub fn named_by(&self, reference: &[u8; REFERENCE_LEN]) -> impl Iterator<Item = &Entry> {
        // The least identity under the reference: 0x33, the reference, zeros.
        let mut low = [0u8; 32];
        for (l, r) in low.iter_mut().zip(core::iter::once(&FAITHFUL_BYTE).chain(reference)) {
            *l = *r;
        }
        let low = Identity(low);
        let start = self.entries.partition_point(|e| e.id < low);
        self.entries.iter().skip(start).take_while(move |e| e.id.is_named_by(reference))
    }

    /// The entry at `index`.
    #[must_use]
    pub fn get(&self, index: usize) -> Option<&Entry> {
        self.entries.get(index)
    }

    /// The entry of `id`, to change in place.
    pub fn find_mut(&mut self, id: &Identity) -> Option<&mut Entry> {
        let i = self.entries.binary_search_by(|e| e.id.cmp(id)).ok()?;
        self.entries.get_mut(i)
    }

    /// Adds an entry. Refused when the identity is there already, or when the table
    /// is full and `beyond_limit` is false (only a pinned or local identity, or one
    /// reloaded from storage, goes past K). Returns whether it was added.
    pub fn insert(&mut self, entry: Entry, beyond_limit: bool) -> bool {
        if self.entries.len() >= self.limit && !beyond_limit {
            return false;
        }
        match self.entries.binary_search_by(|e| e.id.cmp(&entry.id)) {
            Ok(_) => false,
            Err(i) => {
                self.entries.insert(i, entry);
                true
            }
        }
    }

    /// Every entry.
    pub fn iter(&self) -> impl Iterator<Item = &Entry> {
        self.entries.iter()
    }

    /// Every entry, to change in place.
    pub fn iter_mut(&mut self) -> impl Iterator<Item = &mut Entry> {
        self.entries.iter_mut()
    }

    /// How many identities it watches.
    #[must_use]
    pub fn len(&self) -> usize {
        self.entries.len()
    }

    /// Whether it watches nobody.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    /// Moves the windows on to end at `epoch`.
    pub fn advance(&mut self, epoch: u64) {
        let Some(by) = epoch.checked_sub(self.base).filter(|b| *b > 0) else {
            return;
        };
        self.base = epoch;
        self.ran.shift(by);
        for e in &mut self.entries {
            e.present.shift(by);
        }
    }

    /// Notes that this node ran through the whole receive window of `epoch`, so it
    /// watched every identity it had then.
    pub fn ran(&mut self, epoch: u64) {
        self.ran.set(self.base, epoch);
    }

    /// The epochs this node ran through, within the window (what it serves to
    /// archives, spec/archive.md).
    #[must_use]
    pub const fn ran_window(&self) -> &Window {
        &self.ran
    }

    /// C1: counts `id` present in `epoch` for a leaf received now, in epoch `now`.
    /// Returns whether this made it present.
    pub fn count(&mut self, id: &Identity, epoch: u64, now: u64) -> bool {
        let base = self.base;
        received_in_time(epoch, now) && self.find_mut(id).is_some_and(|e| e.present.set(base, epoch))
    }

    /// The epochs an entry is counted present in, within the window.
    #[must_use]
    pub fn present(&self, e: &Entry) -> u32 {
        e.present.count()
    }

    /// The epochs an entry is counted absent in: watched (it was in the table and
    /// this node ran through the receive window) and not received.
    #[must_use]
    pub fn absent(&self, e: &Entry) -> u32 {
        self.ran.and(&Window::from_epoch(self.base, u64::from(e.since))).minus(&e.present).count()
    }

    /// The mark of `e` in `epoch` (final once the epoch closed).
    #[must_use]
    pub fn mark(&self, e: &Entry, epoch: u64) -> Mark {
        let watched = self.ran.get(self.base, epoch) && u64::from(e.since) <= epoch;
        mark(e.present.get(self.base, epoch), watched)
    }

    /// How many identities are counted present in `epoch`.
    #[must_use]
    pub fn counted(&self, epoch: u64) -> usize {
        self.entries.iter().filter(|e| e.present.get(self.base, epoch)).count()
    }

    /// Bytes of memory per entry (for measurement).
    #[must_use]
    pub const fn bytes_per_entry() -> usize {
        core::mem::size_of::<Entry>()
    }

    /// The observation record: the base, the epochs run through, for each entry
    /// its identity, first seen, watched since and present window (88 bytes), and
    /// last the sample's centre and reach (a record without them, from before
    /// sampling, reads as a sample that left nobody out).
    #[must_use]
    pub fn snapshot(&self) -> Vec<u8> {
        let mut out = Vec::with_capacity(72 + self.entries.len() * 88);
        out.extend_from_slice(&self.base.to_be_bytes());
        out.extend_from_slice(&self.ran.to_bytes());
        for e in &self.entries {
            out.extend_from_slice(&e.id.0);
            out.extend_from_slice(&e.first_seen.to_be_bytes());
            out.extend_from_slice(&e.since.to_be_bytes());
            out.extend_from_slice(&e.present.to_bytes());
        }
        out.extend_from_slice(&self.centre.to_be_bytes());
        out.extend_from_slice(&self.reach.to_be_bytes());
        out
    }

    /// Restores a snapshot over the entries already loaded; returns whether it read.
    /// The windows then end at the snapshot's base: call [`Self::advance`] after.
    pub fn restore(&mut self, bytes: &[u8]) -> bool {
        let (Some(head), Some(ran), Some(rest)) = (bytes.get(..8), bytes.get(8..56), bytes.get(56..)) else {
            return false;
        };
        let (Ok(head), Some(ran)) = (<[u8; 8]>::try_from(head), Window::from_bytes(ran)) else {
            return false;
        };
        self.base = u64::from_be_bytes(head);
        self.ran = ran;
        let entries = rest.chunks_exact(88);
        if let [c0, c1, c2, c3, c4, c5, c6, c7, r0, r1, r2, r3, r4, r5, r6, r7] = *entries.remainder() {
            self.centre = u64::from_be_bytes([c0, c1, c2, c3, c4, c5, c6, c7]);
            self.reach = u64::from_be_bytes([r0, r1, r2, r3, r4, r5, r6, r7]);
        }
        for chunk in entries {
            let (id, rest) = chunk.split_at(32);
            let (seen, rest) = rest.split_at(4);
            let (since, present) = rest.split_at(4);
            let (Ok(id), Ok(seen), Ok(since), Some(present)) =
                (<[u8; 32]>::try_from(id), <[u8; 4]>::try_from(seen), <[u8; 4]>::try_from(since), Window::from_bytes(present))
            else {
                continue;
            };
            if let Some(e) = self.find_mut(&Identity(id)) {
                e.first_seen = u32::from_be_bytes(seen);
                e.since = u32::from_be_bytes(since);
                e.present = present;
            }
        }
        true
    }

    /// The newest checked value of every entry that has one: identity, epoch and
    /// value, 68 bytes each. Kept apart from [`Self::snapshot`] so that each
    /// record reads alone.
    #[must_use]
    pub fn values(&self) -> Vec<u8> {
        let mut out = Vec::new();
        for e in self.entries.iter().filter(|e| e.value_epoch != NONE) {
            out.extend_from_slice(&e.id.0);
            out.extend_from_slice(&e.value_epoch.to_be_bytes());
            out.extend_from_slice(&e.value);
        }
        out
    }

    /// Restores [`Self::values`] over the entries already loaded (a newer value
    /// held already stays).
    pub fn restore_values(&mut self, bytes: &[u8]) {
        for chunk in bytes.chunks_exact(68) {
            let (id, rest) = chunk.split_at(32);
            let (epoch, value) = rest.split_at(4);
            let (Ok(id), Ok(epoch), Ok(value)) = (<[u8; 32]>::try_from(id), <[u8; 4]>::try_from(epoch), <[u8; 32]>::try_from(value)) else {
                continue;
            };
            if let Some(e) = self.find_mut(&Identity(id)) {
                e.hold(u64::from(u32::from_be_bytes(epoch)), value);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn id(b: u8) -> Identity {
        Identity([b; 32])
    }

    #[test]
    fn small_sorted_and_bounded() {
        assert_eq!(Watch::bytes_per_entry(), 152);
        let mut w = Watch::new(2, 100);
        assert!(w.insert(Entry::new(id(9), 100, 0), false));
        assert!(w.insert(Entry::new(id(3), 100, 1), false));
        assert!(!w.insert(Entry::new(id(5), 100, 2), false), "K reached");
        assert!(w.insert(Entry::new(id(5), 100, 2), true), "a pinned identity goes past K");
        assert!(!w.insert(Entry::new(id(3), 100, 3), true), "already there");
        assert_eq!(w.find(&id(3)).map(|x| x.0), Some(0));
        assert_eq!(w.find(&id(9)).map(|x| x.0), Some(2));
    }

    #[test]
    fn a_reference_names_every_identity_under_it() {
        let make = |head: u8, r: u8, tail: u8| {
            let mut b = [tail; 32];
            b[0] = head;
            b[1..9].copy_from_slice(&[r; 8]);
            Identity(b)
        };
        let mut w = Watch::new(10, 100);
        let (a, a2, b, plain) = (make(0x33, 5, 1), make(0x33, 5, 9), make(0x33, 6, 0), make(0x34, 5, 1));
        for x in [b, a2, plain, a] {
            assert!(w.insert(Entry::new(x, 100, 0), false));
        }
        let named: Vec<Identity> = w.named_by(&a.reference()).map(|e| e.id).collect();
        assert_eq!(named, [a, a2], "both that share it, and no identity of another head");
        assert_eq!(w.named_by(&b.reference()).count(), 1);
        assert_eq!(w.named_by(&[7; 8]).count(), 0);
    }

    #[test]
    fn present_absent_and_excluded() {
        let mut w = Watch::new(10, 100);
        w.insert(Entry::new(id(1), 100, 0), false);
        // Epochs 101 to 110: this node runs throughout and closes each epoch two
        // epochs later. Identity 1 shows its leaf in time except in 104 (missing) and
        // 106 (shown two epochs late, which does not count).
        for now in 101..=112u64 {
            w.advance(now);
            if let Some(c) = now.checked_sub(2).filter(|c| *c >= 101) {
                w.ran(c);
            }
            if now <= 110 && now != 104 && now != 106 {
                assert!(w.count(&id(1), now, now));
            }
            if now == 108 {
                assert!(!w.count(&id(1), 106, now), "late by two epochs");
            }
        }
        let (_, e) = w.find(&id(1)).unwrap();
        assert_eq!(w.present(e), 8);
        assert_eq!(w.absent(e), 2);
        assert_eq!(w.mark(e, 104), Mark::Absent);
        assert_eq!(w.mark(e, 105), Mark::Present);
        assert_eq!(w.mark(e, 100), Mark::Excluded, "first seen in 100: watched from 101");
        assert_eq!(w.mark(e, 111), Mark::Excluded, "window not closed yet");
        assert_eq!(w.counted(105), 1);
    }

    #[test]
    fn epochs_this_node_did_not_run_are_excluded() {
        let mut w = Watch::new(10, 100);
        w.insert(Entry::new(id(1), 99, 0), false);
        w.advance(200);
        let (_, e) = w.find(&id(1)).unwrap();
        assert_eq!(w.absent(e), 0, "down from 100 to 200: nothing watched");
    }

    #[test]
    fn snapshot_round_trip_and_held_values() {
        let mut w = Watch::new(10, 100);
        let mut e = Entry::new(id(1), 50, 0);
        assert_eq!(e.held(), None);
        e.hold(99, [4; 32]);
        e.hold(100, [7; 32]);
        e.hold(98, [1; 32]);
        assert_eq!(e.held(), Some((100, [7; 32])), "only the newest is kept");
        w.insert(e, false);
        w.count(&id(1), 100, 100);
        w.ran(99);
        let bytes = w.snapshot();
        let mut v = Watch::new(10, 0);
        v.insert(Entry::new(id(1), 120, 0), false);
        w.centre = 5;
        w.reach = 77;
        assert!(v.restore(&w.snapshot()));
        assert_eq!((v.centre, v.reach), (5, 77));
        assert!(v.restore(&bytes[..bytes.len() - 16]), "a record from before sampling");
        v.advance(105);
        let (_, r) = v.find(&id(1)).unwrap();
        assert_eq!((r.first_seen, r.since), (50, 51));
        assert!(r.present.get(105, 100));
        assert_eq!(v.mark(r, 99), Mark::Absent);
        assert_eq!(r.held(), None, "values are a record of their own");
        v.restore_values(&w.values());
        assert_eq!(v.find(&id(1)).unwrap().1.held(), Some((100, [7; 32])));
        assert_eq!(w.values().len(), 68);
    }
}
