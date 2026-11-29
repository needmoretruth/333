//! Neighbours, and asking every path until no leaf is missing.
//!
//! The neighbour set is chosen by the program's default policy (`crate::policy`)
//! from the dialable identities this node watches. Leaves arrive by push from the
//! nodes that chose this node, and by the pulls this node sends on every
//! connection it opens. While a leaf of an open epoch is still missing, the node
//! asks one more path each sixteenth of an epoch: first each neighbour, then each
//! missing identity's own node, then the DHT holders of each missing identity. So
//! one honest path among many hostile ones is enough: the node keeps asking until it
//! reaches it.

use crate::conn::{Conn, Purpose};
use crate::engine::{Engine, Push};
use crate::journal::Journal;
use crate::platform::Platform;
use crate::policy::{Candidate, RESEED_EPOCHS, SECRET_SLOTS, choose};
use alloc::vec::Vec;
use n333_dht::socket;
use n333_rules::epoch_start;
use n333_wire::Identity;

impl<J: Journal, P: Platform> Engine<J, P> {
    /// The candidates for the neighbour set: the dialable identities this node
    /// watches that did not fail this epoch.
    fn neighbour_candidates(&self) -> Vec<Candidate> {
        self.watch
            .iter()
            .filter(|e| self.reachable.contains(&e.id) && !self.is_local(&e.id) && !self.nb.failed.contains(&e.id))
            .map(|e| Candidate { id: e.id, ip: self.address_of(&e.id).as_deref().and_then(socket).map(|a| a.ip()), present: self.watch.present(e) })
            .collect()
    }

    /// Chooses the neighbour set again.
    pub(crate) fn choose_neighbours(&mut self) {
        let cands = self.neighbour_candidates();
        self.nb.chosen = choose(&cands, &self.cfg.pinned, self.cfg.neighbours, &self.nb.secrets);
        self.nb.chosen_from = self.reachable.len();
        // A neighbour chosen during the epoch gets this epoch's push too.
        if self.genesis.is_some() && self.has_file {
            for id in self.nb.chosen.clone() {
                if !self.pushes.iter().any(|p| p.target == id) {
                    self.pushes.push(Push { target: id, done: false, busy: false, last_try: 0 });
                }
            }
        }
    }

    /// At an epoch's start: forget this epoch's failures and questions, draw one
    /// secret slot's secret again every few epochs, and choose the set.
    pub(crate) fn renew_neighbours(&mut self, epoch: u64) {
        self.nb.failed.clear();
        self.nb.asked.clear();
        if epoch.is_multiple_of(RESEED_EPOCHS) {
            let slot = usize::try_from((epoch / RESEED_EPOCHS) % SECRET_SLOTS as u64).unwrap_or(0);
            let fresh = self.platform.random();
            if let Some(s) = self.nb.secrets.get_mut(slot) {
                *s = fresh;
            }
        }
        self.choose_neighbours();
    }

    /// A neighbour could not be dialled or showed another identity: the next best
    /// takes its place for the rest of the epoch.
    pub(crate) fn neighbour_failed(&mut self, id: Identity) {
        if self.nb.failed.insert(id) && self.nb.chosen.contains(&id) {
            self.choose_neighbours();
        }
    }

    /// Fills the set when identities arrived after it was chosen.
    pub(crate) fn top_up_neighbours(&mut self) {
        if self.nb.chosen.len() < self.cfg.neighbours && self.reachable.len() != self.nb.chosen_from {
            self.choose_neighbours();
        }
    }

    /// The neighbours this epoch.
    #[must_use]
    pub fn neighbours(&self) -> &[Identity] {
        &self.nb.chosen
    }

    /// Whether a leaf of an open epoch is missing of an identity watched then.
    fn missing(&self) -> Vec<Identity> {
        let base = self.watch.base();
        let open = [Some(self.epoch), self.epoch.checked_sub(1)];
        self.watch
            .iter()
            .filter(|e| !self.is_local(&e.id))
            .filter(|e| open.iter().flatten().any(|ep| u64::from(e.since).saturating_sub(1) <= *ep && !e.present.get(base, *ep)))
            .map(|e| e.id)
            .collect()
    }

    /// The next path to ask for missing leaves: a neighbour, a missing identity's
    /// own node, or a holder of one, not asked yet this epoch.
    fn next_path(&self, missing: &[Identity]) -> Option<Identity> {
        let fresh = |id: &Identity| !self.nb.asked.contains(id) && !self.nb.failed.contains(id) && !self.is_local(id);
        if let Some(n) = self.nb.chosen.iter().find(|n| fresh(n)) {
            return Some(*n);
        }
        if let Some(m) = missing.iter().find(|m| fresh(m) && self.reachable.contains(*m)) {
            return Some(*m);
        }
        missing.iter().flat_map(|m| self.holders(&m.0, self.cfg.holders)).find(|h| fresh(h))
    }

    /// Asks one more path for the leaves still missing, a sixteenth of an epoch after
    /// the last question (at once after a failed one).
    pub(crate) fn gather(&mut self) {
        let len = u64::from(self.cfg.net);
        if self.genesis.is_none() || self.now < self.nb.next_ask || self.now < epoch_start(self.epoch, self.cfg.net) + len / 16 {
            return;
        }
        let missing = self.missing();
        if missing.is_empty() {
            return;
        }
        let Some(target) = self.next_path(&missing) else {
            return;
        };
        self.nb.asked.insert(target);
        self.nb.next_ask = self.now + (len / 16).max(1);
        if let Some(addr) = self.address_of(&target) {
            self.connect(addr, Conn::outbound(0, Purpose::Ask(target)));
        }
    }
}
