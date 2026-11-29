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
use n333_msg::{Address, Opened, open_signed};
use n333_roll::{NONE, Roll};
use n333_rules::{Ring, Rules, epoch_at};
use n333_wire::{Frame, Identity, Inception};

/// How a node is set up. The user's choices live here; the protocol's do not.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Config {
    /// Epoch length in seconds; also the network's name in every Hello.
    pub net: u32,
    /// The address others dial (`host:port`), or `None` behind a router: then this
    /// node goes to its verifiers, and its provers come to it or it goes to them.
    pub listen: Option<String>,
    /// Members the user wants to reconcile with first, whatever the default peer
    /// policy would pick (program default: none).
    pub pinned: Vec<Identity>,
    /// Batch height for identities this node makes (program default 20).
    pub height: u8,
}

/// One meeting owed in the current epoch: a presentation (a local prover goes to a
/// verifier) or an ask (a local verifier behind a router goes to a dialable prover).
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Duty {
    /// Index of the local identity.
    pub local: usize,
    /// The verifier (for a presentation) or the prover (for an ask).
    pub other: Identity,
    /// The epoch.
    pub epoch: u64,
    /// Done: presented, or presence received.
    pub done: bool,
    /// A connection for it is open.
    pub busy: bool,
    /// When it was last tried.
    pub last_try: u64,
}

/// A join in progress (this node is the newcomer).
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Joining {
    pub addr: String,
    pub pin: String,
    pub busy: bool,
    pub last_try: u64,
}

/// A 333 v2 node without I/O.
///
/// The runtime feeds it time ([`Self::tick`]), connection events and frames, and
/// carries out the [`Command`]s it returns from [`Self::drain`]. Several local
/// identities share one roll, one draw and one set of connections.
pub struct Engine<J: Journal, P: Platform> {
    pub(crate) cfg: Config,
    pub(crate) journal: J,
    pub(crate) platform: P,
    pub(crate) genesis: Option<Identity>,
    pub(crate) roll: Roll,
    pub(crate) rules: Rules,
    pub(crate) locals: Vec<Local>,
    pub(crate) now: u64,
    pub(crate) epoch: u64,
    pub(crate) settled: u64,
    /// Item ids of the witnesses and testimonies of epochs not judged yet.
    pub(crate) open: BTreeMap<u64, Vec<u64>>,
    /// Roots of later presence batches, from batch records.
    pub(crate) batches: BTreeMap<(Identity, u32), Digest>,
    /// Provers each local verifier saw, by (local, epoch): prover and its proof.
    pub(crate) seen: BTreeMap<(usize, u64), crate::witness::SeenList>,
    /// Who each giver enrolled in each epoch (the admission bound).
    pub(crate) gave: BTreeMap<(Identity, u64), Identity>,
    /// Witness roots and counts of epochs not judged yet, by (verifier, epoch).
    pub(crate) roots: BTreeMap<(Identity, u64), (Digest, u32)>,
    pub(crate) rings: Vec<(u64, u64, Ring)>,
    pub(crate) conns: BTreeMap<ConnId, Conn>,
    pub(crate) next_conn: ConnId,
    pub(crate) presents: Vec<Duty>,
    pub(crate) asks: Vec<Duty>,
    pub(crate) joining: Option<Joining>,
    pub(crate) pending: Vec<n333_msg::Item>,
    pub(crate) met: BTreeMap<Identity, Vec<u16>>,
    pub(crate) next_reconcile: u64,
    pub(crate) out: Vec<Command>,
    pub(crate) ended: Option<u64>,
    pub(crate) planned: Option<u64>,
    pub(crate) refused: Option<n333_msg::Refusal>,
}

impl<J: Journal, P: Platform> Engine<J, P> {
    /// An engine over `journal` at unix time `now`, with the roll rebuilt from it.
    pub fn new(cfg: Config, journal: J, platform: P, now: u64) -> Self {
        let epoch = epoch_at(now, cfg.net);
        let mut e = Self {
            cfg,
            journal,
            platform,
            genesis: None,
            roll: Roll::default(),
            rules: Rules::default(),
            locals: Vec::new(),
            now,
            epoch,
            settled: 0,
            open: BTreeMap::new(),
            batches: BTreeMap::new(),
            seen: BTreeMap::new(),
            gave: BTreeMap::new(),
            roots: BTreeMap::new(),
            rings: Vec::new(),
            conns: BTreeMap::new(),
            next_conn: 1,
            presents: Vec::new(),
            asks: Vec::new(),
            joining: None,
            pending: Vec::new(),
            met: BTreeMap::new(),
            next_reconcile: now,
            out: Vec::new(),
            ended: None,
            planned: None,
            refused: None,
        };
        e.load();
        e
    }

    pub(crate) fn set_address(&mut self, o: &Opened<Address>, at: u32) -> bool {
        let Some((i, m)) = self.roll.find(&o.body.identity) else {
            return false;
        };
        if let Some(old) = self.address_record(m.address_at)
            && old.epoch >= o.body.epoch
        {
            return false;
        }
        if let Some(m) = self.roll.get_mut(i) {
            m.address_at = at;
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

    /// The dialable address of a member, if it stated one.
    pub(crate) fn address_of(&self, id: &Identity) -> Option<String> {
        let (_, m) = self.roll.find(id)?;
        self.address_record(m.address_at)?.addr
    }

    /// Whether a member stated an address others can dial.
    pub(crate) fn dialable(&self, id: &Identity) -> bool {
        if self.local_index(id).is_some() {
            return self.cfg.listen.is_some();
        }
        self.address_of(id).is_some()
    }

    /// The identity document of a member.
    pub(crate) fn inception_of(&self, id: &Identity) -> Option<Inception> {
        let (_, m) = self.roll.find(id)?;
        Inception::from_bytes(&self.journal.read(Log::Inception, m.inception_at)?)
    }

    /// Adds an identity this process holds the seed of.
    pub fn add_local(&mut self, local: Local) {
        if !self.locals.iter().any(|l| l.id == local.id) {
            self.locals.push(local);
            self.load_seen(self.locals.len() - 1);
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

    /// The roll (for status and measurement).
    #[must_use]
    pub const fn roll(&self) -> &Roll {
        &self.roll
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

    /// Starts joining the network through the member at `addr` whose identity text
    /// starts with `pin`.
    pub fn join(&mut self, addr: String, pin: String) {
        self.joining = Some(Joining { addr, pin, busy: false, last_try: 0 });
    }

    /// Whether a join is still under way.
    #[must_use]
    pub const fn joining(&self) -> bool {
        self.joining.is_some()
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

    pub(crate) fn connect(&mut self, addr: String, conn: Conn) -> ConnId {
        let id = self.next_conn;
        self.next_conn += 1;
        self.conns.insert(id, conn);
        self.out.push(Command::Connect { conn: id, addr });
        id
    }

    /// The draw ring of `epoch`, cached while the roll does not change.
    #[allow(clippy::indexing_slicing)] // the one index is checked: see the comment at it
    pub(crate) fn ring(&mut self, epoch: u64) -> &Ring {
        let changed = self.roll.changed();
        let at = self.rings.iter().position(|(e, c, _)| *e == epoch && *c == changed);
        let at = at.unwrap_or_else(|| {
            if self.rings.len() >= 4 {
                self.rings.remove(0);
            }
            self.rings.push((epoch, changed, self.roll.ring(epoch)));
            self.rings.len() - 1
        });
        // `at` is a valid index: found by `position`, or the element just pushed.
        &self.rings[at].2
    }

    /// The first `k` eligible verifiers clockwise from `prover`'s aim in `epoch`.
    pub(crate) fn reach(&mut self, epoch: u64, prover: &Identity, k: usize) -> Vec<Identity> {
        let Some((index, _)) = self.roll.find(prover) else {
            return Vec::new();
        };
        let indices = self.ring(epoch).first(index, prover, k);
        indices.into_iter().filter_map(|i| self.roll.get(i).map(|m| m.id)).collect()
    }

    /// Whether `prover` is a candidate of `epoch`.
    pub(crate) fn is_candidate(&self, epoch: u64, prover: &Identity) -> bool {
        self.roll.find(prover).is_some_and(|(_, m)| m.candidate(epoch))
    }
}
