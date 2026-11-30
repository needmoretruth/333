//! Serving recent records to archives (spec/archive.md).
//!
//! A node answers Recent with what it observed of the identities it watches: the
//! epochs of the last 333 it counted each present in, its newest checked chain
//! value, and on request its identity document. It holds all of that anyway, so
//! serving costs no memory beyond one page in flight and the counters below.
//!
//! Only a peer that showed an identity in its Hello is served, and each epoch
//! every identity, every network address and the node as a whole get a share of
//! bytes. An identity costs nothing to make, so the share of a network address is
//! what keeps one flooding machine from eating the node's share while an honest
//! archive elsewhere still gets its page. Each answer costs its asker at least
//! [`MIN_CHARGE`], so the counters stay small: at most `SERVE_NODE / MIN_CHARGE`
//! askers can be counted in an epoch.

use crate::command::ConnId;
use crate::conn::Conn;
use crate::engine::Engine;
use crate::journal::{Journal, Log};
use crate::platform::Platform;
use alloc::collections::{BTreeMap, BTreeSet};
use alloc::string::String;
use alloc::vec::Vec;
use n333_msg::{
    Address, Observed, Offer, RECENT_PAGE, REFUSED_NO_IDENTITY, REFUSED_NODE, REFUSED_OFF, REFUSED_PEER, REFUSED_SOURCE, Recent, SERVED, Seen, WINDOW,
    open_signed, runs,
};
use n333_roll::{Entry, NONE};
use n333_rules::{BASE_RULE, closes};
use n333_wire::{CAP_RECENT, Frame, Identity, Kind};

/// Bytes one asking identity may take in an epoch (program default): a whole
/// watch table of 3,000 identities with their documents is about 700 KB.
pub const SERVE_PEER: u64 = 1 << 20;
/// Bytes all askers from one network address may take in an epoch (program
/// default): two identities' shares, so one machine cannot pass for many.
pub const SERVE_SOURCE: u64 = 2 << 20;
/// Bytes the node serves in all in an epoch (program default): measured in the
/// lab against the node's own traffic of an epoch (spec/archive.md).
pub const SERVE_NODE: u64 = 8 << 20;
/// The least an answer costs its asker, however small: bounds the counters.
pub const MIN_CHARGE: u64 = 16 << 10;
/// The most bytes of observations one page carries.
const PAGE_BYTES: usize = 60 << 10;

/// What this node served in the current epoch and the one before (status).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Served {
    /// Bytes of answers sent in this epoch.
    pub bytes: u64,
    /// Requests refused in this epoch.
    pub refused: u64,
    /// Bytes sent in the epoch before.
    pub bytes_before: u64,
    /// Requests refused in the epoch before.
    pub refused_before: u64,
}

/// The counters of serving and the rare facts it needs that the watch table
/// does not hold.
#[derive(Clone, Debug, Default)]
pub(crate) struct Serving {
    epoch: u64,
    node: u64,
    refused: u64,
    before: (u64, u64),
    peers: BTreeMap<Identity, u64>,
    sources: BTreeMap<u64, u64>,
    /// Local identities whose newest address record offers serving.
    offering: BTreeSet<Identity>,
    /// Watched identities whose newest address record names a rule other than
    /// the base rule (none until a second rule exists).
    rules: BTreeMap<Identity, u16>,
}

impl Serving {
    /// Notes the newest address record of a watched identity.
    pub(crate) fn note(&mut self, id: Identity, a: &Address, local: bool) {
        if a.rule == BASE_RULE {
            self.rules.remove(&id);
        } else {
            self.rules.insert(id, a.rule);
        }
        if local && a.offers.iter().any(|o| o.cap == CAP_RECENT) {
            self.offering.insert(id);
        } else {
            self.offering.remove(&id);
        }
    }

    /// Drops what was kept of an identity that left the table.
    pub(crate) fn forget(&mut self, id: &Identity) {
        self.rules.remove(id);
        self.offering.remove(id);
    }

    /// Whether local identity `id`'s newest address record says whether this
    /// node serves. The epochs it states need no new record as they grow: an
    /// asker adds the epochs since the record's own (`Engine::servers`).
    pub(crate) fn offered_right(&self, id: &Identity, serve: bool) -> bool {
        self.offering.contains(id) == serve
    }

    /// Starts the counters of `epoch` if they are of an earlier one.
    fn roll(&mut self, epoch: u64) {
        if self.epoch != epoch {
            self.before = if self.epoch + 1 == epoch { (self.node, self.refused) } else { (0, 0) };
            (self.epoch, self.node, self.refused) = (epoch, 0, 0);
            self.peers.clear();
            self.sources.clear();
        }
    }

    /// Whether `peer` from `source` (0: unknown) may have another answer now.
    fn admit(&self, peer: &Identity, source: u64) -> Result<(), u8> {
        let room = |used: u64, cap: u64| used + MIN_CHARGE <= cap;
        if !room(self.node, SERVE_NODE) {
            return Err(REFUSED_NODE);
        }
        if !room(self.peers.get(peer).copied().unwrap_or(0), SERVE_PEER) {
            return Err(REFUSED_PEER);
        }
        if source != 0 && !room(self.sources.get(&source).copied().unwrap_or(0), SERVE_SOURCE) {
            return Err(REFUSED_SOURCE);
        }
        Ok(())
    }

    fn charge(&mut self, peer: Identity, source: u64, bytes: u64) {
        let c = bytes.max(MIN_CHARGE);
        self.node += c;
        *self.peers.entry(peer).or_insert(0) += c;
        if source != 0 {
            *self.sources.entry(source).or_insert(0) += c;
        }
    }
}

impl<J: Journal, P: Platform> Engine<J, P> {
    /// A number for an incoming connection from network address `source`: a
    /// number the runtime derives from the address and a secret of its own (0
    /// when it cannot tell askers apart, as behind an onion service), so no
    /// address reaches the engine.
    pub fn accept_from(&mut self, source: u64) -> ConnId {
        let id = self.next_conn;
        self.next_conn += 1;
        let mut c = Conn::inbound();
        c.source = source;
        self.conns.insert(id, c);
        id
    }

    /// What this node's first identity's address record offers. Only the first
    /// one offers: an asker needs one record per node, and a node holding a
    /// thousand identities would otherwise sign a thousand records whenever
    /// serving is switched.
    pub(crate) fn offers(&self) -> Vec<Offer> {
        if !self.cfg.serve {
            return Vec::new();
        }
        alloc::vec![Offer { cap: CAP_RECENT, epochs: self.watch.ran_window().count() }]
    }

    /// What serving gave in this epoch and the one before.
    #[must_use]
    pub fn served(&self) -> Served {
        let s = &self.serving;
        match self.epoch.checked_sub(s.epoch) {
            Some(0) => Served { bytes: s.node, refused: s.refused, bytes_before: s.before.0, refused_before: s.before.1 },
            Some(1) => Served { bytes_before: s.node, refused_before: s.refused, ..Served::default() },
            _ => Served::default(),
        }
    }

    /// The watched identities whose newest address record offers serving and
    /// names an address: each with that address and the epochs it holds. Reads
    /// their records, so the local API asks for it rarely.
    #[must_use]
    pub fn servers(&self) -> Vec<(Identity, String, u32)> {
        let mut out = Vec::new();
        for e in self.watch.iter().filter(|e| e.address_at != NONE && !self.is_local(&e.id)) {
            let Some(a) = self.journal.read(Log::Address, e.address_at).and_then(|b| open_signed::<Address>(&b).ok()) else {
                continue;
            };
            if let (Some(addr), Some(o)) = (a.body.addr, a.body.offers.iter().find(|o| o.cap == CAP_RECENT)) {
                // What it held when it signed, and every epoch since: a node
                // that restarted says so in the `ran` of its answers.
                let since = u32::try_from(self.epoch.saturating_sub(a.body.epoch)).unwrap_or(u32::MAX);
                out.push((e.id, addr, o.epochs.saturating_add(since).min(u32::try_from(WINDOW).unwrap_or(u32::MAX))));
            }
        }
        out
    }

    /// Answers a Recent: one page, or a refusal that says why.
    pub(crate) fn on_recent(&mut self, conn: ConnId, r: &Recent) -> bool {
        let epoch = self.epoch;
        self.serving.roll(epoch);
        let Some(c) = self.conns.get(&conn) else {
            return true;
        };
        let (peer, source) = (c.peer.as_ref().and_then(|h| h.identity), c.source);
        let verdict = match peer {
            _ if !self.cfg.serve => Err(REFUSED_OFF),
            None => Err(REFUSED_NO_IDENTITY),
            Some(p) => self.serving.admit(&p, source).map(|()| p),
        };
        let frame = match verdict {
            Ok(p) => {
                let f = Frame::of(Kind::Observed.number(), &self.page(r));
                self.serving.charge(p, source, f.to_bytes().len() as u64);
                f
            }
            Err(code) => {
                self.serving.refused += 1;
                Frame::of(Kind::Observed.number(), &Observed { refused: code, ..Observed::default() })
            }
        };
        self.send(conn, &frame);
        true
    }

    /// One page of observations after `r.after`.
    fn page(&self, r: &Recent) -> Observed {
        let base = self.watch.base();
        let closed = closes(self.epoch).unwrap_or(0);
        let ran = self.watch.ran_window();
        let mut o = Observed { refused: SERVED, closed, ran: runs(|e| ran.get(base, e), closed), seen: Vec::new(), more: false };
        let most = usize::from(r.most.clamp(1, RECENT_PAGE));
        let mut bytes = 0;
        for e in self.watch.iter().filter(|e| r.after.is_none_or(|a| e.id > a)) {
            if o.seen.len() == most || bytes >= PAGE_BYTES {
                o.more = true;
                break;
            }
            let s = self.seen(e, closed, r.documents);
            bytes += 64 + 3 * s.present.len() + s.document.as_ref().map_or(0, Vec::len) + s.proof.as_ref().map_or(0, Vec::len);
            o.seen.push(s);
        }
        o
    }

    /// What this node observed of one watched identity.
    fn seen(&self, e: &Entry, closed: u64, documents: bool) -> Seen {
        let base = self.watch.base();
        Seen {
            identity: e.id,
            first_seen: u64::from(e.first_seen),
            since: u64::from(e.since),
            rule: self.serving.rules.get(&e.id).copied().unwrap_or(BASE_RULE),
            present: runs(|x| e.present.get(base, x), closed),
            value: e.held(),
            document: documents.then(|| self.journal.read(Log::Inception, e.inception_at)).flatten(),
            proof: self.duplicity.get(&e.id).and_then(|(at, _)| self.journal.read(Log::Equivocation, *at)),
        }
    }
}
