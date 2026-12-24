//! Where identities can be reached, and how this node dials them: the addresses
//! and static keys their records state, and the seal each dial asks for.

use crate::command::{Command, ConnId, Seal};
use crate::conn::Conn;
use crate::engine::Engine;
use crate::journal::Journal;
use crate::platform::Platform;
use alloc::string::{String, ToString};
use alloc::vec::Vec;
use n333_msg::{Address, Opened};
use n333_roll::{Entry, NONE};
use n333_wire::Identity;

impl<J: Journal, P: Platform> Engine<J, P> {
    /// Notes the newest address record of a watched identity, stored at `at`
    /// with item id `key`: where it is, its epoch and key, and the address. An
    /// identity whose new key fell beyond the sample's reach leaves the table.
    /// Returns whether the record was newer than the one held.
    pub(crate) fn set_address(&mut self, o: &Opened<Address>, at: u32, key: u64) -> bool {
        let Some(id) = o.body.identity() else {
            return false;
        };
        let Some((_, m)) = self.watch.find(&id) else {
            return false;
        };
        if m.stated != NONE && u64::from(m.stated) >= o.body.epoch {
            return false;
        }
        if let Some(m) = self.watch.find_mut(&id) {
            m.address_at = at;
        }
        if !self.watch.restate(&id, key, o.body.epoch, self.beyond_limit(&id)) {
            if let Some(e) = self.watch.remove(&id) {
                self.forget_entry(&e);
            }
            return true;
        }
        // A where record follows one address record: a newer one states the address.
        self.moved.held.remove(&id);
        if self.is_local(&id) {
            self.own_addr.insert(id, o.body.addr.clone());
            self.own_key.insert(id, (o.body.key, o.body.only));
        }
        self.serving.note(id, &o.body, self.local_ids.contains_key(&id));
        let door = crate::door::is_door(&o.body);
        self.note_door(id, door);
        // A node holding the door of `id` does not dial it there: it would be
        // asking itself.
        let own_door = door && o.body.addr.is_some() && o.body.addr == self.cfg.listen;
        let addr = o.body.addr.clone().filter(|a| self.gets_through(a, o.body.key.is_some(), o.body.only) && !own_door);
        self.note_reach(id, addr, o.body.key, door);
        let open: Vec<ConnId> =
            self.conns.iter().filter(|(_, c)| c.shown.is_some() && c.peer.as_ref().and_then(|h| h.identity) == Some(id)).map(|(k, _)| *k).collect();
        for conn in open {
            let _ = self.shows(conn, o.body.key);
        }
        true
    }

    /// What local identity `id`'s stored address record states, once it is added
    /// as local: the node loads its records before its identities, so without
    /// this a restart compared the address, key and offers with nothing and signed
    /// a new address record, a new sample key every restart (until 2026-12-05).
    pub(crate) fn restore_own(&mut self, id: Identity) {
        let Some((_, m)) = self.watch.find(&id).filter(|(_, m)| m.stated != NONE) else {
            return;
        };
        let Some(o) = self.journal.read(crate::journal::Log::Address, m.address_at).and_then(|b| n333_msg::open_signed::<Address>(&b).ok()) else {
            return;
        };
        self.own_addr.insert(id, o.body.addr.clone());
        self.own_key.insert(id, (o.body.key, o.body.only));
        self.serving.note(id, &o.body, true);
    }

    /// Keeps where `id` is dialled (`addr`, `None`: nowhere this node gets
    /// through, nor for a name that crossed) and its key; a node at its own address joins the DHT table, one
    /// behind a door does not (the door's address would give it the door's routing id).
    pub(crate) fn note_reach(&mut self, id: Identity, addr: Option<String>, key: Option<[u8; 32]>, door: bool) {
        // A name that crossed is dialled by its new one (`Engine::redirect`).
        let addr = addr.filter(|_| !self.crossed_from(&id));
        let socket = addr.as_deref().and_then(n333_dht::socket);
        match (addr, key) {
            (Some(a), key) => {
                self.reachable.insert(id, a);
                match key {
                    Some(k) => self.keys.insert(id, k),
                    None => self.keys.remove(&id),
                };
            }
            (None, _) => {
                self.reachable.remove(&id);
                self.keys.remove(&id);
            }
        }
        match socket {
            Some(addr) if !self.is_local(&id) && !door => {
                self.dht.table.insert(n333_dht::Contact::new(id, addr));
            }
            _ => self.dht.table.remove(&id),
        }
    }

    /// The static key the newest address record of `id` names (`Some(None)`: it
    /// names none); `None` when this node holds no record of it.
    pub(crate) fn record_key(&self, id: &Identity) -> Option<Option<[u8; 32]>> {
        let (_, m) = self.watch.find(id)?;
        let bytes = self.journal.read(crate::journal::Log::Address, m.address_at)?;
        n333_msg::open_signed::<Address>(&bytes).ok().map(|o| o.body.key)
    }

    /// Whether the node on dialled connection `conn` showed `named`, the static
    /// key the record of the identity its Hello names names (`None`: no key, so a
    /// plain connection); drops the connection if not. A node that seals checks it
    /// on every connection it dialled without knowing the key (an invitation, a
    /// seed, a DHT answer): a node whose record names a key and that showed
    /// another, or answered plain, is not reached directly, and whoever answered in
    /// its place reads all that crosses. Whether it passed (a dropped connection
    /// stays until the runtime closes it, unchecked).
    pub(crate) fn shows(&mut self, conn: ConnId, named: Option<[u8; 32]>) -> bool {
        let Some(c) = self.conns.get(&conn) else {
            return false;
        };
        if self.cfg.key.is_none() || c.shown.is_none_or(|shown| shown == named) {
            return true;
        }
        if let Some(c) = self.conns.get_mut(&conn) {
            (c.shown, c.checking) = (None, false);
        }
        self.drop_conn(conn, "the node did not show the key its record names");
        false
    }

    /// Drops what this node kept about an identity that left the table (its node
    /// stays in the DHT table: it is still a DHT node).
    pub(crate) fn forget_entry(&mut self, e: &Entry) {
        self.reachable.remove(&e.id);
        self.keys.remove(&e.id);
        self.doors.through.remove(&e.id);
        self.moved.held.remove(&e.id);
        self.serving.forget(&e.id);
        self.batches.retain(|(id, _), _| *id != e.id);
        self.duplicity.remove(&e.id);
        self.nb.chosen.retain(|n| *n != e.id);
        // A retirement is kept for good; a rotation comes again with the address.
        if self.turns.get(&e.id).is_some_and(|t| t.head.is_some()) {
            self.turns.remove(&e.id);
        }
    }

    /// Where to dial `id`: the address a watched identity stated, or the one the
    /// DHT table holds it at.
    pub(crate) fn address_of(&self, id: &Identity) -> Option<String> {
        self.reachable.get(id).cloned().or_else(|| self.dht.table.get(id).map(|c| c.addr.to_string()))
    }

    /// How to dial watched identity `id` for something beside this node (a letter
    /// carried to it, spec/messages.md): the address its record states, the key it
    /// must show, and `id` itself when that address is a door. `None` when this
    /// node does not know, when `id` is its own, or when it does not seal.
    #[must_use]
    pub fn way_to(&self, id: &Identity) -> Option<(String, Seal, Option<Identity>)> {
        let addr = self.reachable.get(id).filter(|_| !self.is_local(id))?;
        let key = self.keys.get(id)?;
        Some((addr.clone(), Seal::Key(*key), self.door_of(Some(*id), addr)))
    }

    /// Dials `addr` for `conn`. How the runtime seals it follows from the identity
    /// the node dialled must show: the key its record names, or that its record
    /// names none, or nothing known (an invitation, an entry source, a seed).
    pub(crate) fn connect(&mut self, addr: String, mut conn: Conn) -> ConnId {
        let wanted = conn.purpose.wanted();
        let door = self.door_of(wanted, &addr);
        // Through a door the node answers from elsewhere: no DHT contact at `addr`.
        conn.addr = n333_dht::socket(&addr).filter(|_| door.is_none());
        let key = wanted.and_then(|w| self.keys.get(&w).copied());
        let stated = wanted.is_some_and(|w| self.reachable.get(&w) == Some(&addr));
        let seal = match key {
            Some(k) => Seal::Key(k),
            None if stated => Seal::Plain,
            None => Seal::Unknown,
        };
        let id = self.next_conn;
        self.next_conn += 1;
        self.opened.note(&conn.purpose);
        self.conns.insert(id, conn);
        self.out.push(Command::Connect { conn: id, addr, seal, door });
        id
    }

    /// Whether this node can get through to an address whose record names a key
    /// or none and says or not that it seals only. It keeps no other: a node that
    /// seals only dials no plain node, one that does not seal is turned away by a
    /// node that seals only, and an onion address takes a Tor transport. Each
    /// address it kept and could not reach would cost it a dial in vain every round
    /// it picked it as a neighbour or a path, and leave it with fewer that answer.
    pub(crate) fn gets_through(&self, addr: &str, key: bool, only: bool) -> bool {
        let onion = addr.rsplit_once(':').is_some_and(|(host, _)| host.ends_with(".onion"));
        (self.cfg.plain || key) && (self.cfg.key.is_some() || !only) && (self.cfg.onion || !onion)
    }

    /// Whether `id`'s record told this node it cannot get through to it: the
    /// record is known and left no address (`Self::gets_through`).
    pub(crate) fn known_unreachable(&self, id: &Identity) -> bool {
        !self.reachable.contains_key(id) && self.watch.find(id).is_some_and(|(_, m)| m.stated != NONE)
    }

    /// Whether local identity `local`'s address record says this node seals only.
    pub(crate) fn states_only(&self, local: usize) -> bool {
        !self.cfg.plain && self.stated_key(local).is_some()
    }

    /// The static key local identity `local`'s record states with its address (or
    /// its door: the node answers the dial that follows the introduction): none
    /// without one (a node nobody can dial shows nobody a key).
    pub(crate) fn stated_key(&self, local: usize) -> Option<[u8; 32]> {
        self.stated_addr(local).and(self.cfg.key)
    }
}
