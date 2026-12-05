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
use crate::engine::Engine;
use crate::find::{Why, key_target};
use crate::journal::Journal;
use crate::nodes::one_per_identity;
use crate::platform::Platform;
use crate::policy::{Candidate, RESEED_EPOCHS, SECRET_SLOTS, age, choose, keep};
use alloc::collections::BTreeSet;
use alloc::string::{String, ToString};
use alloc::vec::Vec;
use core::net::SocketAddr;
use n333_dht::{r_of, route_id, socket};
use n333_rules::epoch_start;
use n333_wire::Identity;

/// One push owed this epoch: this node's leaves to an identity whose node can be dialled.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Push {
    pub target: Identity,
    /// Where to dial it when it is not a watched identity (a holder a lookup found).
    pub addr: Option<String>,
    pub done: bool,
    pub busy: bool,
    pub last_try: u64,
}

/// The round of an epoch (counted from 0: the eighth) from which a node that
/// samples also asks missing identities' own nodes (program default: by then the
/// DHT paths have had their turn; measured in `n333-lab route`).
const DIRECT_FROM: usize = 7;
/// Own nodes asked in one round (program default).
const DIRECT_PER_ROUND: usize = 8;
/// Lookups for keys whose bucket is empty, started in one round (program default).
const PATH_LOOKUPS: usize = 2;

impl<J: Journal, P: Platform> Engine<J, P> {
    /// The candidates for the neighbour set: the dialable identities this node
    /// watches, each with its age (`policy::age`: `first_seen` is when this node
    /// or its invitation's contact first saw it).
    pub(crate) fn neighbour_candidates(&self) -> Vec<Candidate> {
        self.watch.iter().filter(|e| !self.is_local(&e.id)).filter_map(|e| self.candidate(e)).collect()
    }

    fn candidate(&self, e: &n333_roll::Entry) -> Option<Candidate> {
        let age = age(self.watch.present(e), self.watch.absent(e), e.first_seen, self.epoch);
        Some(Candidate { id: e.id, ip: socket(self.reachable.get(&e.id)?).map(|a| a.ip()), age })
    }

    /// The candidates chosen among identities, not nodes (`crate::nodes`): one
    /// node of each identity, with every node of a pinned one (`pinned`), and
    /// only those that did not fail this epoch when `ready`.
    fn identity_candidates(&self, pinned: &[Identity], ready: bool) -> Vec<Candidate> {
        let cands: Vec<(Candidate, u64)> = self
            .watch
            .iter()
            .filter(|e| !self.is_local(&e.id) && (!ready || !self.nb.failed.contains(&e.id)))
            .filter_map(|e| Some((self.candidate(e)?, e.owner)))
            .collect();
        let (kept, rest): (Vec<_>, Vec<_>) = cands.into_iter().partition(|(c, _)| pinned.contains(&c.id));
        kept.into_iter().map(|(c, _)| c).chain(one_per_identity(rest)).collect()
    }

    /// Chooses the neighbour set again from the candidates that did not fail
    /// this epoch, and what the table keeps past K from all of them.
    pub(crate) fn choose_neighbours(&mut self) {
        let pinned = self.pinned_nodes();
        let ready = self.identity_candidates(&pinned, true);
        self.nb.chosen = choose(&ready, &pinned, self.cfg.neighbours, &self.nb.secrets);
        let mut cands = self.identity_candidates(&pinned, false);
        cands.retain(|c| !pinned.contains(&c.id));
        self.nb.kept = keep(&cands, &self.nb.chosen, &self.nb.secrets);
        self.nb.chosen_from = self.reachable.len();
        // A neighbour chosen during the epoch gets this epoch's push too.
        if self.genesis.is_some() && self.has_file {
            for id in self.nb.chosen.clone() {
                if !self.pushes.iter().any(|p| p.target == id) {
                    self.pushes.push(Push { target: id, addr: None, done: false, busy: false, last_try: 0 });
                }
            }
        }
    }

    /// At an epoch's start: forget this epoch's failures and questions, draw one
    /// secret slot's secret again every few epochs, and choose the set.
    pub(crate) fn renew_neighbours(&mut self, epoch: u64) {
        self.nb.failed.clear();
        self.nb.asked.clear();
        self.nb.looked.clear();
        self.refresh_kin();
        self.renew_fetches();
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
    /// takes its place for the rest of the epoch, and a holder of its key is asked
    /// whether it moved (`crate::moved`).
    pub(crate) fn neighbour_failed(&mut self, id: Identity) {
        if self.nb.failed.insert(id) && self.nb.chosen.contains(&id) {
            self.choose_neighbours();
        }
        self.fetch_where(id);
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

    /// The identities (and sample keys) whose leaf of an open epoch is missing,
    /// of those watched then.
    fn missing(&self) -> Vec<(Identity, u64)> {
        let base = self.watch.base();
        let open = [Some(self.epoch), self.epoch.checked_sub(1)];
        self.watch
            .iter()
            .filter(|e| !self.is_local(&e.id))
            .filter(|e| open.iter().flatten().any(|ep| u64::from(e.since).saturating_sub(1) <= *ep && !e.present.get(base, *ep)))
            .map(|e| (e.id, e.key))
            .collect()
    }

    /// The next path to ask for missing leaves: a neighbour, a missing identity's
    /// own node, or a holder of one, not asked yet this epoch.
    fn next_path(&self, missing: &[(Identity, u64)]) -> Option<Identity> {
        let fresh = |id: &Identity| !self.nb.asked.contains(id) && !self.nb.failed.contains(id) && !self.is_local(id);
        if let Some(n) = self.nb.chosen.iter().find(|n| fresh(n)) {
            return Some(*n);
        }
        if let Some((m, _)) = missing.iter().find(|(m, _)| fresh(m) && self.reachable.contains_key(m)) {
            return Some(*m);
        }
        missing.iter().flat_map(|(_, key)| self.holders(&key_target(*key), self.cfg.holders)).find(|h| fresh(h))
    }

    /// The bucket of the DHT table this node asks for the leaves and records of
    /// sample key `key`: the key's own bucket, whose contacts all lie nearer the
    /// key than this node (so they sample it too), or when it is empty the nearest
    /// one farther out (no node lies nearer the key then; those hold its holders).
    pub(crate) fn path_bucket(&self, key: u64) -> Option<u16> {
        let t = &self.dht.table;
        (0..=t.bucket_index(&key_target(key))).rev().find(|b| !t.bucket(*b).is_empty())
    }

    /// Asks the paths of this round for the leaves still missing, a sixteenth of
    /// an epoch after the last round (at once after a failed question).
    pub(crate) fn gather(&mut self) {
        let len = u64::from(self.cfg.net);
        if self.genesis.is_none() || self.now < self.nb.next_ask || self.now < epoch_start(self.epoch, self.cfg.net) + len / 16 {
            return;
        }
        let missing = self.missing();
        if missing.is_empty() {
            return;
        }
        self.nb.next_ask = self.now + (len / 16).max(1);
        if self.own_range().is_some() {
            return self.gather_sampled(&missing);
        }
        // Everybody pushes at the first sixteenth: asking then asks for leaves on
        // their way, on a connection of its own (one an epoch per node in the
        // 10-node simulation). So the first path is asked a round later, by a node
        // that ran at the epoch's start (one that just started gets no pushes).
        if self.ran_from <= self.epoch && self.now < epoch_start(self.epoch, self.cfg.net) + len / 8 {
            return;
        }
        // Identities that arrived since the peers were asked (a node that started
        // during the epoch) were never asked for: every peer may hold their
        // leaves by now, so each may be asked again.
        if self.watch.len() > self.nb.watched {
            self.nb.asked.clear();
        }
        self.nb.watched = self.watch.len();
        let Some(target) = self.next_path(&missing) else {
            return;
        };
        self.nb.asked.insert(target);
        if let Some(addr) = self.address_of(&target) {
            self.connect(addr, Conn::outbound(0, Purpose::Ask(target)));
        }
    }

    /// A round of a node that samples (spec/sample.md 5): for each bucket of its
    /// table that is the path of a missing key, one contact of it (a different one
    /// each round), which pulls the leaves of those keys and reconciles the
    /// records of both samples; from round [`DIRECT_FROM`] on, also up to
    /// [`DIRECT_PER_ROUND`] missing identities' own nodes not asked yet.
    fn gather_sampled(&mut self, missing: &[(Identity, u64)]) {
        let round = usize::from(self.nb.round);
        let turn = usize::try_from(self.nb.turn).unwrap_or(0);
        self.nb.round = self.nb.round.saturating_add(1);
        self.nb.turn = self.nb.turn.wrapping_add(1);
        let buckets: BTreeSet<u16> = missing.iter().filter_map(|(_, key)| self.path_bucket(*key)).collect();
        // A key whose own bucket is empty may only lack a node met there yet: look
        // its nearest nodes up, so they enter the table.
        // Each key once an epoch: a bucket can be empty because no node is there.
        let t = &self.dht.table;
        let empty = missing.iter().map(|(_, key)| *key).filter(|k| !self.nb.looked.contains(k) && t.bucket(t.bucket_index(&key_target(*k))).is_empty());
        for key in empty.take(PATH_LOOKUPS).collect::<Vec<_>>() {
            self.nb.looked.insert(key);
            self.queue_lookup(Why::Path, key_target(key));
        }
        let mut dial: Vec<(Identity, String)> = Vec::new();
        for b in buckets {
            let contacts = self.dht.table.bucket(b);
            if let Some(c) = contacts.get(turn % contacts.len().max(1)) {
                dial.push((c.id, c.addr.to_string()));
            }
        }
        if round >= DIRECT_FROM {
            let direct = missing.iter().filter(|(id, _)| !self.nb.asked.contains(id) && !dial.iter().any(|(d, _)| d == id));
            let direct: Vec<(Identity, String)> = direct.filter_map(|(id, _)| Some((*id, self.reachable.get(id)?.clone()))).take(DIRECT_PER_ROUND).collect();
            for (id, _) in &direct {
                self.nb.asked.insert(*id);
            }
            dial.extend(direct);
        }
        for (id, addr) in dial {
            self.connect(addr, Conn::outbound(0, Purpose::Reconcile(id)));
        }
    }

    /// Of the missing keys, those a pull on a connection to `peer` asks for: all
    /// of them while this node watches everybody; once it samples, the peer's own
    /// identity and the keys whose path is the peer's bucket (spec/sample.md 5).
    pub(crate) fn asks_peer(&self, peer: Option<(Identity, Option<SocketAddr>)>) -> impl Fn(&Identity, u64) -> bool + '_ {
        let sampling = self.own_range().is_some();
        let bucket = peer.and_then(|(id, at)| Some(self.dht.table.bucket_index(&route_id(at?.ip(), r_of(&id)))));
        move |id, key| !sampling || peer.is_some_and(|(p, _)| p == *id) || bucket.is_some_and(|b| self.path_bucket(key) == Some(b))
    }
}
