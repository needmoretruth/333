//! What one node of this process keeps on the disk of its own: its records and the
//! values made for its chains. The runtime tells it to whoever asks how much one node
//! more takes (spec/stable.md 10), measured from what is kept now, never from a figure
//! written down. Its memory is not told: next to what the allocator and the
//! connections take for all nodes together a node's own tables are nothing, and a
//! figure for them alone would not be what the process grows by.

use crate::engine::Engine;
use crate::journal::{Journal, Log};
use crate::local::Local;
use crate::platform::Platform;
use alloc::vec::Vec;
use n333_roll::NONE;
use n333_wire::Identity;

/// What one local identity keeps.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Held {
    /// The identity.
    pub id: Identity,
    /// Bytes of storage: its records and the values made for its chains.
    pub disk: u64,
}

impl<J: Journal, P: Platform> Engine<J, P> {
    /// What each local identity keeps, in the order this process runs them.
    #[must_use]
    pub fn held(&self) -> Vec<Held> {
        let epochs = self.journal.epochs();
        self.locals.iter().map(|l| self.held_by(l, &epochs)).collect()
    }

    fn held_by(&self, local: &Local, epochs: &[u64]) -> Held {
        let id = local.id;
        let mut disk = 0u64;
        let mut record = |log: Log, at: u32| disk += self.journal.stored(log, at).unwrap_or(0);
        if let Some((_, e)) = self.watch.find(&id) {
            record(Log::Inception, e.inception_at);
            if e.address_at != NONE {
                record(Log::Address, e.address_at);
            }
        }
        for (_, (_, at, _)) in self.batches.range((id, 0)..=(id, u32::MAX)) {
            record(Log::Batch, *at);
        }
        if let Some(t) = self.turns.get(&id) {
            record(Log::Rotation, t.at);
        }
        if let Some(c) = self.crossings.get(&id) {
            record(Log::Crossing, c.at);
        }
        if let Some((at, _)) = self.duplicity.get(&id) {
            record(Log::Equivocation, *at);
        }
        // Its leaves of the epochs still kept: records of one length.
        for e in epochs.iter().filter(|e| self.holds_leaf(&id, **e)) {
            if let Some(at) = self.journal.positions(Log::Leaves(*e)).first() {
                record(Log::Leaves(*e), *at);
            }
        }
        // The checkpoints of each chain it has made: the first, and one a batch.
        let last = local.inception.leaf_at(self.epoch).map_or(0, |at| at.batch);
        for batch in core::iter::once(0).chain(1..=last.saturating_add(1)) {
            disk += self.journal.value_size(&Local::chain_key(&id, batch)).unwrap_or(0);
        }
        Held { id, disk }
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;
    use crate::journal::MemJournal;

    #[test]
    fn a_journal_tells_a_value_s_size_without_reading_it() {
        let mut j = MemJournal::default();
        j.put("chain", &[0; 900]);
        let at = j.append(Log::Address, &[0; 70]).unwrap();
        assert_eq!((j.value_size("chain"), j.value_size("none"), j.stored(Log::Address, at)), (Some(900), None, Some(70)));
        assert_eq!(j.reads_by_kind(), [(0, 0); 6]);
    }
}
