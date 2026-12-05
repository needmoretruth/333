//! Doors (spec/entry.md section 11): how a node behind a router that opened no
//! port is reached anyway. It holds a connection open to a node others can dial
//! and states that node's address in its record with capability 7; a dialler asks
//! that node to introduce it, and both sides dial each other at once from the
//! ports the door node saw (a TCP simultaneous open, which most home routers let
//! through). The runtime does the sockets; the engine decides what a record states
//! and how a dial to a door goes out.
//!
//! A door address is never the node's own: it does not enter the DHT table (the
//! routing id would be the door's), a node dialled through it is no DHT contact,
//! and no meeting point is given it.

use crate::engine::Engine;
use crate::journal::Journal;
use crate::platform::Platform;
use alloc::collections::BTreeSet;
use alloc::string::String;
use alloc::vec::Vec;
use n333_msg::{Address, Offer};
use n333_wire::{CAP_DOOR, Identity};

/// The most door candidates handed to the runtime at once.
const CANDIDATES: usize = 8;

/// This node's door, and the identities others reach through theirs.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct Doors {
    /// The address of the node holding this node's door, while one is open.
    pub own: Option<String>,
    /// Watched identities whose newest record states a door, not their own address.
    pub through: BTreeSet<Identity>,
    /// The runtime is still asking the router for a port or opening a door: no
    /// record is signed meanwhile, or one without an address would stand for the
    /// whole epoch (one record an epoch).
    pub hold: bool,
}

/// Whether record `a` states a door rather than the node's own address.
pub(crate) fn is_door(a: &Address) -> bool {
    a.offers.iter().any(|o| o.cap == CAP_DOOR)
}

impl<J: Journal, P: Platform> Engine<J, P> {
    /// Says which node holds this node's door (`None`: none is open). Used only
    /// while the node has no address of its own; like a new address, a new door
    /// reaches the record at the next epoch when this one's record stated another.
    pub fn set_door(&mut self, door: Option<String>) {
        self.doors.own = door;
    }

    /// Holds back the address record while the runtime still finds out where this
    /// node can be dialled (a router's port, a door), for a few seconds after start.
    pub fn hold_address(&mut self, hold: bool) {
        self.doors.hold = hold;
    }

    /// The address (or door) the first local identity's newest record states.
    #[must_use]
    pub fn stated_address(&self) -> Option<String> {
        let id = self.locals.first()?.id;
        self.own_addr.get(&id)?.clone()
    }

    /// The door this node states while it has no address of its own.
    #[must_use]
    pub fn door(&self) -> Option<&str> {
        self.doors.own.as_deref().filter(|_| self.cfg.listen.is_none())
    }

    /// Nodes that could hold this node's door: identities with an address of their
    /// own (not a door, not an onion) and the key their record names, neighbours
    /// first. The runtime tries them in this order.
    #[must_use]
    pub fn door_candidates(&self) -> Vec<(String, Option<[u8; 32]>)> {
        let direct = |id: &Identity| !self.is_local(id) && !self.doors.through.contains(id);
        let usable = |a: &String| n333_dht::socket(a).is_some();
        let first = self.nb.chosen.iter().filter(|id| direct(id));
        let rest = self.reachable.keys().filter(|id| direct(id) && !self.nb.chosen.contains(id));
        let mut out: Vec<(String, Option<[u8; 32]>)> = Vec::new();
        for id in first.chain(rest) {
            if let Some(a) = self.reachable.get(id).filter(|a| usable(a) && !out.iter().any(|(o, _)| o == *a)) {
                out.push((a.clone(), self.keys.get(id).copied()));
            }
            if out.len() == CANDIDATES {
                break;
            }
        }
        out
    }

    /// The address local identity `local`'s record states: the node's own, or
    /// for the first identity its door. Only the first identity has a door: a
    /// dialler asks the door for the identity it holds it for.
    pub(crate) fn stated_addr(&self, local: usize) -> Option<String> {
        self.cfg.listen.clone().or_else(|| self.doors.own.clone().filter(|_| local == 0))
    }

    /// What local identity `local`'s record offers: the first identity's offers
    /// (`Self::offers`), and capability 7 when its address is a door.
    pub(crate) fn offers_of(&self, local: usize) -> Vec<Offer> {
        if local != 0 {
            return Vec::new();
        }
        let mut out = self.offers();
        if self.door().is_some() {
            out.push(Offer { cap: CAP_DOOR, epochs: 0 });
        }
        out
    }

    /// Notes whether `id`'s newest record states a door.
    pub(crate) fn note_door(&mut self, id: Identity, door: bool) {
        if door {
            self.doors.through.insert(id);
        } else {
            self.doors.through.remove(&id);
        }
    }

    /// The identity a dial to `addr` for `wanted` goes through a door for, if the
    /// identity's record states `addr` as its door.
    pub(crate) fn door_of(&self, wanted: Option<Identity>, addr: &str) -> Option<Identity> {
        wanted.filter(|w| self.doors.through.contains(w) && self.reachable.get(w).is_some_and(|a| a == addr))
    }
}
