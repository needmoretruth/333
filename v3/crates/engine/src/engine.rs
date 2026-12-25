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
use n333_msg::Item;
use n333_roll::Watch;
use n333_rules::epoch_at;
use n333_wire::{Frame, Identity, Inception};

pub use crate::config::{Config, HISTORY_STANDARD, RELEASED_SWITCH, Switch, WATCH_PC, WATCH_SMALL};

pub(crate) use crate::contact::Joining;
pub(crate) use crate::gather::Push;

/// A 333 v3 node without I/O.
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
    /// The names prayed for without their keys (`crate::guest`).
    pub(crate) guests: BTreeMap<Identity, crate::guest::Guest>,
    /// The watched nodes of a pinned or local identity that are neither
    /// (`crate::nodes`): kept past K like those.
    pub(crate) kin: BTreeSet<Identity>,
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
    /// The newest recovery or retirement of each identity that has one.
    pub(crate) turns: BTreeMap<Identity, crate::rotate::Turn>,
    /// The crossings taken, by the new name, while it is watched.
    pub(crate) crossings: BTreeMap<Identity, crate::cross::Crossed>,
    /// The nodes told of this node's moves to a new name in this run.
    pub(crate) told: BTreeSet<Identity>,
    /// The switch the release (or the node's setting) names, before any
    /// collision proof ([`crate::raise`]).
    pub(crate) given_switch: Option<crate::Switch>,
    /// The collision proof held against each family that fell, the earliest.
    pub(crate) fallen: BTreeMap<(n333_wire::Kind, n333_crypto::Family), crate::raise::Fallen>,
    /// The crossings made ahead, by the name that moves (`None`: one could
    /// not be made).
    pub(crate) made: BTreeMap<Identity, Option<crate::making::Ready>>,
    /// The records being signed on another thread (`crate::apart`).
    pub(crate) apart: crate::apart::Apart,
    /// This node's door and the identities reached through doors.
    pub(crate) doors: crate::door::Doors,
    pub(crate) moved: crate::moved::Moved,
    /// The tags taken, checked and shown, and this node's own.
    pub(crate) tags: crate::tag::TagBook,
}

impl<J: Journal, P: Platform> Engine<J, P> {
    /// An engine over `journal` at unix time `now`, with the watch table rebuilt from it.
    #[allow(clippy::too_many_lines, reason = "one line per field of the engine")]
    pub fn new(cfg: Config, journal: J, mut platform: P, now: u64) -> Self {
        let epoch = epoch_at(now, cfg.net);
        let (watch, genesis) = (Watch::new(cfg.watch, epoch), cfg.genesis);
        let secrets = (0..=crate::policy::SECRET_SLOTS).map(|_| platform.random()).collect();
        let entry = crate::entry::Entry::new(platform.random(), now);
        let given_switch = cfg.switch;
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
            guests: BTreeMap::new(),
            kin: BTreeSet::new(),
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
            crossings: BTreeMap::new(),
            told: BTreeSet::new(),
            given_switch,
            fallen: BTreeMap::new(),
            made: BTreeMap::new(),
            apart: crate::apart::Apart::default(),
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
        let Self { watch, cfg, local_ids, guests, kin, nb, .. } = self;
        let left = watch.trim(self.epoch, |id| {
            cfg.pinned.contains(id) || local_ids.contains_key(id) || guests.contains_key(id) || kin.contains(id) || nb.kept.contains(id)
        });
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
        let local = self.reopen_crossed(local);
        // Made once, when the identity comes (`Local::bridge_commitments`).
        let _ = local.bridge_commitments();
        if !self.local_ids.contains_key(&local.id) {
            self.dht.table.remove(&local.id);
            self.local_ids.insert(local.id, self.locals.len());
            self.restore_own(local.id);
            self.locals.push(local);
            self.recenter();
            self.refresh_kin();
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

    /// The platform, for a runtime that reads what it measured
    /// ([`Platform::step`]).
    pub const fn platform_mut(&mut self) -> &mut P {
        &mut self.platform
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

    /// The scheme and key `id` signs with now, as this node has followed its
    /// turns (each recovery and crossing proven by all its bridges): for a
    /// module that checks what an identity signed outside the network, as an
    /// archive's heads and snapshots. The scheme comes with the key, because
    /// whoever breaks one scheme's hash forges its signatures under any key
    /// bytes. `None` for an identity unknown, retired, or left on a retired
    /// suite.
    #[must_use]
    pub fn key_now(&self, id: &Identity) -> Option<(u8, n333_crypto::PublicKey)> {
        let (key, suite) = self.signing_key(id, &self.inception_of(id)?)?;
        let scheme = suite.scheme().number();
        (!self.scheme_retired(scheme)).then_some((scheme, key))
    }

    /// Whether this node knows that `id` was retired: no key speaks for it again.
    #[must_use]
    pub fn is_retired(&self, id: &Identity) -> bool {
        self.turns.get(id).is_some_and(|t| t.head.is_none())
    }

    /// Whether `id` is one of this process's identities.
    #[must_use]
    pub fn is_local(&self, id: &Identity) -> bool {
        self.local_index(id).is_some()
    }

    /// The index of local identity `id`.
    pub(crate) fn local_index(&self, id: &Identity) -> Option<usize> {
        self.local_ids.get(id).copied()
    }
}
