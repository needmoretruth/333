//! The engine: state, construction from storage, and the inputs.

use crate::command::{Command, ConnId, Event};
use crate::conn::Conn;
use crate::journal::{Journal, Log};
use crate::local::Local;
use crate::platform::Platform;
use alloc::collections::{BTreeMap, BTreeSet};
use alloc::string::String;
use alloc::vec::Vec;
use n333_crypto::Digest;
use n333_msg::{Address, Item, Opened, open_signed};
use n333_roll::{NONE, Watch};
use n333_rules::{BASE_RULE, epoch_at};
use n333_wire::{Frame, Identity, Inception};

/// How many identities a PC watches unless its user says otherwise (design 2.4).
pub const WATCH_PC: usize = 3_000;

/// How many identities a small device (ESP32, browser worker) watches by default.
pub const WATCH_SMALL: usize = 300;

/// How a node is set up. The user's choices and the program's defaults live here;
/// the protocol's rules do not.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Config {
    /// Epoch length in seconds; also the network's name in every Hello.
    pub net: u32,
    /// The address others dial (`host:port`), or `None` behind a router: then this
    /// node pushes its leaves and pulls what it lacks over its own connections.
    pub listen: Option<String>,
    /// Identities the user picked: always watched, pushed to first and reconciled
    /// with first (program default: none).
    pub pinned: Vec<Identity>,
    /// Batch height for identities this node makes (program default 20).
    pub height: u8,
    /// K, the most identities this node watches (program default [`WATCH_PC`]).
    pub watch: usize,
    /// How many neighbours this node keeps: the nodes it pushes its leaves to,
    /// reconciles with and asks first, pinned ones included (program default 8;
    /// the user's choice).
    pub neighbours: usize,
    /// DHT holders that also get each local identity's leaves: the dialable nodes
    /// whose routing ids are nearest the identity, where pullers look (program
    /// default 8).
    pub holders: usize,
    /// The genesis identity this program is for, or `None` for a test network that
    /// takes the genesis of its first contact (or makes its own).
    pub genesis: Option<Identity>,
    /// Start the seen periods from those of the contact an invitation named
    /// (program default on, D-99; without an invitation there is nothing to take).
    pub inherit_age: bool,
    /// The rule number this node's software writes into its records (program
    /// default [`BASE_RULE`]). Its records of other rules are refused.
    pub rule: u16,
}

impl Config {
    /// The program defaults for a network of `net`-second epochs.
    #[must_use]
    pub const fn new(net: u32, listen: Option<String>, height: u8) -> Self {
        Self { net, listen, pinned: Vec::new(), height, watch: WATCH_PC, neighbours: 8, holders: 8, genesis: None, inherit_age: true, rule: BASE_RULE }
    }
}

/// One push owed this epoch: this node's leaves to an identity whose node can be dialled.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Push {
    pub target: Identity,
    pub done: bool,
    pub busy: bool,
    pub last_try: u64,
}

/// A join in progress (through an invitation).
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Joining {
    pub addr: String,
    pub pin: String,
    pub busy: bool,
    pub last_try: u64,
    /// Tries that did not reach it, for the backoff.
    pub tries: u32,
}

/// A 333 v2 node without I/O.
///
/// The runtime feeds it time ([`Self::tick`]), connection events and frames, and
/// carries out the [`Command`]s it returns from [`Self::drain`]. Several local
/// identities share one watch table and one set of connections.
pub struct Engine<J: Journal, P: Platform> {
    pub(crate) cfg: Config,
    pub(crate) journal: J,
    pub(crate) platform: P,
    pub(crate) genesis: Option<Identity>,
    pub(crate) watch: Watch,
    pub(crate) locals: Vec<Local>,
    pub(crate) now: u64,
    pub(crate) epoch: u64,
    /// The last epoch begun in this run (none before the first tick).
    pub(crate) began: Option<u64>,
    /// The first epoch this run covers whole; an epoch whose receive window this
    /// run did not cover is excluded, never absent.
    pub(crate) ran_from: u64,
    /// Roots of later presence batches, from batch records, with where each is stored.
    pub(crate) batches: BTreeMap<(Identity, u32), (Digest, u32)>,
    /// Identities proven to have signed two contradicting records, with where the
    /// proof is stored.
    pub(crate) duplicity: BTreeMap<Identity, u32>,
    /// The watched identities that stated an address others can dial.
    pub(crate) reachable: BTreeSet<Identity>,
    /// Whether this node holds `333.txt`.
    pub(crate) has_file: bool,
    /// Seen periods taken from the contact an invitation named.
    pub(crate) inherited: BTreeMap<Identity, u64>,
    pub(crate) conns: BTreeMap<ConnId, Conn>,
    pub(crate) next_conn: ConnId,
    pub(crate) pushes: Vec<Push>,
    pub(crate) joining: Option<Joining>,
    pub(crate) pending: Vec<Item>,
    pub(crate) next_reconcile: u64,
    pub(crate) out: Vec<Command>,
    pub(crate) refused: Option<crate::contact::JoinFailure>,
    /// The neighbour set (program default policy).
    pub(crate) nb: crate::policy::Neighbours,
    /// The DHT routing table and the lookups under way.
    pub(crate) dht: crate::find::Dht,
    /// Entry sources and first contacts.
    pub(crate) entry: crate::entry::Entry,
    /// The peers that took a local leaf this epoch (status only).
    pub(crate) took: crate::took::Took,
}

impl<J: Journal, P: Platform> Engine<J, P> {
    /// An engine over `journal` at unix time `now`, with the watch table rebuilt
    /// from it.
    pub fn new(cfg: Config, journal: J, mut platform: P, now: u64) -> Self {
        let epoch = epoch_at(now, cfg.net);
        let (watch, genesis) = (Watch::new(cfg.watch, epoch), cfg.genesis);
        let secrets = (0..=crate::policy::SECRET_SLOTS).map(|_| platform.random()).collect();
        let entry = crate::entry::Entry::new(platform.random(), now);
        let mut e = Self {
            cfg,
            journal,
            platform,
            genesis,
            watch,
            locals: Vec::new(),
            now,
            epoch,
            began: None,
            ran_from: epoch + 1,
            batches: BTreeMap::new(),
            duplicity: BTreeMap::new(),
            reachable: BTreeSet::new(),
            has_file: false,
            inherited: BTreeMap::new(),
            conns: BTreeMap::new(),
            next_conn: 1,
            pushes: Vec::new(),
            joining: None,
            pending: Vec::new(),
            next_reconcile: now,
            out: Vec::new(),
            refused: None,
            nb: crate::policy::Neighbours { secrets, ..Default::default() },
            dht: crate::find::Dht::default(),
            entry,
            took: crate::took::Took::default(),
        };
        e.load();
        e
    }

    pub(crate) fn set_address(&mut self, o: &Opened<Address>, at: u32) -> bool {
        let Some(id) = o.body.identity() else {
            return false;
        };
        let Some((_, m)) = self.watch.find(&id) else {
            return false;
        };
        if let Some(old) = self.address_record(m.address_at)
            && old.epoch >= o.body.epoch
        {
            return false;
        }
        if let Some(m) = self.watch.find_mut(&id) {
            m.address_at = at;
        }
        if o.body.addr.is_some() {
            self.reachable.insert(id);
        } else {
            self.reachable.remove(&id);
        }
        match o.body.addr.as_deref().and_then(n333_dht::socket) {
            Some(addr) if self.local_index(&id).is_none() => {
                self.dht.table.insert(n333_dht::Contact::new(id, addr));
            }
            _ => self.dht.table.remove(&id),
        }
        true
    }

    pub(crate) fn address_record(&self, at: u32) -> Option<Address> {
        if at == NONE {
            return None;
        }
        let bytes = self.journal.read(Log::Address, at)?;
        open_signed::<Address>(&bytes).ok().map(|o| o.body)
    }

    /// The dialable address of a watched identity, if it stated one.
    pub(crate) fn address_of(&self, id: &Identity) -> Option<String> {
        let (_, m) = self.watch.find(id)?;
        self.address_record(m.address_at)?.addr
    }

    /// The identity document of a watched identity.
    pub(crate) fn inception_of(&self, id: &Identity) -> Option<Inception> {
        let (_, m) = self.watch.find(id)?;
        Inception::from_bytes(&self.journal.read(Log::Inception, m.inception_at)?)
    }

    /// Adds an identity this process holds the seed of.
    pub fn add_local(&mut self, local: Local) {
        if !self.locals.iter().any(|l| l.id == local.id) {
            self.dht.table.remove(&local.id);
            self.locals.push(local);
            self.recenter();
        }
    }

    /// The local identities.
    #[must_use]
    pub fn locals(&self) -> &[Local] {
        &self.locals
    }

    /// The genesis identity of this node's network, once it has one.
    #[must_use]
    pub const fn genesis(&self) -> Option<Identity> {
        self.genesis
    }

    /// The watch table (for status and measurement).
    #[must_use]
    pub const fn watch(&self) -> &Watch {
        &self.watch
    }

    /// The journal (for measurement and the runtime's own records).
    pub const fn journal(&self) -> &J {
        &self.journal
    }

    /// The journal, to store what the runtime makes (the upper tree of a new identity).
    pub const fn journal_mut(&mut self) -> &mut J {
        &mut self.journal
    }

    /// Gives the journal back, to start a new engine over it (a restart).
    pub fn into_journal(self) -> J {
        self.journal
    }

    /// Starts joining the network through the node at `addr` whose identity text
    /// starts with `pin`.
    pub fn join(&mut self, addr: String, pin: String) {
        self.joining = Some(Joining { addr, pin, busy: false, last_try: 0, tries: 0 });
    }

    /// The way out just opened (a Tor transport became ready): the node dials its
    /// invitation and its first contacts again now instead of after its backoff,
    /// since every try before went nowhere.
    pub fn transport_ready(&mut self) {
        if let Some(j) = self.joining.as_mut() {
            (j.last_try, j.tries) = (0, 0);
        }
        (self.entry.next_round, self.entry.rounds) = (self.now, 0);
    }

    /// Whether a join is still under way.
    #[must_use]
    pub const fn joining(&self) -> bool {
        self.joining.is_some()
    }

    /// Takes a record given from outside the network (an import, a test):
    /// checked like one that arrived from a peer. Returns whether it was stored.
    pub fn take_record(&mut self, kind: u16, bytes: Vec<u8>) -> bool {
        self.take(&Item { kind, bytes }) == crate::accept::Outcome::Stored
    }

    /// A number for an incoming connection the runtime accepted.
    pub fn accept(&mut self) -> ConnId {
        let id = self.next_conn;
        self.next_conn += 1;
        self.conns.insert(id, Conn::inbound());
        id
    }

    /// An outgoing connection was established.
    pub fn connected(&mut self, conn: ConnId) {
        self.on_connected(conn);
    }

    /// A frame arrived on `conn`.
    pub fn received(&mut self, conn: ConnId, frame: &Frame) {
        self.on_frame(conn, frame);
    }

    /// A connection closed (or could not be opened).
    pub fn closed(&mut self, conn: ConnId) {
        self.on_closed(conn);
    }

    /// The commands produced since the last call.
    pub fn drain(&mut self) -> Vec<Command> {
        core::mem::take(&mut self.out)
    }

    pub(crate) fn log(&mut self, event: Event) {
        self.out.push(Command::Log(event));
    }

    pub(crate) fn send(&mut self, conn: ConnId, frame: &Frame) {
        self.out.push(Command::Send { conn, bytes: frame.to_bytes(), delay_ms: 0 });
    }

    pub(crate) fn close(&mut self, conn: ConnId) {
        self.out.push(Command::Close { conn });
    }

    pub(crate) fn connect(&mut self, addr: String, mut conn: Conn) -> ConnId {
        conn.addr = n333_dht::socket(&addr);
        let id = self.next_conn;
        self.next_conn += 1;
        self.conns.insert(id, conn);
        self.out.push(Command::Connect { conn: id, addr });
        id
    }

    /// Whether `id` is one of this process's identities.
    #[must_use]
    pub fn is_local(&self, id: &Identity) -> bool {
        self.local_index(id).is_some()
    }

    /// Whether `id` may go into the watch table past K (a pinned or local identity).
    pub(crate) fn beyond_limit(&self, id: &Identity) -> bool {
        self.cfg.pinned.contains(id) || self.local_index(id).is_some()
    }

    /// Whether the watch table has room for `id`.
    pub(crate) fn room_for(&self, id: &Identity) -> bool {
        self.watch.len() < self.watch.limit() || self.beyond_limit(id)
    }

    /// The index of local identity `id`.
    pub(crate) fn local_index(&self, id: &Identity) -> Option<usize> {
        self.locals.iter().position(|l| l.id == *id)
    }
}
