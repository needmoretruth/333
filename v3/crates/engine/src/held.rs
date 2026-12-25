//! What one node of this process holds of its own. The nodes of a process share
//! its program, connections, watch list and entry; what only one of them needs is
//! its key and document, its place in the tables, and its records. The runtime
//! tells it to whoever asks how much one node more takes (spec/stable.md 10),
//! measured from what is held now, never from a figure written down.

use crate::engine::Engine;
use crate::journal::{Journal, Log};
use crate::local::Local;
use crate::platform::Platform;
use alloc::string::String;
use alloc::vec::Vec;
use core::mem::size_of;
use n333_crypto::Digest;
use n333_roll::{Entry, NONE};
use n333_wire::Identity;

/// What one local identity holds.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Held {
    /// The identity.
    pub id: Identity,
    /// Bytes of memory: its values in every table of the engine and the journal's
    /// index of its records, without what the allocator rounds up.
    pub memory: u64,
    /// Bytes of storage: its records and the values made for its chains.
    pub disk: u64,
}

fn wide(n: usize) -> u64 {
    u64::try_from(n).unwrap_or(u64::MAX)
}

impl<J: Journal, P: Platform> Engine<J, P> {
    /// What each local identity holds, in the order this process runs them.
    #[must_use]
    pub fn held(&self) -> Vec<Held> {
        let epochs = self.journal.epochs();
        self.locals.iter().map(|l| self.held_by(l, &epochs)).collect()
    }

    fn held_by(&self, local: &Local, epochs: &[u64]) -> Held {
        let id = local.id;
        let name = size_of::<Identity>();
        let mut memory = size_of::<Local>() + name + size_of::<usize>();
        let (mut records, mut disk) = (0usize, 0u64);
        let mut record = |log: Log, at: u32| {
            records += 1;
            disk += self.journal.stored(log, at).unwrap_or(0);
        };
        if let Some((_, e)) = self.watch.find(&id) {
            memory += size_of::<Entry>();
            record(Log::Inception, e.inception_at);
            if e.address_at != NONE {
                record(Log::Address, e.address_at);
            }
        }
        let batches = self.batches.range((id, 0)..=(id, u32::MAX));
        for (_, (_, at, _)) in batches {
            memory += size_of::<((Identity, u32), (Digest, u32, u64))>();
            record(Log::Batch, *at);
        }
        if let Some(t) = self.turns.get(&id) {
            memory += name + size_of::<crate::rotate::Turn>();
            record(Log::Rotation, t.at);
        }
        if let Some(c) = self.crossings.get(&id) {
            memory += name + size_of::<crate::cross::Crossed>();
            record(Log::Crossing, c.at);
        }
        if let Some((at, _)) = self.duplicity.get(&id) {
            memory += name + size_of::<(u32, u64)>();
            record(Log::Equivocation, *at);
        }
        // Its leaves of the epochs still kept: records of one length.
        let leaf = |e: &u64| {
            self.holds_leaf(&id, *e).then(|| self.journal.positions(Log::Leaves(*e)).first().and_then(|at| self.journal.stored(Log::Leaves(*e), *at))).flatten()
        };
        for bytes in epochs.iter().filter_map(leaf) {
            records += 1;
            disk += bytes;
        }
        // The checkpoints of each chain it has made: the first, and one a batch.
        let last = local.inception.leaf_at(self.epoch).map_or(0, |at| at.batch);
        for batch in core::iter::once(0).chain(1..=last.saturating_add(1)) {
            disk += self.journal.value_size(&Local::chain_key(&id, batch)).unwrap_or(0);
        }
        memory += self.tabled(&id);
        memory += self.tags.held(&id) + records * self.journal.record_memory();
        Held { id, memory: wide(memory), disk }
    }

    /// What it holds in the tables of addresses, keys and leaves made ahead.
    fn tabled(&self, id: &Identity) -> usize {
        let name = size_of::<Identity>();
        let text = |s: &String| name + size_of::<String>() + s.len();
        let mut memory = self.reachable.get(id).map_or(0, text);
        memory += self.own_addr.get(id).map_or(0, |a| name + size_of::<Option<String>>() + a.as_ref().map_or(0, String::len));
        memory += self.own_key.get(id).map_or(0, |_| name + size_of::<(Option<[u8; 32]>, bool)>());
        memory += self.keys.get(id).map_or(0, |_| name + size_of::<[u8; 32]>());
        memory += if self.kin.contains(id) { name } else { 0 };
        memory + self.made.get(id).map_or(0, |m| name + size_of::<Option<crate::making::Ready>>() + m.as_ref().map_or(0, crate::making::Ready::len))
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
