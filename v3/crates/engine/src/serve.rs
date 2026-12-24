//! Serving recent records to archives (spec/archive.md).
//!
//! A node answers Recent with what it observed of the identities it watches: the
//! epochs of the last 333 it counted each present in, its newest checked chain
//! value, and on request its identity document. It holds all of that anyway, so
//! serving costs no memory beyond one page in flight and the counters below.
//!
//! Only a peer that showed an identity in its Hello is served, within the
//! shares of `crate::share`.

use crate::command::ConnId;
use crate::engine::Engine;
use crate::journal::{Journal, Log};
use crate::platform::Platform;
use crate::share::ESTABLISHED;
use alloc::string::String;
use alloc::vec::Vec;
use n333_msg::{Address, Observed, Offer, RECENT_PAGE, REFUSED_NO_IDENTITY, REFUSED_OFF, Recent, SERVED, Seen, WINDOW, open_signed, runs};
use n333_roll::{Entry, NONE};
use n333_rules::{BASE_RULE, closes};
use n333_wire::{CAP_CARRY, CAP_HISTORY, CAP_RECENT, CAP_SNAPSHOT, Frame, Identity, Kind};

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

impl<J: Journal, P: Platform> Engine<J, P> {
    /// A number for an incoming connection from network address `source`: a
    /// number the runtime derives from the address and a secret of its own (0
    /// when it cannot tell askers apart, as behind an onion service), so no
    /// address reaches the engine.
    pub fn accept_from(&mut self, source: u64) -> ConnId {
        let id = self.next_conn;
        self.next_conn += 1;
        let mut c = crate::conn::Conn::inbound();
        c.source = source;
        self.opened.note(&c.purpose);
        self.conns.insert(id, c);
        id
    }

    /// What this node's first identity's address record offers. Only the first
    /// one offers: an asker needs one record per node, and a node holding a
    /// thousand identities would otherwise sign a thousand records whenever
    /// serving is switched.
    pub(crate) fn offers(&self) -> Vec<Offer> {
        let carries = self.serving.carries.then_some(Offer { cap: CAP_CARRY, epochs: 0 });
        if !self.cfg.serve {
            return carries.into_iter().collect();
        }
        let mut out = alloc::vec![Offer { cap: CAP_RECENT, epochs: self.watch.ran_window().count() }];
        if let Some(span) = self.serving.snapshot {
            out.push(Offer { cap: CAP_SNAPSHOT, epochs: span });
        }
        if self.cfg.history > 0 {
            out.push(Offer { cap: CAP_HISTORY, epochs: self.kept_epochs() });
        }
        out.extend(carries);
        out
    }

    /// Says whether an archive beside this node published a snapshot, and the
    /// epochs it covers; the runtime looks at the files now and then.
    pub fn set_snapshot(&mut self, span: Option<u32>) {
        self.serving.snapshot = span;
    }

    /// Says whether the module beside this node carries letters now.
    pub fn set_carries(&mut self, on: bool) {
        self.serving.carries = on;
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

    /// The watched identities whose newest address record offers capability
    /// `cap` and names an address: each with that address and the epochs it
    /// holds. Reads their records, so the local API asks for it rarely.
    #[must_use]
    pub fn servers(&self, cap: u16) -> Vec<(Identity, String, u32)> {
        let mut out = Vec::new();
        for e in self.watch.iter().filter(|e| e.address_at != NONE && !self.is_local(&e.id)) {
            let Some(a) = self.journal.read(Log::Address, e.address_at).and_then(|b| open_signed::<Address>(&b).ok()) else {
                continue;
            };
            if let (Some(addr), Some(o)) = (a.body.addr, a.body.offers.iter().find(|o| o.cap == cap)) {
                // What it held when it signed, and every epoch since: a node
                // that restarted says so in the `ran` of its answers. Recent
                // records reach back one window at most; a snapshot grows on.
                // Kept windows grow by an epoch an epoch too, up to what the
                // node keeps, which the record does not say.
                let since = u32::try_from(self.epoch.saturating_sub(a.body.epoch)).unwrap_or(u32::MAX);
                let most = if cap == CAP_RECENT { u32::try_from(WINDOW).unwrap_or(u32::MAX) } else { u32::MAX };
                out.push((e.id, addr, o.epochs.saturating_add(since).min(most)));
            }
        }
        out
    }

    /// Answers a Recent: one page, or a refusal that says why.
    pub(crate) fn on_recent(&mut self, conn: ConnId, r: &Recent) -> bool {
        let epoch = self.epoch;
        self.serving.roll(epoch);
        let source = self.conns.get(&conn).map_or(0, |c| c.source);
        let frame = match self.admit(conn) {
            Ok((p, established)) => {
                let f = Frame::of(Kind::Observed.number(), &self.page(r));
                self.serving.charge(p, source, established, f.to_bytes().len() as u64);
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

    /// The asker on `conn` and whether it is established, or why it is not
    /// served now.
    pub(crate) fn admit(&self, conn: ConnId) -> Result<(Identity, bool), u8> {
        let c = self.conns.get(&conn).ok_or(REFUSED_NO_IDENTITY)?;
        let peer = c.peer.as_ref().and_then(|h| h.identity);
        match peer {
            _ if !self.cfg.serve => Err(REFUSED_OFF),
            None => Err(REFUSED_NO_IDENTITY),
            Some(p) => {
                let established = self.serving.proven.contains_key(&p) && self.established(&p);
                self.serving.admit(&p, c.source, established).map(|()| (p, established))
            }
        }
    }

    /// Whether this node counted `id` present in at least [`ESTABLISHED`] epochs
    /// of its window.
    pub(crate) fn established(&self, id: &Identity) -> bool {
        self.watch.find(id).is_some_and(|(_, e)| e.present.count() >= ESTABLISHED)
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
