//! The 333 DHT: the routing table, answering lookups, and running them.
//!
//! The table holds the dialable identities this node watches, placed by routing
//! ids computed from their signed addresses (`n333_dht::route`). A lookup asks over
//! disjoint paths started from different IP groups and takes every record any
//! holder returns; records are checked like any other, so a holder can withhold a
//! record but not change one. Lookups serve two ends: a walk from a seed address
//! finds first contacts, and a lookup of an identity finds its address record.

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

/// What a lookup is for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Why {
    /// A walk from seed addresses: every live node met is a first-contact candidate.
    Walk,
    /// An identity's address record.
    Record,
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
    pub next_id: u32,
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

    /// Looks `target` up in the DHT and takes the records its holders return (for
    /// a pinned identity this node does not hold yet, or any identity).
    pub fn find(&mut self, target: Identity) {
        let seeds = self.dht.table.closest(&target.0, 4 * K);
        self.start_lookup(Why::Record, target.0, &seeds, BTreeSet::new());
    }

    /// Walks the DHT from seed addresses (`IP:PORT`): every node of this network
    /// met on the way is a first-contact candidate of the DHT source.
    pub fn seed(&mut self, addrs: &[SocketAddr]) {
        let mut unknown = BTreeSet::new();
        let seeds: Vec<Contact> = addrs
            .iter()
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

    /// Sends each lookup's next questions; ends the finished and the late ones.
    pub(crate) fn drive_lookups(&mut self) {
        let now = self.now;
        let (ended, running): (Vec<Running>, Vec<Running>) =
            core::mem::take(&mut self.dht.lookups).into_iter().partition(|r| r.lookup.done() || now >= r.until);
        self.dht.lookups = running;
        for r in ended {
            self.log(Event::Looked { walk: r.why == Why::Walk, answered: r.lookup.answered(usize::MAX).len() });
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
        if known && shown != Some(id) {
            if let Some(r) = self.lookup_mut(lookup) {
                r.lookup.failed(path, &id);
            }
            return self.drop_conn(conn, "the node is not the identity it was listed as");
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

    /// Answers a Find with the nearest nodes this node knows and the target's
    /// address record if it holds one.
    pub(crate) fn on_find(&mut self, conn: ConnId, f: &Find) -> bool {
        let peers = self.dht.table.closest(&f.target, FOUND_PEERS).into_iter().map(|c| Peer { identity: c.id, addr: c.addr.to_string() }).collect();
        let target = Identity(f.target);
        let record = self.watch.find(&target).and_then(|(_, e)| self.journal.read(Log::Address, e.address_at));
        let items = record.map(|bytes| Item { kind: Kind::Address.number(), bytes }).into_iter().collect();
        self.send(conn, &Frame::of(Kind::Found.number(), &Found { target: f.target, peers, items }));
        true
    }

    /// A Found answering this node's Find: its nodes join the lookup, its records
    /// are checked and taken.
    pub(crate) fn on_found(&mut self, conn: ConnId, f: Found) -> bool {
        let Some(Purpose::Find { lookup, path, id, .. }) = self.conns.get(&conn).map(|c| c.purpose.clone()) else {
            return false;
        };
        let contacts: Vec<Contact> = f.peers.iter().take(FOUND_PEERS).filter_map(|p| Some(Contact::new(p.identity, socket(&p.addr)?))).collect();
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

    /// A Find connection closed: if it never answered, the contact failed.
    pub(crate) fn find_closed(&mut self, c: &Conn) {
        if let Purpose::Find { lookup, path, id, .. } = c.purpose
            && let Some(r) = self.lookup_mut(lookup)
        {
            // Failing an answered contact changes nothing (only asked ones move).
            r.lookup.failed(path, &id);
        }
        self.drive_lookups();
    }
}

/// The routing target of a sample key: its eight bytes, then zeros. A node's
/// centre is the first eight bytes of its routing id, so the nodes nearest this
/// target are those whose samples hold the key.
pub(crate) fn key_target(key: u64) -> Digest {
    let mut t = [0u8; 32];
    let (head, _) = t.split_at_mut(8);
    head.copy_from_slice(&key.to_be_bytes());
    t
}
