//! The engine: state, construction from storage, and the inputs.

use crate::command::{Command, ConnId, Event};
use crate::conn::Conn;
use crate::journal::{Journal, Log};
use crate::local::Local;
use crate::platform::Platform;
use alloc::collections::BTreeMap;
use alloc::string::String;
use alloc::vec::Vec;
use n333_crypto::Digest;
use n333_msg::Item;
use n333_roll::Watch;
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
    /// The node learns the address it states only after it started (a Tor
    /// transport's onion address): while `listen` is `None` it signs no address
    /// record, so the first one it signs names the address it is reached at.
    pub address_later: bool,
    /// The static key this node shows when it answers a sealed connection
    /// (n333-seal), stated in its records next to its address; `None` when it does
    /// not seal (the user turned sealing off).
    pub key: Option<[u8; 32]>,
    /// Whether this node dials nodes that do not seal (program default on). Off is
    /// the user's "sealed only": such a node's address is never dialled, and its
    /// leaves still arrive through the nodes that do seal. Its records say so,
    /// and nodes that do not seal do not dial it either.
    pub plain: bool,
    /// Whether this node reaches onion addresses: it dials through a Tor
    /// transport (program default off). Without one an onion address cannot be
    /// opened, and the node keeps it as no address at all.
    pub onion: bool,
    /// Serve what this node observed to archives that ask, under per-epoch caps
    /// (program default on; spec/archive.md).
    pub serve: bool,
    /// Record bytes per Items frame this node sends (program default
    /// [`FRAME_BYTES`]; a longer record goes alone). Two such frames are in memory
    /// per connection while they are written, so a board with 200 KB of heap
    /// sends one 30 KB record per frame.
    pub frame_bytes: usize,
    /// Bytes of records that arrived before their signer's and wait for it
    /// (program default [`PENDING_BYTES`]; a board keeps two).
    pub pending_bytes: usize,
    /// The tag this node's identities say (spec/stable.md 11): the user's
    /// affiliation and message (program default: none, and then nothing is sent).
    pub tag: n333_msg::Tag,
    /// Whether this node keeps, checks and passes on the tags of the identities
    /// it watches, and lists capability 8 (program default on; a board without
    /// the memory for them turns it off and is sent none).
    pub tags: bool,
}

pub use crate::accept::PENDING_BYTES;
pub use crate::outbox::FRAME_BYTES;

impl Config {
    /// The program defaults for a network of `net`-second epochs.
    #[must_use]
    pub const fn new(net: u32, listen: Option<String>, height: u8) -> Self {
        let (watch, rule) = (WATCH_PC, BASE_RULE);
        let pinned = Vec::new();
        Self {
            net,
            listen,
            pinned,
            height,
            watch,
            neighbours: 8,
            holders: 8,
            genesis: None,
            inherit_age: true,
            rule,
            address_later: false,
            key: None,
            plain: true,
            onion: false,
            serve: true,
            frame_bytes: FRAME_BYTES,
            pending_bytes: PENDING_BYTES,
            tag: n333_msg::Tag::NONE,
            tags: true,
        }
    }
}

pub(crate) use crate::contact::Joining;
pub(crate) use crate::gather::Push;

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
    /// Anchors of later presence chains, from batch records, with where each is
    /// stored and its item id (so reconciliation reads no record to list it).
    pub(crate) batches: BTreeMap<(Identity, u32), (Digest, u32, u64)>,
    /// Identities proven to have signed two contradicting records: where the proof is and its item id.
    pub(crate) duplicity: BTreeMap<Identity, (u32, u64)>,
    /// Where watched identities others can dial are (dialling reads no 30 KB record).
    pub(crate) reachable: BTreeMap<Identity, String>,
    /// The static keys the records of reachable identities name (n333-seal).
    pub(crate) keys: BTreeMap<Identity, [u8; 32]>,
    /// Where each local identity is in `locals`.
    pub(crate) local_ids: BTreeMap<Identity, usize>,
    /// The address each local identity's newest record states (re-stating it reads no record).
    pub(crate) own_addr: BTreeMap<Identity, Option<String>>,
    /// The static key each local identity's newest record states.
    pub(crate) own_key: BTreeMap<Identity, (Option<[u8; 32]>, bool)>,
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
    /// When this node last reconciled, and whether next with a plain neighbour (`heard_sealed_only`).
    pub(crate) reconciled: u64,
    pub(crate) to_plain: bool,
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
    /// The connections of this epoch by errand (measurement).
    pub(crate) opened: crate::took::Opened,
    /// What the nodes that dialled in took of this node's shares this epoch.
    pub(crate) answers: crate::answer::Answers,
    /// The budget of long presence checks, and the network's earliest epoch.
    pub(crate) checks: crate::check::Checks,
    /// What this node served to archives this epoch, and the rare rule numbers.
    pub(crate) serving: crate::share::Serving,
    /// The newest rotation or retirement of each identity that has one.
    pub(crate) turns: BTreeMap<Identity, crate::rotate::Turn>,
    /// This node's door and the identities reached through doors.
    pub(crate) doors: crate::door::Doors,
    pub(crate) moved: crate::moved::Moved,
    /// The tags taken, checked and shown, and this node's own.
    pub(crate) tags: crate::tag::TagBook,
}

impl<J: Journal, P: Platform> Engine<J, P> {
    /// An engine over `journal` at unix time `now`, with the watch table rebuilt from it.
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
            reachable: BTreeMap::new(),
            keys: BTreeMap::new(),
            local_ids: BTreeMap::new(),
            own_addr: BTreeMap::new(),
            own_key: BTreeMap::new(),
            has_file: false,
            inherited: BTreeMap::new(),
            conns: BTreeMap::new(),
            next_conn: 1,
            pushes: Vec::new(),
            joining: None,
            pending: Vec::new(),
            next_reconcile: now,
            reconciled: 0,
            to_plain: false,
            out: Vec::new(),
            refused: None,
            nb: crate::policy::Neighbours { secrets, ..Default::default() },
            dht: crate::find::Dht::default(),
            entry,
            took: crate::took::Took::default(),
            opened: crate::took::Opened::default(),
            answers: crate::answer::Answers::default(),
            checks: crate::check::Checks::default(),
            serving: crate::share::Serving::default(),
            turns: BTreeMap::new(),
            doors: crate::door::Doors::default(),
            moved: crate::moved::Moved::default(),
            tags: crate::tag::TagBook::default(),
        };
        e.load();
        e
    }

    /// Takes identities that fell out of the sample (after a restart, a new
    /// centre or a smaller K) off the table.
    pub(crate) fn trim_sample(&mut self) {
        let Self { watch, cfg, local_ids, nb, .. } = self;
        let left = watch.trim(self.epoch, |id| cfg.pinned.contains(id) || local_ids.contains_key(id) || nb.kept.contains(id));
        for e in &left {
            self.forget_entry(e);
        }
    }

    /// The identity document of a watched identity.
    pub(crate) fn inception_of(&self, id: &Identity) -> Option<Inception> {
        let (_, m) = self.watch.find(id)?;
        Inception::from_bytes(&self.journal.read(Log::Inception, m.inception_at)?)
    }

    /// Adds an identity this process holds the seed of.
    pub fn add_local(&mut self, local: Local) {
        if !self.local_ids.contains_key(&local.id) {
            self.dht.table.remove(&local.id);
            self.local_ids.insert(local.id, self.locals.len());
            self.restore_own(local.id);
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

    /// The journal, to store what the runtime makes (the chain checkpoints of a new identity).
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

    /// Takes a record given from outside the network (an import, a test, a
    /// board that reads an Items frame one record at a time): checked like one
    /// that arrived from a peer, and held like one while its signer's record is
    /// missing. Returns whether it was stored now.
    pub fn take_record(&mut self, kind: u16, bytes: Vec<u8>) -> bool {
        let stored = self.take_or_hold(Item { kind, bytes }) == crate::accept::Outcome::Stored;
        self.retry_pending();
        stored
    }

    /// A number for an incoming connection the runtime accepted.
    pub fn accept(&mut self) -> ConnId {
        self.accept_from(0)
    }

    /// An outgoing connection was established.
    pub fn connected(&mut self, conn: ConnId) {
        self.on_connected(conn);
    }

    /// The dialled connection `conn` opened sealed with a node that showed static
    /// key `key`, or plain (`None`); said before [`Self::connected`]. Once the
    /// node's Hello names an identity whose record names another key (or a key,
    /// when it answered plain), this node drops it: that is somebody between the
    /// two reading the connection (spec/stable.md 5.3).
    pub fn shown(&mut self, conn: ConnId, key: Option<[u8; 32]>) {
        if let Some(c) = self.conns.get_mut(&conn) {
            c.shown = Some(key);
        }
    }

    /// A frame arrived on `conn`.
    pub fn received(&mut self, conn: ConnId, frame: &Frame) {
        self.on_frame(conn, frame);
    }

    /// The runtime wrote to the socket of `conn` everything it was given for it.
    /// Records a connection owes go out a few frames at a time, the next ones
    /// after this call, so a runtime calls it whenever a connection's queue empties.
    pub fn flushed(&mut self, conn: ConnId) {
        self.on_flushed(conn);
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

    /// Whether `id` is one of this process's identities.
    #[must_use]
    pub fn is_local(&self, id: &Identity) -> bool {
        self.local_index(id).is_some()
    }

    /// Whether `id` may stay in the watch table past K: a pinned or local
    /// identity, or one the neighbour choice keeps (`policy::keep`).
    pub(crate) fn beyond_limit(&self, id: &Identity) -> bool {
        self.cfg.pinned.contains(id) || self.local_ids.contains_key(id) || self.nb.kept.contains(id)
    }

    /// The index of local identity `id`.
    pub(crate) fn local_index(&self, id: &Identity) -> Option<usize> {
        self.local_ids.get(id).copied()
    }
}
