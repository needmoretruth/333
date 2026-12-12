//! Where records (spec/sample.md 2, stable.md 7): an identity whose address (or
//! door) changed and nothing else states the new one in a where record, not a new
//! address record.
//!
//! The address record's item id is the identity's sample key. A new address
//! record moves the identity into other nodes' samples, where every node that
//! samples it takes the 30 KB record: with 1% of the running nodes changing
//! address an epoch that was 26 of the 29 records a node took an epoch at
//! K = 3,000. It also left the tables that had watched it, so its age there
//! (`policy::age`) started again at 0 while an attacker's identities that never
//! move kept theirs. A where record keeps the key, so the identity keeps its place
//! and its age. A node needs the address only when it dials, so the where record
//! goes only to the identity's neighbours and holders (its pushes), and a node
//! whose dial failed asks a holder of the key for it. Held in memory only: after
//! a restart a failed dial fetches it again.

use crate::accept::Outcome;
use crate::command::ConnId;
use crate::conn::{Conn, Purpose};
use crate::engine::Engine;
use crate::find::key_target;
use crate::journal::{Journal, Log};
use crate::platform::Platform;
use alloc::collections::{BTreeMap, BTreeSet};
use alloc::vec::Vec;
use n333_crypto::domain;
use n333_msg::{Address, Find, Item, Where, open_canonical, open_signed};
use n333_roll::NONE;
use n333_wire::{Frame, Identity, Kind};

/// Where records fetched in one epoch at most (program default): each is a
/// connection and up to 30 KB.
const FETCH_MAX: usize = 8;

/// The where records this node holds and fetches.
#[derive(Clone, Debug, Default)]
pub(crate) struct Moved {
    /// The newest where record of each watched identity that has one, with its
    /// epoch; dropped with the address record it follows.
    pub held: BTreeMap<Identity, (u64, Vec<u8>)>,
    /// Identities whose where record was asked for this epoch.
    pub asked: BTreeSet<Identity>,
    /// Holders dialled for a where record, each with the identity it is asked for.
    pub via: BTreeMap<Identity, Identity>,
}

impl<J: Journal, P: Platform> Engine<J, P> {
    /// Checks and keeps a where record, and dials the identity at its address from now on.
    pub(crate) fn take_where(&mut self, bytes: &[u8]) -> Outcome {
        let Ok(o) = open_canonical::<Where>(bytes) else {
            return Outcome::Refused("malformed where");
        };
        let w = o.body;
        let Some((_, m)) = self.watch.find(&w.identity) else {
            return Outcome::Refused("where of an identity not watched");
        };
        let fits = m.stated != NONE && w.follows == m.key && w.epoch > u64::from(m.stated) && w.epoch <= self.epoch + 1;
        if !fits || !self.rule_known(w.rule) {
            return Outcome::Refused("where fails its checks");
        }
        if self.moved.held.get(&w.identity).is_some_and(|(e, _)| *e >= w.epoch) {
            return Outcome::Known;
        }
        let Some((signer, suite)) = self.inception_of(&w.identity).and_then(|inc| self.signing_key(&w.identity, &inc)) else {
            return Outcome::Refused("where fails its checks");
        };
        match self.signed_by(&signer, suite, domain::REC_WHERE, &o.signed) {
            None => return Outcome::Pending,
            Some(false) => return Outcome::Refused("where signature"),
            Some(true) => {}
        }
        self.moved.held.insert(w.identity, (w.epoch, bytes.to_vec()));
        self.dial_at(w.identity, w.addr);
        Outcome::Stored
    }

    /// Dials `id` at `addr` from now on, with the static key, mode and door of
    /// its address record.
    fn dial_at(&mut self, id: Identity, addr: alloc::string::String) {
        let Some((_, m)) = self.watch.find(&id) else {
            return;
        };
        let Some(a) = self.journal.read(Log::Address, m.address_at).and_then(|b| open_signed::<Address>(&b).ok()).map(|o| o.body) else {
            return;
        };
        if self.is_local(&id) {
            self.own_addr.insert(id, Some(addr.clone()));
        }
        let door = crate::door::is_door(&a);
        let own_door = door && self.cfg.listen.as_ref() == Some(&addr);
        let addr = Some(addr).filter(|x| self.gets_through(x, a.key.is_some(), a.only) && !own_door);
        self.note_reach(id, addr, a.key, door);
    }

    /// Signs a where record for local identity `local` when only its address
    /// changed since its address record: `None` when it is not only a move (no
    /// address before or now: the address record changes), else whether it signed
    /// (one an epoch, and none in the epoch of the address record it follows).
    pub(crate) fn sign_where(&mut self, local: usize, id: Identity, epoch: u64) -> Option<bool> {
        let addr = self.stated_addr(local)?;
        self.own_addr.get(&id)?.as_ref()?;
        let (_, m) = self.watch.find(&id)?;
        let follows = m.key;
        if epoch <= u64::from(m.stated) || self.moved.held.get(&id).is_some_and(|(e, _)| *e >= epoch) {
            return Some(false);
        }
        let w = Where { rule: self.cfg.rule, epoch, identity: id, follows, addr };
        let bytes = self.sign_record(local, domain::REC_WHERE, &w)?;
        Some(self.take(&Item { kind: Kind::Where.number(), bytes }) == Outcome::Stored)
    }

    /// The where record of `id` held, as an item to send.
    pub(crate) fn where_item(&self, id: &Identity, since: u64) -> Option<Item> {
        let (_, bytes) = self.moved.held.get(id).filter(|(e, _)| *e >= since)?;
        Some(Item { kind: Kind::Where.number(), bytes: bytes.clone() })
    }

    /// A dial to watched identity `id` failed: asks a holder of its sample key
    /// for its where record (it may have moved), once an epoch.
    pub(crate) fn fetch_where(&mut self, id: Identity) {
        if self.is_local(&id) || self.moved.asked.len() >= FETCH_MAX || self.moved.asked.contains(&id) {
            return;
        }
        let Some(key) = self.watch.find(&id).map(|(_, m)| m.key) else {
            return;
        };
        let holder = self.holders(&key_target(key), crate::find::FOUND_PEERS).into_iter().find(|h| *h != id && !self.moved.via.contains_key(h));
        let Some((holder, addr)) = holder.and_then(|h| Some((h, self.address_of(&h)?))) else {
            return;
        };
        self.moved.asked.insert(id);
        self.moved.via.insert(holder, id);
        self.connect(addr, Conn::outbound(0, Purpose::Ask(holder)));
    }

    /// On a connection to `peer` dialled for a where record: asks for it (the
    /// Found carries the identity's records, `on_find`).
    pub(crate) fn ask_where(&mut self, conn: ConnId, peer: Identity) {
        if let Some(id) = self.moved.via.remove(&peer) {
            self.send(conn, &Frame::of(Kind::Find.number(), &Find { target: id.0 }));
        }
    }

    /// At an epoch's start: the next epoch may ask again.
    pub(crate) fn renew_fetches(&mut self) {
        self.moved.asked.clear();
        self.moved.via.clear();
    }
}
