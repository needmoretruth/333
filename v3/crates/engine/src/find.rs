//! The 333 DHT: the routing table, answering lookups, and running them.
//!
//! The table holds DHT nodes met anywhere, not only the identities this node
//! watches: every node it dialled that showed the identity it was dialled as (a
//! lookup's answer once asked, a push, a pull, a join), and the dialable
//! identities it watches. Each is placed by the routing id its address gives it
//! (`n333_dht::route`), at most 16 a bucket and 2 a site (`n333_dht::table`), so
//! the table stays a few hundred contacts whatever the network's size; a contact
//! that does not answer leaves it. Each epoch the node looks up its own place
//! (which fills the buckets near it) and each of its sample keys (whose holders
//! get its pushes). A lookup asks over disjoint paths started from different IP
//! groups and takes every record any holder returns; records are checked like any
//! other, so a holder can withhold a record but not change one.

use crate::command::{ConnId, Event};
use crate::conn::{Conn, Purpose};
use crate::engine::Engine;
use crate::entry::Source;
use crate::journal::{Journal, Log};
use crate::platform::Platform;
use alloc::collections::BTreeSet;
use alloc::string::ToString;
use alloc::vec::Vec;
use core::net::SocketAddr;
use n333_crypto::{Digest, hash};
use n333_dht::lookup::PATHS;
use n333_dht::{Contact, K, Lookup, Table, r_of, route_id, socket};
use n333_msg::{Find, Found, Item, Peer};
use n333_wire::{Frame, Identity, Kind};

/// Nodes one Found lists (program default, Kademlia's k for answers).
pub const FOUND_PEERS: usize = 8;

/// Lookups under way at once (program default).
const MAX_LOOKUPS: usize = 4;

/// Local keys whose holders a node looks up each epoch (program default).
const HOLDER_LOOKUPS: usize = 4;

/// Epochs between a node's lookups of its own place and its keys' holders
/// (program default). Each lookup is several connections, one per node asked:
/// in the 8-node lab they were 10 of a node's 18 connections an epoch, more than
/// its pushes. The nodes near a place and a key change over days, and between
/// lookups the pushes go to the holders the table holds, which the last lookup
/// filled (`plan_pushes`); a node that came nearer meanwhile gathers the leaf.
const LOOKUP_EVERY: u64 = 4;

/// What a lookup is for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Why {
    /// A walk from seed addresses: every live node met is a first-contact candidate.
    Walk,
    /// An identity's address record.
    Record,
    /// This node's own place: the nodes met fill the buckets near it.
    Place,
    /// The holders of a local identity's sample key: they get its pushes.
    Holders,
    /// The nodes near a sample key whose leaf is missing and whose bucket of the
    /// table is empty: the nodes met fill it, so the next round has a path.
    Path,
}

/// One lookup under way.
pub(crate) struct Running {
    pub id: u32,
    pub why: Why,
    pub lookup: Lookup,
    /// When it gives up.
    pub until: u64,
    /// Seed contacts whose identity is not known (it is a placeholder).
    pub unknown: BTreeSet<Identity>,
}

/// The DHT state of a node.
#[derive(Default)]
pub(crate) struct Dht {
    pub table: Table,
    pub lookups: Vec<Running>,
    /// Lookups waiting for one of the [`MAX_LOOKUPS`] to end.
    pub queued: Vec<(Why, Digest)>,
    pub next_id: u32,
    /// The epoch this run last looked up its place and keys' holders.
    pub looked: Option<u64>,
    /// How many times it did.
    pub rounds: usize,
}

impl<J: Journal, P: Platform> Engine<J, P> {
    /// Puts the table's centre at local identity 0's routing id (or the identity
    /// itself for a node others cannot dial).
    pub(crate) fn recenter(&mut self) {
        let first = self.locals.first().map(|l| l.id);
        let center = match (self.cfg.listen.as_deref().and_then(socket), first) {
            (Some(a), Some(id)) => route_id(a.ip(), r_of(&id)),
            (None, Some(id)) => id.0,
            _ => [0; 32],
        };
        self.dht.table.recenter(center);
        let [a, b, c, d, e, f, g, h, ..] = center;
        self.watch.set_centre(u64::from_be_bytes([a, b, c, d, e, f, g, h]));
    }

    /// The dialable identities whose routing ids are nearest `target`.
    pub(crate) fn holders(&self, target: &Digest, n: usize) -> Vec<Identity> {
        self.dht.table.closest(target, n).into_iter().map(|c| c.id).collect()
    }

    /// A DHT node that showed identity `id` at `addr`, which this node dialled:
    /// it joins the table if its bucket has room.
    pub(crate) fn learn_contact(&mut self, id: Identity, addr: SocketAddr) {
        if !self.is_local(&id) && !self.crossed_from(&id) {
            self.dht.table.insert(Contact::new(id, addr));
        }
    }

    /// Looks `target` up in the DHT and takes the records its holders return (for
    /// a pinned identity this node does not hold yet, or any identity).
    pub fn find(&mut self, target: Identity) {
        self.queue_lookup(Why::Record, target.0);
    }

    /// Starts a lookup of `target` from the table, or queues it while
    /// [`MAX_LOOKUPS`] run.
    pub(crate) fn queue_lookup(&mut self, why: Why, target: Digest) {
        let known = self.dht.queued.iter().any(|(_, t)| *t == target) || self.dht.lookups.iter().any(|r| *r.lookup.target() == target);
        if !known && !self.dht.table.is_empty() {
            self.dht.queued.push((why, target));
            self.drive_lookups();
        }
    }

    /// The lookups of an epoch's start: this node's place, and each local
    /// identity's sample key; at the first epoch start this run can look up from
    /// (a table and a signed record), then every [`LOOKUP_EVERY`] epochs.
    pub(crate) fn plan_lookups(&mut self) {
        let keys: Vec<u64> = self.locals.iter().filter_map(|l| self.watch.find(&l.id)).map(|(_, m)| m.key).collect();
        let due = self.dht.looked.is_none_or(|at| self.epoch >= at + LOOKUP_EVERY);
        if !due || self.dht.table.is_empty() || keys.is_empty() {
            return;
        }
        self.dht.looked = Some(self.epoch);
        self.dht.rounds = self.dht.rounds.wrapping_add(1);
        let place = *self.dht.table.center();
        self.queue_lookup(Why::Place, place);
        // A node of many identities looks a few keys up each time, in turn; the
        // others push to the holders its table knows (`plan_pushes`).
        let first = self.dht.rounds.wrapping_mul(HOLDER_LOOKUPS);
        let turn: Vec<u64> = (0..HOLDER_LOOKUPS.min(keys.len())).filter_map(|i| keys.get((first + i) % keys.len())).copied().collect();
        for key in turn {
            self.queue_lookup(Why::Holders, key_target(key));
        }
    }

    /// A lookup ended: the holders it found of a local key get this epoch's push.
    fn lookup_ended(&mut self, r: &Running) {
        self.log(Event::Looked { walk: r.why == Why::Walk, answered: r.lookup.answered(usize::MAX).len() });
        if r.why != Why::Holders || self.genesis.is_none() || !self.has_file {
            return;
        }
        for c in r.lookup.answered(self.cfg.holders) {
            if !self.is_local(&c.id) && !self.pushes.iter().any(|p| p.target == c.id) {
                self.pushes.push(crate::engine::Push { target: c.id, addr: Some(c.addr.to_string()), done: false, busy: false, last_try: 0 });
            }
        }
    }

    /// Walks the DHT from seed addresses (`IP:PORT`): every node of this network
    /// met on the way is a first-contact candidate of the DHT source.
    pub fn seed(&mut self, addrs: &[SocketAddr]) {
        let mut unknown = BTreeSet::new();
        let own = self.cfg.listen.as_deref().and_then(socket);
        let seeds: Vec<Contact> = addrs
            .iter()
            .filter(|a| Some(**a) != own)
            .map(|a| {
                let placeholder = Identity(hash(b"333.nano.seed", a.to_string().as_bytes()));
                unknown.insert(placeholder);
                Contact::new(placeholder, *a)
            })
            .collect();
        let target = self.locals.first().map_or_else(|| self.platform.random(), |l| l.id.0);
        self.start_lookup(Why::Walk, target, &seeds, unknown);
    }

    fn start_lookup(&mut self, why: Why, target: Digest, seeds: &[Contact], unknown: BTreeSet<Identity>) {
        if self.dht.lookups.len() >= MAX_LOOKUPS || seeds.is_empty() {
            return;
        }
        self.dht.next_id = self.dht.next_id.wrapping_add(1);
        let until = self.now + u64::from(self.cfg.net / 4).max(1);
        let lookup = Lookup::new(target, seeds, PATHS, FOUND_PEERS);
        self.dht.lookups.push(Running { id: self.dht.next_id, why, lookup, until, unknown });
        self.drive_lookups();
    }

    /// Sends each lookup's next questions; ends the finished and the late ones and
    /// starts queued ones in their place.
    pub(crate) fn drive_lookups(&mut self) {
        let now = self.now;
        let (ended, running): (Vec<Running>, Vec<Running>) =
            core::mem::take(&mut self.dht.lookups).into_iter().partition(|r| r.lookup.done() || now >= r.until);
        self.dht.lookups = running;
        for r in &ended {
            self.lookup_ended(r);
        }
        while self.dht.lookups.len() < MAX_LOOKUPS && !self.dht.queued.is_empty() {
            let (why, target) = self.dht.queued.remove(0);
            let seeds = self.dht.table.closest(&target, 4 * K);
            if seeds.is_empty() {
                continue;
            }
            self.dht.next_id = self.dht.next_id.wrapping_add(1);
            let until = self.now + u64::from(self.cfg.net / 4).max(1);
            let lookup = Lookup::new(target, &seeds, PATHS, FOUND_PEERS);
            self.dht.lookups.push(Running { id: self.dht.next_id, why, lookup, until, unknown: BTreeSet::new() });
        }
        let mut asks = Vec::new();
        for r in &mut self.dht.lookups {
            for (path, c) in r.lookup.questions() {
                asks.push((r.id, path, c, !r.unknown.contains(&c.id)));
            }
        }
        for (lookup, path, c, known) in asks {
            self.connect(c.addr.to_string(), Conn::outbound(0, Purpose::Find { lookup, path, id: c.id, known }));
        }
    }

    fn lookup_mut(&mut self, id: u32) -> Option<&mut Running> {
        self.dht.lookups.iter_mut().find(|r| r.id == id)
    }

    /// The node asked on `conn` showed its Hello: ask it, if it is who was listed.
    pub(crate) fn find_hello(&mut self, conn: ConnId, shown: Option<Identity>) {
        let Some(Purpose::Find { lookup, path, id, known }) = self.conns.get(&conn).map(|c| c.purpose.clone()) else {
            return;
        };
        if known && shown != Some(id) && !shown.is_some_and(|s| self.crossed_to(&id, &s)) {
            // The listed name may have crossed to the shown one before its
            // crossing came here: a Find for the listed name brings it, and
            // the lookup goes on once it has (`Self::on_found`).
            if shown.is_some()
                && let Some(c) = self.conns.get_mut(&conn).filter(|c| c.renamed.is_none())
            {
                c.renamed = Some(id);
                return self.send(conn, &Frame::of(Kind::Find.number(), &Find { target: id.0 }));
            }
            if let Some(r) = self.lookup_mut(lookup) {
                r.lookup.failed(path, &id);
            }
            return self.drop_conn(conn, "the node is not the identity it was listed as");
        }
        if let Some(c) = self.conns.get_mut(&conn) {
            c.renamed = None;
        }
        let Some(r) = self.lookup_mut(lookup) else {
            return self.close(conn);
        };
        let (target, walk) = (*r.lookup.target(), r.why == Why::Walk);
        if walk && let (Some(shown), Some(addr)) = (shown, self.conns.get(&conn).and_then(|c| c.addr)) {
            self.offer(Source::Dht, addr, Some(shown));
        }
        self.send(conn, &Frame::of(Kind::Find.number(), &Find { target }));
    }

    /// Answers a Find with the nearest nodes this node knows and, if it watches
    /// the target, the target's rotation, address and where records and two newest batch records
    /// (what a node that pinned the target needs to keep checking its leaves).
    pub(crate) fn on_find(&mut self, conn: ConnId, f: &Find) -> bool {
        let target = Identity(f.target);
        // A node that does not answer lookups still answers for its own
        // identities; anything else gets an empty Found, so the asker moves on.
        let renames = self.takes_renames(conn);
        let crossings = self.own_crossings(&target, renames);
        if !self.cfg.lookups && !self.is_local(&target) && crossings.is_empty() {
            self.answer(conn, &Frame::of(Kind::Found.number(), &Found { target: f.target, peers: Vec::new(), items: Vec::new() }));
            return true;
        }
        let peers = self.dht.table.closest(&f.target, FOUND_PEERS).into_iter().map(|c| Peer { identity: c.id, addr: c.addr.to_string() }).collect();
        // A name this node went by: the crossings from it are what the asker,
        // which dialled that name, needs; alone they fit the asker's share.
        if !crossings.is_empty() && !self.is_local(&target) {
            let found = Found { target: f.target, peers, items: crossings };
            if !self.answer(conn, &Frame::of(Kind::Found.number(), &found)) {
                self.answer(conn, &Frame::of(Kind::Found.number(), &Found { items: Vec::new(), ..found }));
            }
            return true;
        }
        let record = self.watch.find(&target).filter(|(_, e)| e.stated != n333_roll::NONE).and_then(|(_, e)| self.journal.read(Log::Address, e.address_at));
        // A node that cannot be dialled looks its own identity up as its place:
        // it holds its own records, which would go back 35 KB or more a Found.
        let own = self.conns.get(&conn).and_then(Conn::peer_identity) == Some(target);
        // The turns first: the address and batches after them are signed by the key they name.
        let rotation = self.turn_items(&target, renames);
        let record = record.map(|bytes| Item { kind: Kind::Address.number(), bytes });
        let mut items: Vec<Item> = rotation.into_iter().chain(record).chain(self.where_item(&target, 0)).collect();
        let batches: Vec<u32> = self.batches.range((target, 0)..=(target, u32::MAX)).rev().take(2).map(|(_, (_, at, _))| *at).collect();
        items.extend(batches.into_iter().filter_map(|at| self.journal.read(Log::Batch, at)).map(|bytes| Item { kind: Kind::Batch.number(), bytes }));
        // The other nodes of the target's identity, so that a node that pinned
        // it learns them all (`crate::nodes`).
        if self.is_local(&target) {
            for s in self.siblings(&target).into_iter().take(SIBLINGS_FOUND) {
                let rotation = self.turn_items(&s, renames);
                let record = self.watch.find(&s).filter(|(_, e)| e.stated != n333_roll::NONE).and_then(|(_, e)| self.journal.read(Log::Address, e.address_at));
                items.extend(rotation.into_iter().chain(record.map(|bytes| Item { kind: Kind::Address.number(), bytes })));
            }
        }
        if own {
            items.clear();
        }
        let mut found = Found { target: f.target, peers, items };
        // Beyond the shares the records stay out: the nodes nearest the target
        // still show the asker where to look.
        if !self.answer(conn, &Frame::of(Kind::Found.number(), &found)) && !found.items.is_empty() {
            found.items.clear();
            self.answer(conn, &Frame::of(Kind::Found.number(), &found));
        }
        true
    }

    /// A Found answering this node's Find: its nodes join the lookup, its records
    /// are checked and taken. On another connection (a Find this node sent the
    /// identity's own node for its newest record) only the records count.
    pub(crate) fn on_found(&mut self, conn: ConnId, f: Found) -> bool {
        let Some(Purpose::Find { lookup, path, id, .. }) = self.conns.get(&conn).map(|c| c.purpose.clone()) else {
            if self.conns.get(&conn).is_some_and(|c| c.purpose == Purpose::Inbound) {
                return false;
            }
            let carried = f.items.iter().any(|i| i.kind == Kind::Crossing.number());
            // The Finds sent as the connection opened (a pinned or where
            // record) may be answered before the one for a name gone by.
            let other = self.conns.get(&conn).and_then(|c| c.renamed).is_some_and(|t| t.0 != f.target);
            if !f.items.is_empty() && self.genesis.is_some() {
                self.take_items(f.items);
            }
            self.key_answered(conn);
            if !other {
                self.renamed_found(conn, carried);
            }
            return true;
        };
        // The answer for a listed name the node no longer shows: its crossing.
        if let Some(t) = self.conns.get(&conn).and_then(|c| c.renamed) {
            if !f.items.is_empty() && self.genesis.is_some() {
                self.take_items(f.items);
            }
            let shown = self.conns.get(&conn).and_then(Conn::peer_identity);
            if t.0 == f.target {
                self.find_hello(conn, shown);
            }
            return true;
        }
        // The answering node lists the nodes nearest the target, this one among
        // them: asking itself would cost a connection (and a handshake) for
        // nothing, and so would a node whose record says this one cannot get
        // through to it (a plain node, to a node that seals only).
        let own = self.cfg.listen.as_deref().and_then(socket);
        let contacts: Vec<Contact> = f
            .peers
            .iter()
            .take(FOUND_PEERS)
            .filter_map(|p| Some(Contact::new(p.identity, socket(&p.addr)?)))
            .filter(|c| !self.is_local(&c.id) && Some(c.addr) != own && !self.known_unreachable(&c.id) && !self.crossed_from(&c.id))
            .collect();
        let walk = self.lookup_mut(lookup).is_some_and(|r| {
            r.lookup.answer(path, &id, &contacts);
            r.why == Why::Walk
        });
        if walk {
            for c in &contacts {
                self.offer(Source::Dht, c.addr, Some(c.id));
            }
        }
        if !f.items.is_empty() && self.genesis.is_some() {
            self.take_items(f.items);
        }
        self.send(conn, &Frame::of(Kind::Bye.number(), &n333_msg::Bye));
        self.close(conn);
        true
    }

    /// On a connection to `target`'s own node: when the user pinned `target` or
    /// the neighbour choice keeps it (`policy::keep`), its key lies outside this
    /// node's sample (so no reconciliation brings its records), and the record
    /// held is a multiple of [`n333_rules::RESIGN_AGE`] epochs old (a new address,
    /// key or offer may have come since) or the batch record of this epoch's leaf
    /// is missing, asks the node with a Find (its answer carries the address and
    /// newest batch records, `on_find`). The user chose to watch it, or this node
    /// keeps it as a neighbour; its updates must still come.
    pub(crate) fn ask_pinned_record(&mut self, conn: ConnId, target: Identity) {
        if !self.cfg.pinned.contains(&target) && !self.kin.contains(&target) && !self.nb.kept.contains(&target) {
            return;
        }
        let Some((_, m)) = self.watch.find(&target) else {
            return;
        };
        let outside = self.own_range().is_some_and(|r| n333_rules::distance(m.key, r.centre) >= r.reach);
        let age = self.epoch.saturating_sub(u64::from(m.stated));
        let stale = m.stated == n333_roll::NONE || age > 0 && age.is_multiple_of(n333_rules::RESIGN_AGE);
        if !outside {
            return;
        }
        // Half a batch ahead, as the identity commits its next batch then.
        let ahead = self.inception_of(&target).and_then(|inc| inc.leaf_at(self.epoch + (1u64 << inc.height) / 2)).map(|at| at.batch);
        let batch_missing = ahead.is_some_and(|b| b > 0 && !self.batches.contains_key(&(target, b)));
        if stale || batch_missing {
            self.send(conn, &Frame::of(Kind::Find.number(), &Find { target: target.0 }));
        }
    }

    /// A Find connection closed: if it never answered, the contact failed.
    pub(crate) fn find_closed(&mut self, c: &Conn) {
        if let Purpose::Find { lookup, path, id, .. } = c.purpose {
            if let Some(r) = self.lookup_mut(lookup) {
                // Failing an answered contact changes nothing (only asked ones move).
                r.lookup.failed(path, &id);
            }
            if c.peer.is_none() {
                self.dht.table.remove(&id);
            }
        }
        self.drive_lookups();
    }
}

/// The other nodes of an identity whose address records a Found for one of its
/// local nodes carries (program default; each record is about 30 KB).
const SIBLINGS_FOUND: usize = 4;

/// The routing target of a sample key: its eight bytes, then zeros. A node's
/// centre is the first eight bytes of its routing id, so the nodes nearest this
/// target are those whose samples hold the key.
pub(crate) fn key_target(key: u64) -> Digest {
    let mut t = [0u8; 32];
    let (head, _) = t.split_at_mut(8);
    head.copy_from_slice(&key.to_be_bytes());
    t
}
