//! Rebuilding the in-memory state from storage when a node starts.

use crate::engine::Engine;
use crate::journal::{Journal, Log};
use crate::platform::Platform;
use crate::schedule::{VALUES_KEY, WATCH_KEY};
use alloc::vec::Vec;
use n333_crypto::domain;
use n333_msg::{Address, Batch, Equivocation, Leaf, item_id, open_signed};
use n333_roll::Entry;
use n333_wire::{Identity, Inception, Kind, decode};

/// The storage key of the inherited seen periods (identity and epoch, 40 bytes each).
pub(crate) const AGES_KEY: &str = "ages";

impl<J: Journal, P: Platform> Engine<J, P> {
    pub(crate) fn load(&mut self) {
        if let Some(g) = self.journal.get("genesis").and_then(|b| b.try_into().ok()).map(Identity) {
            self.genesis = Some(g);
        }
        self.has_file = self.journal.get(crate::contact::FILE_KEY).is_some_and(|b| n333_msg::is_the_file(&b));
        self.load_ages();
        self.load_identities();
        self.load_records();
        if let Some(bytes) = self.journal.get(WATCH_KEY) {
            self.watch.restore(&bytes);
        }
        if let Some(bytes) = self.journal.get(VALUES_KEY) {
            self.watch.restore_values(&bytes);
        }
        self.checks.genesis_created = self.journal.get(crate::check::FLOOR_KEY).and_then(|b| b.try_into().ok()).map(u64::from_be_bytes);
        self.load_kept();
        self.keep_leaving(self.epoch);
        self.watch.advance(self.epoch);
        self.load_leaves();
        self.settle_rotations();
        self.prune();
    }

    fn load_ages(&mut self) {
        let Some(bytes) = self.journal.get(AGES_KEY) else {
            return;
        };
        for chunk in bytes.chunks_exact(40) {
            let (id, epoch) = chunk.split_at(32);
            if let (Ok(id), Ok(epoch)) = (<[u8; 32]>::try_from(id), <[u8; 8]>::try_from(epoch)) {
                self.inherited.insert(Identity(id), u64::from_be_bytes(epoch));
            }
        }
    }

    /// Writes the inherited seen periods.
    pub(crate) fn save_ages(&mut self) {
        let mut out = Vec::with_capacity(self.inherited.len() * 40);
        for (id, epoch) in &self.inherited {
            out.extend_from_slice(&id.0);
            out.extend_from_slice(&epoch.to_be_bytes());
        }
        self.journal.put(AGES_KEY, &out);
    }

    /// The watch table's entries from the stored identity documents (all of them,
    /// past K too: they were taken when there was room).
    fn load_identities(&mut self) {
        for at in self.journal.positions(Log::Inception) {
            let Some(inc) = self.journal.read(Log::Inception, at).and_then(|b| Inception::from_bytes(&b)) else {
                continue;
            };
            let id = inc.identity();
            let mut entry = Entry::new(id, self.epoch, at);
            entry.owner = crate::nodes::owner_of(&inc.key);
            if let Some(age) = self.inherited.get(&id).and_then(|a| u32::try_from(*a).ok()) {
                entry.first_seen = entry.first_seen.min(age);
            }
            self.watch.insert(entry, true);
        }
    }

    /// The records kept. Of a rotated identity only those its newest key signed
    /// count, of a retired one none (`crate::rotate`).
    fn load_records(&mut self) {
        self.load_recoveries();
        self.load_crossings();
        for at in self.journal.positions(Log::Batch) {
            let Some(o) = self.journal.read(Log::Batch, at).and_then(|b| Some((item_id(Kind::Batch.number(), &b), open_signed::<Batch>(&b).ok()?))) else {
                continue;
            };
            let (item, o) = o;
            let first = self.turns.get(&o.body.identity).and_then(|t| t.head).map_or(0, |h| h.1);
            if o.body.batch > first && self.still_signed(&o.body.identity, domain::REC_BATCH, &o.signed) {
                self.batches.insert((o.body.identity, o.body.batch), (o.body.anchor, at, item));
            }
        }
        for at in self.journal.positions(Log::Address) {
            let Some(b) = self.journal.read(Log::Address, at) else {
                continue;
            };
            let Some((o, id)) = open_signed::<Address>(&b).ok().and_then(|o| o.body.identity().map(|id| (o, id))) else {
                continue;
            };
            if self.still_signed(&id, domain::REC_ADDR, &o.signed) {
                self.set_address(&o, at, item_id(Kind::Address.number(), &b));
            } else if let Some(t) = self.turns.get_mut(&id).filter(|t| t.head.is_none()) {
                // The sample key a retirement is offered by: its newest address's.
                t.key = item_id(Kind::Address.number(), &b);
            }
        }
        // Once its addresses are let go (`crate::prune`), the key written then.
        self.load_retired();
        for at in self.journal.positions(Log::Equivocation) {
            let Some(b) = self.journal.read(Log::Equivocation, at) else {
                continue;
            };
            if let Some(d) = Equivocation::from_bytes(&b).and_then(|e| e.check()) {
                self.duplicity.insert(d.identity, (at, item_id(Kind::Equivocation.number(), &b)));
            }
        }
    }

    /// The leaves still on disk: each was checked and received in time when it was
    /// stored, so it counts again (the observation record may be an epoch older)
    /// and its value is held (the stored values may be an epoch older too).
    fn load_leaves(&mut self) {
        for epoch in self.journal.epochs() {
            for at in self.journal.positions(Log::Leaves(epoch)) {
                let Some(l) = self.journal.read(Log::Leaves(epoch), at).and_then(|b| decode::<Leaf>(&b).ok()) else {
                    continue;
                };
                if let Some(e) = self.watch.find_mut(&l.identity) {
                    e.hold(epoch, l.value);
                }
                self.watch.count(&l.identity, epoch, epoch);
            }
        }
    }
}
