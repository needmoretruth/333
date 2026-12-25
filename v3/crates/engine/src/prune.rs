//! Letting go of the records nothing refers to any more, so a node's logs hold
//! what it serves and checks and stop growing (spec/stable.md 9).
//!
//! What the engine holds a position of is what it can still send or check: each
//! watched identity's document and newest address, the batch records of its
//! chains, its equivocation proof, and the newest rotation or retirement of each
//! identity. That is what a newcomer, a reconciling peer or an archive can get
//! from this node. Everything else in the logs was superseded (an older address
//! of the same identity, a rotation outranked by a later one), belongs to an
//! identity that left the watch table, or was made by a key a rotation retired:
//! nothing reads it again in this run, and a restart would not count it either.
//!
//! The one thing loading took from a superseded record is a retired identity's
//! sample key (where reconciliation offers the retirement): it came from the
//! newest address the old key signed. It is written as a small value here before
//! those addresses go.

use crate::engine::Engine;
use crate::journal::{Journal, Log};
use crate::platform::Platform;
use alloc::collections::BTreeSet;
use alloc::vec::Vec;
use n333_roll::NONE;
use n333_wire::Identity;

/// The storage key of the retired identities' sample keys (identity and key, 40
/// bytes each).
pub(crate) const RETIRED_KEY: &str = "retired";

impl<J: Journal, P: Platform> Engine<J, P> {
    /// Tells the journal which records are still referred to. Called once the
    /// state is loaded and as each epoch begins.
    pub(crate) fn prune(&mut self) {
        self.save_retired();
        let mut inceptions = Vec::with_capacity(self.watch.len());
        let mut addresses = Vec::with_capacity(self.watch.len());
        for e in self.watch.iter() {
            inceptions.push(e.inception_at);
            if e.address_at != NONE {
                addresses.push(e.address_at);
            }
        }
        let batches = self.batches.values().map(|(_, at, _)| *at).collect();
        let proofs = self.duplicity.values().map(|(at, _)| *at).collect();
        // A node's own names back to its first stay, as their crossings
        // answer a dial to any of them ([`Self::own_crossings`]).
        // So do those a watched name went by, back as far as a name is
        // followed: a pin, an alias or a letter that still says one of them
        // finds the name it goes by now ([`Self::name_now`]).
        let local = self.locals.iter().map(|l| l.id);
        let ends = local.chain(self.crossings.keys().filter(|new| self.watch.find(new).is_some()).copied());
        let led: BTreeSet<Identity> = ends.flat_map(|id| self.made_by(&id).into_iter().map(|(n, _)| n)).collect();
        let watch = &self.watch;
        self.crossings.retain(|new, c| led.contains(new) || watch.find(&c.old).is_some());
        let recoveries = self.turns.values().map(|t| t.at).collect();
        let crossings = self.crossings.values().map(|c| c.at).collect();
        let logs = [
            (Log::Inception, inceptions),
            (Log::Address, addresses),
            (Log::Batch, batches),
            (Log::Equivocation, proofs),
            (Log::Rotation, recoveries),
            (Log::Crossing, crossings),
        ];
        for (log, mut live) in logs {
            live.sort_unstable();
            live.dedup();
            self.journal.keep(log, &live);
        }
    }

    /// Writes the sample keys of the retired identities when they changed.
    fn save_retired(&mut self) {
        let mut out = Vec::new();
        for (id, t) in &self.turns {
            if t.head.is_none() && t.key != 0 {
                out.extend_from_slice(&id.0);
                out.extend_from_slice(&t.key.to_be_bytes());
            }
        }
        let held = self.journal.get(RETIRED_KEY).unwrap_or_default();
        if held != out {
            if out.is_empty() {
                self.journal.remove(RETIRED_KEY);
            } else {
                self.journal.put(RETIRED_KEY, &out);
            }
        }
    }

    /// Gives the retired identities loaded without a sample key the one written.
    pub(crate) fn load_retired(&mut self) {
        let Some(bytes) = self.journal.get(RETIRED_KEY) else {
            return;
        };
        for chunk in bytes.chunks_exact(40) {
            let (id, key) = chunk.split_at(32);
            let (Ok(id), Ok(key)) = (<[u8; 32]>::try_from(id), <[u8; 8]>::try_from(key)) else {
                continue;
            };
            if let Some(t) = self.turns.get_mut(&Identity(id)).filter(|t| t.head.is_none() && t.key == 0) {
                t.key = u64::from_be_bytes(key);
            }
        }
    }
}
