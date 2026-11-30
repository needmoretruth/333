//! Where identities can be reached, and how this node dials them: the addresses
//! and static keys their records state, and the seal each dial asks for.

use crate::command::{Command, ConnId, Seal};
use crate::conn::Conn;
use crate::engine::Engine;
use crate::journal::Journal;
use crate::platform::Platform;
use alloc::string::{String, ToString};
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
        if self.is_local(&id) {
            self.own_addr.insert(id, o.body.addr.clone());
            self.own_key.insert(id, o.body.key);
        }
        // A node in "sealed only" mode keeps no address it would never dial.
        let addr = o.body.addr.clone().filter(|_| self.cfg.plain || o.body.key.is_some());
        match (addr.clone(), o.body.key) {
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
        match addr.as_deref().and_then(n333_dht::socket) {
            Some(addr) if !self.is_local(&id) => {
                self.dht.table.insert(n333_dht::Contact::new(id, addr));
            }
            _ => self.dht.table.remove(&id),
        }
        true
    }

    /// Drops what this node kept about an identity that left the table (its node
    /// stays in the DHT table: it is still a DHT node).
    pub(crate) fn forget_entry(&mut self, e: &Entry) {
        self.reachable.remove(&e.id);
        self.keys.remove(&e.id);
        self.batches.retain(|(id, _), _| *id != e.id);
        self.duplicity.remove(&e.id);
        self.nb.chosen.retain(|n| *n != e.id);
    }

    /// Where to dial `id`: the address a watched identity stated, or the one the
    /// DHT table holds it at.
    pub(crate) fn address_of(&self, id: &Identity) -> Option<String> {
        self.reachable.get(id).cloned().or_else(|| self.dht.table.get(id).map(|c| c.addr.to_string()))
    }

    /// Dials `addr` for `conn`. How the runtime seals it follows from the identity
    /// the node dialled must show: the key its record names, or that its record
    /// names none, or nothing known (an invitation, an entry source, a seed).
    pub(crate) fn connect(&mut self, addr: String, mut conn: Conn) -> ConnId {
        conn.addr = n333_dht::socket(&addr);
        let wanted = conn.purpose.wanted();
        let key = wanted.and_then(|w| self.keys.get(&w).copied());
        let stated = wanted.is_some_and(|w| self.reachable.get(&w) == Some(&addr));
        let seal = match key {
            Some(k) => Seal::Key(k),
            None if stated => Seal::Plain,
            None => Seal::Unknown,
        };
        let id = self.next_conn;
        self.next_conn += 1;
        self.conns.insert(id, conn);
        self.out.push(Command::Connect { conn: id, addr, seal });
        id
    }

    /// The static key this node states with its address: none without an address
    /// (a node nobody can dial shows nobody a key).
    pub(crate) fn stated_key(&self) -> Option<[u8; 32]> {
        self.cfg.listen.as_ref().and(self.cfg.key)
    }
}
