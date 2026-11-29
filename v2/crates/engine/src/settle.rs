//! Judging epochs: from witnesses and testimonies to verdicts to attendance counters.
//!
//! Two epochs after an epoch, its records are read from storage and each candidate
//! gets a verdict: present with a testimony from a verifier within reach; absent
//! with none and at least two drawn verifiers that were alive in the epoch (their
//! own leaf of it is in some record) and could meet the prover; excluded otherwise.
//! The verdicts are stored (33 bytes each, present or absent only), the records
//! are forgotten, and the attendance counters add the new verdicts and drop those of
//! the epoch that left the 333-epoch window.

use crate::command::Event;
use crate::engine::Engine;
use crate::journal::{Journal, Log};
use crate::platform::Platform;
use alloc::collections::BTreeSet;
use alloc::string::String;
use alloc::vec::Vec;
use n333_msg::{Testimony, Witness, open_signed};
use n333_rules::{ATTENDANCE_WINDOW, SETTLE, Tally, Verdict, can_meet, settled};
use n333_wire::{Identity, decode};

fn verdicts_key(epoch: u64) -> String {
    alloc::format!("verdicts-{epoch}")
}

const PRESENT: u8 = 1;
const ABSENT: u8 = 2;

/// What the records of one epoch say, before the draw is applied.
struct Seen {
    /// (prover, verifier) pairs with a counted testimony.
    testified: BTreeSet<(u32, u32)>,
    /// Verifiers whose silence cannot be judged: they signed under a rule this node
    /// does not count, so their testimony may be in a form it cannot read.
    unjudged: BTreeSet<u32>,
}

impl<J: Journal, P: Platform> Engine<J, P> {
    /// Judges every epoch that became final by the start of `current`.
    pub(crate) fn settle_through(&mut self, current: u64) {
        let Some(last) = settled(current) else { return };
        let from = if self.settled == 0 { last } else { (self.settled + 1).max(last.saturating_sub(SETTLE + 1)) };
        if self.settled != 0 && last <= self.settled {
            return;
        }
        for e in from..=last {
            self.settle(e);
        }
        self.settled = last;
        self.journal.put("settled", &last.to_be_bytes());
    }

    fn read_epoch(&self, epoch: u64) -> Seen {
        let mut s = Seen { testified: BTreeSet::new(), unjudged: BTreeSet::new() };
        let index = |id: &Identity| self.roll.find(id).map(|(i, _)| i);
        for at in self.journal.positions(Log::Witness(epoch)) {
            let Some(o) = self.journal.read(Log::Witness(epoch), at).and_then(|b| open_signed::<Witness>(&b).ok()) else {
                continue;
            };
            if !self.rules.counts(o.body.rule, epoch)
                && let Some(v) = index(&o.body.verifier)
            {
                s.unjudged.insert(v);
            }
        }
        for at in self.journal.positions(Log::Testimony(epoch)) {
            let Some(t) = self.journal.read(Log::Testimony(epoch), at).and_then(|b| decode::<Testimony>(&b).ok()) else {
                continue;
            };
            let (Some(p), Some(v)) = (index(&t.prover), index(&t.verifier)) else {
                continue;
            };
            if self.rules.counts(t.rule, epoch) {
                s.testified.insert((p, v));
            } else {
                s.unjudged.insert(v);
            }
        }
        s
    }

    /// The tally of one candidate.
    fn tally(&mut self, epoch: u64, p: u32, id: &Identity, seen: &Seen) -> Tally {
        let mut t = Tally::default();
        let reach = self.ring(epoch).reach(p, id);
        let drawn = self.ring(epoch).draw(p, id);
        if reach.iter().any(|v| seen.testified.contains(&(p, *v))) {
            t.present();
        }
        let prover_dialable = self.dialable(id);
        for (slot, v) in drawn.into_iter().enumerate() {
            let Some(m) = self.roll.get(v) else { continue };
            let alive = m.has_leaf(epoch);
            let vid = m.id;
            if alive && !seen.unjudged.contains(&v) && can_meet(prover_dialable, self.dialable(&vid)) {
                t.reachable(slot);
            }
        }
        t
    }

    fn settle(&mut self, epoch: u64) {
        let seen = self.read_epoch(epoch);
        let provers: Vec<(u32, Identity)> = self.roll.candidates(epoch).map(|(i, id)| (i, *id)).collect();
        let mut stored = Vec::new();
        let (mut present, mut absent) = (0, 0);
        for (p, id) in provers {
            let code = match self.tally(epoch, p, &id, &seen).verdict() {
                Verdict::Present => PRESENT,
                Verdict::Absent => ABSENT,
                Verdict::Excluded => continue,
            };
            if code == PRESENT {
                present += 1
            } else {
                absent += 1
            }
            stored.extend_from_slice(&id.0);
            stored.push(code);
        }
        self.count(&stored, true);
        if !stored.is_empty() {
            self.journal.put(&verdicts_key(epoch), &stored);
        }
        if let Some(old) = epoch.checked_sub(ATTENDANCE_WINDOW) {
            if let Some(bytes) = self.journal.get(&verdicts_key(old)) {
                self.count(&bytes, false);
            }
            self.journal.remove(&verdicts_key(old));
        }
        self.journal.forget(epoch);
        self.open.remove(&epoch);
        self.roots.retain(|(_, e), _| *e > epoch);
        self.log(Event::Settled { epoch, present, absent });
    }

    /// Adds (or removes) stored verdicts to the counters.
    fn count(&mut self, verdicts: &[u8], add: bool) {
        for v in verdicts.chunks_exact(33) {
            let Some((code, id)) = v.split_last() else {
                continue;
            };
            let Ok(id) = <[u8; 32]>::try_from(id) else {
                continue;
            };
            let Some((i, _)) = self.roll.find(&Identity(id)) else {
                continue;
            };
            let Some(m) = self.roll.get_mut(i) else {
                continue;
            };
            let counter = if *code == PRESENT { &mut m.present } else { &mut m.absent };
            *counter = if add { counter.saturating_add(1) } else { counter.saturating_sub(1) };
        }
    }

    /// Rebuilds the counters from the stored verdicts of the window.
    pub(crate) fn load_counters(&mut self) {
        if self.settled == 0 {
            return;
        }
        let first = self.settled.saturating_sub(ATTENDANCE_WINDOW - 1);
        for e in first..=self.settled {
            if let Some(bytes) = self.journal.get(&verdicts_key(e)) {
                self.count(&bytes, true);
            }
        }
    }

    /// The stored verdict of `id` in `epoch`, if it was judged present or absent.
    #[must_use]
    pub fn verdict_of(&self, epoch: u64, id: &Identity) -> Option<bool> {
        let bytes = self.journal.get(&verdicts_key(epoch))?;
        bytes.chunks_exact(33).find(|v| v.get(..32) == Some(&id.0[..])).and_then(|v| v.get(32)).map(|c| *c == PRESENT)
    }
}
