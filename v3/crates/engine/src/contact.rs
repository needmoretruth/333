//! Getting onto the network: the genesis, a first contact, and `333.txt`.
//!
//! The network is its genesis identity. A node is on it once it knows the genesis
//! and talks to nodes of it; any first contact will do, and an invitation
//! (`PIN@IP:PORT`) is the easiest one: the dialled node must show an identity that
//! starts with the PIN, and its Hello names the genesis. Nothing is recorded about
//! the contact. A node that makes its own genesis has made another network.
//!
//! The program holds only the hash of `333.txt` (SPEC 2.1). A node without the
//! file asks peers of its network for it and checks it; until then it publishes
//! nothing of its own.

use crate::command::{ConnId, Event};
use crate::conn::Purpose;
use crate::engine::Engine;
use crate::journal::Journal;
use crate::platform::Platform;
use alloc::vec::Vec;
use n333_msg::{Age, Ages, Ask, File, Find, is_the_file};
use n333_wire::{Frame, Identity, Kind};

/// A join in progress (through an invitation).
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Joining {
    pub addr: alloc::string::String,
    pub pin: alloc::string::String,
    pub busy: bool,
    pub last_try: u64,
    /// Tries that did not reach it, for the backoff.
    pub tries: u32,
}

/// The storage key of `333.txt` once this node holds it.
pub(crate) const FILE_KEY: &str = "file";

/// Why a join stopped.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum JoinFailure {
    /// The dialled node's identity does not start with the invitation's PIN.
    Pin,
    /// The dialled node is on another network than the one this program is for.
    Genesis,
    /// The dialled node is on no network.
    NoNetwork,
}

impl<J: Journal, P: Platform> Engine<J, P> {
    /// Makes local identity 0 the genesis of a new network. `file` must be
    /// `333.txt`: the program cannot make it.
    pub fn make_genesis(&mut self, file: &[u8]) -> bool {
        let Some(id) = self.locals.first().map(|l| l.id) else {
            return false;
        };
        if !self.keep_file(file) || self.cfg.genesis.is_some_and(|g| g != id) {
            return false;
        }
        self.set_genesis(id);
        // Signed in place even with `Config::apart`: the program that begins a
        // network (`333-nano begin`) has no loop to hand the job to and ends
        // right after, and nobody waits on the first record.
        let apart = core::mem::replace(&mut self.cfg.apart, false);
        self.publish_own();
        self.cfg.apart = apart;
        // A Tor node is watched from its first record, signed with its onion.
        self.watch.find(&id).is_some() || self.cfg.address_later && self.cfg.listen.is_none()
    }

    /// Whether this node holds `333.txt`.
    #[must_use]
    pub const fn has_file(&self) -> bool {
        self.has_file
    }

    fn set_genesis(&mut self, genesis: Identity) {
        self.genesis = Some(genesis);
        self.journal.put("genesis", &genesis.0);
    }

    /// Stores `333.txt` if `bytes` are it.
    fn keep_file(&mut self, bytes: &[u8]) -> bool {
        if !is_the_file(bytes) {
            return false;
        }
        if !self.has_file {
            self.journal.put(FILE_KEY, bytes);
            self.has_file = true;
        }
        true
    }

    /// The local identities' address records and leaves of this epoch, once the
    /// node is on a network and holds the file.
    pub(crate) fn publish_own(&mut self) {
        if self.genesis.is_some() && self.has_file {
            self.refresh_address(self.epoch);
            self.own_leaves();
        }
    }

    /// The Hello of the node an invitation named arrived: take its network.
    pub(crate) fn joined_via(&mut self, conn: ConnId, genesis: Option<Identity>, shown: Option<Identity>) {
        let failure = match genesis {
            None => Some(JoinFailure::NoNetwork),
            Some(g) if self.cfg.genesis.is_some_and(|p| p != g) || self.genesis.is_some_and(|p| p != g) => Some(JoinFailure::Genesis),
            Some(_) => None,
        };
        if let Some(f) = failure {
            self.joining = None;
            self.refused = Some(f);
            self.log(Event::Joined { accepted: false });
            return self.drop_conn(conn, "the contact is not on this network");
        }
        if let Some(g) = genesis {
            self.set_genesis(g);
        }
        self.joining = None;
        // The inviter is a contact (its Hello came before this node knew the
        // genesis); only the newcomer rule keeps the other sources asked.
        self.entry.last_contact = Some(self.now);
        self.newcomer();
        self.log(Event::Joined { accepted: true });
        // A node that seals first asks the inviter for its own address record and
        // checks the key the inviter showed against it (`key_answered`): the PIN
        // checks the identity, the record the key, so whoever answered at the
        // invitation's address in the inviter's place hears nothing more than the
        // Find, not the identities this node watches. One round trip.
        if let Some(id) = shown.filter(|_| self.cfg.key.is_some())
            && let Some(c) = self.conns.get_mut(&conn)
        {
            c.checking = true;
            return self.send(conn, &Frame::of(Kind::Find.number(), &Find { target: id.0 }));
        }
        self.greet_inviter(conn);
    }

    /// A Found came on connection `conn`: if it is the answer to the Find
    /// `joined_via` sent, the key the inviter showed is checked now against the
    /// inviter's own record, and only a connection that passes hears the rest.
    pub(crate) fn key_answered(&mut self, conn: ConnId) {
        let Some(c) = self.conns.get_mut(&conn).filter(|c| c.checking) else {
            return;
        };
        c.checking = false;
        let inviter = c.peer.as_ref().and_then(|h| h.identity);
        match inviter.and_then(|id| self.record_key(&id)) {
            Some(named) if self.shows(conn, named) => self.greet_inviter(conn),
            Some(_) => {}
            // Somebody between the two can leave the record out; the inviter has one.
            None => self.drop_conn(conn, "the node an invitation led to sent no record of itself"),
        }
    }

    /// What a new node asks and tells the node its invitation led to.
    fn greet_inviter(&mut self, conn: ConnId) {
        let ask = Ask { ages: self.cfg.inherit_age, file: !self.has_file };
        self.send(conn, &Frame::of(Kind::Ask.number(), &ask));
        self.publish_own();
        self.send_pulls(conn);
        self.start_recon(conn);
    }

    /// Asks a peer of this network for the file if this node lacks it.
    pub(crate) fn ask_file(&mut self, conn: ConnId) {
        if !self.has_file {
            self.send(conn, &Frame::of(Kind::Ask.number(), &Ask { ages: false, file: true }));
        }
    }

    pub(crate) fn on_ask(&mut self, conn: ConnId, a: Ask) -> bool {
        if a.ages {
            let ages: Vec<Age> = self.watch.iter().map(|e| Age { identity: e.id, first_seen: u64::from(e.first_seen) }).collect();
            self.answer(conn, &Frame::of(Kind::Ages.number(), &Ages { ages }));
        }
        if a.file
            && self.has_file
            && let Some(bytes) = self.journal.get(FILE_KEY)
        {
            self.answer(conn, &Frame::of(Kind::File.number(), &File { bytes }));
        }
        true
    }

    /// Seen periods: taken only from the contact an invitation named, and only when
    /// the user leaves age inheritance on.
    pub(crate) fn on_ages(&mut self, conn: ConnId, a: &Ages) -> bool {
        let from_contact = self.conns.get(&conn).is_some_and(|c| c.purpose == Purpose::Join);
        if from_contact && self.cfg.inherit_age {
            for age in a.ages.iter().filter(|x| x.first_seen <= self.epoch) {
                self.inherited.insert(age.identity, age.first_seen);
                if let Some(e) = self.watch.find_mut(&age.identity) {
                    e.first_seen = e.first_seen.min(u32::try_from(age.first_seen).unwrap_or(u32::MAX));
                }
            }
            self.save_ages();
        }
        true
    }

    pub(crate) fn on_file(&mut self, f: &File) -> bool {
        if !self.has_file && self.keep_file(&f.bytes) {
            self.publish_own();
            self.plan_pushes();
        }
        true
    }

    /// The peer's Hello names another network: say who we are and part.
    pub(crate) fn other_network(&mut self, conn: ConnId, purpose: Option<&Purpose>, other_genesis: bool) {
        if self.conns.get(&conn).is_some_and(|c| !c.hello_sent) {
            self.send_hello(conn);
        }
        if purpose == Some(&Purpose::Join) {
            self.joining = None;
            self.refused = Some(JoinFailure::Genesis);
        }
        self.drop_conn(conn, if other_genesis { "other genesis" } else { "other network" });
    }
}
