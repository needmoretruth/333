//! Rebuilding the in-memory state from storage when a node starts.

use crate::engine::Engine;
use crate::journal::{Journal, Log};
use crate::platform::Platform;
use alloc::vec::Vec;
use n333_msg::{Address, Batch, Enrollment, LiveProof, Testimony, Witness, item_id, open_signed};
use n333_roll::{Member, NONE};
use n333_wire::{Identity, Inception, Kind, decode};

/// The storage key of the leaf snapshot: each member's newest leaf epoch and the
/// mask of the leaves before it, written as each epoch begins.
const LEAVES_KEY: &str = "leaves";

impl<J: Journal, P: Platform> Engine<J, P> {
    pub(crate) fn load(&mut self) {
        self.genesis = self.journal.get("genesis").and_then(|b| b.try_into().ok()).map(Identity);
        self.settled = self.journal.get("settled").and_then(|b| b.try_into().ok()).map_or(0, u64::from_be_bytes);
        self.ended = self.journal.get("ended").and_then(|b| b.try_into().ok()).map(u64::from_be_bytes);
        self.load_enrollments();
        self.load_records();
        self.load_open();
        self.load_leaves();
        self.load_counters();
    }

    fn load_enrollments(&mut self) {
        let enrollments = self.journal.positions(Log::Enrollment);
        let inceptions = self.journal.positions(Log::Inception);
        for (e_at, i_at) in enrollments.into_iter().zip(inceptions) {
            let Some(bytes) = self.journal.read(Log::Enrollment, e_at) else {
                continue;
            };
            let Ok(o) = open_signed::<Enrollment>(&bytes) else {
                continue;
            };
            let Some(inc) = Inception::from_bytes(&o.body.inception) else {
                continue;
            };
            if o.body.giver != inc.identity() {
                self.gave.insert((o.body.giver, o.body.epoch), inc.identity());
            }
            self.roll.insert(new_member(inc.identity(), o.body.epoch, e_at, i_at));
        }
    }

    fn load_records(&mut self) {
        for at in self.journal.positions(Log::Batch) {
            let Some(o) = self.journal.read(Log::Batch, at).and_then(|b| open_signed::<Batch>(&b).ok()) else {
                continue;
            };
            self.batches.insert((o.body.identity, o.body.batch), o.body.root);
        }
        for at in self.journal.positions(Log::Address) {
            let Some(o) = self.journal.read(Log::Address, at).and_then(|b| open_signed::<Address>(&b).ok()) else {
                continue;
            };
            self.set_address(&o, at);
        }
        for at in self.journal.positions(Log::Live) {
            let Some(p) = self.journal.read(Log::Live, at).and_then(|b| decode::<LiveProof>(&b).ok()) else {
                continue;
            };
            self.saw_leaf(&p.identity, p.epoch);
            if let Some((i, _)) = self.roll.find(&p.identity)
                && let Some(m) = self.roll.get_mut(i)
            {
                m.live_at = at;
            }
        }
    }

    /// Item ids and leaves of the witnesses and testimonies not judged yet.
    fn load_open(&mut self) {
        for epoch in self.journal.epochs() {
            let mut ids = Vec::new();
            for at in self.journal.positions(Log::Witness(epoch)) {
                let Some(b) = self.journal.read(Log::Witness(epoch), at) else {
                    continue;
                };
                ids.push(item_id(Kind::Witness.number(), &b));
                if let Ok(o) = open_signed::<Witness>(&b) {
                    self.saw_leaf(&o.body.verifier, epoch);
                    self.roots.insert((o.body.verifier, epoch), (o.body.root, o.body.count));
                }
            }
            for at in self.journal.positions(Log::Testimony(epoch)) {
                let Some(b) = self.journal.read(Log::Testimony(epoch), at) else {
                    continue;
                };
                ids.push(item_id(Kind::Testimony.number(), &b));
                if let Ok(t) = decode::<Testimony>(&b) {
                    self.saw_leaf(&t.prover, epoch);
                }
            }
            self.open.insert(epoch, ids);
        }
    }

    fn load_leaves(&mut self) {
        let Some(bytes) = self.journal.get(LEAVES_KEY) else {
            return;
        };
        for entry in bytes.chunks_exact(40) {
            let (Some(id), Some(live), Some(recent)) = (entry.get(..32), entry.get(32..36), entry.get(36..40)) else {
                continue;
            };
            let (Ok(id), Ok(live), Ok(recent)) = (<[u8; 32]>::try_from(id), <[u8; 4]>::try_from(live), <[u8; 4]>::try_from(recent)) else {
                continue;
            };
            let Some((i, _)) = self.roll.find(&Identity(id)) else {
                continue;
            };
            let Some(m) = self.roll.get_mut(i) else {
                continue;
            };
            let (live, recent) = (u32::from_be_bytes(live), u32::from_be_bytes(recent));
            if live >= m.live {
                let mut merged = Member { live, recent, ..*m };
                let _ = merged.saw_leaf(u64::from(m.live));
                *m = merged;
            }
        }
        self.roll.touch();
    }

    /// Writes the leaf snapshot (40 bytes a member).
    pub(crate) fn save_leaves(&mut self) {
        let mut out = Vec::with_capacity(self.roll.len() * 40);
        for m in self.roll.iter() {
            out.extend_from_slice(&m.id.0);
            out.extend_from_slice(&m.live.to_be_bytes());
            out.extend_from_slice(&m.recent.to_be_bytes());
        }
        self.journal.put(LEAVES_KEY, &out);
    }

    /// Notes that a leaf of `id` for `epoch` was revealed in some record.
    pub(crate) fn saw_leaf(&mut self, id: &Identity, epoch: u64) {
        let Some((i, _)) = self.roll.find(id) else {
            return;
        };
        if self.roll.get_mut(i).is_some_and(|m| m.saw_leaf(epoch)) {
            self.roll.touch();
        }
    }
}

/// A member as its enrollment makes it: its leaf of the enrollment epoch is known.
pub(crate) fn new_member(id: Identity, epoch: u64, enrollment_at: u32, inception_at: u32) -> Member {
    let epoch = u32::try_from(epoch).unwrap_or(u32::MAX);
    Member { id, enrolled: epoch, live: epoch, enrollment_at, inception_at, live_at: NONE, address_at: NONE, present: 0, absent: 0, recent: 0 }
}
