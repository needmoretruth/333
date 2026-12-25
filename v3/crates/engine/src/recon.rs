//! Set reconciliation on a connection.
//!
//! The side that opened the connection streams coded symbols of every record it
//! holds (addresses, which carry the identity documents, batch records,
//! equivocation proofs, rotations and retirements; leaves travel by push and pull, not here); the other side
//! decodes the difference, sends what the opener lacks and names what it lacks
//! itself. One exchange, both sides end with the union.
//!
//! A node that samples (spec/sample.md) first says which part of the record space
//! it samples (a Range frame), and both sides keep to the part the other samples:
//! the answerer codes only its records in the opener's range, and the opener sends
//! only the wanted records in the answerer's range. So an exchange costs what the
//! two samples hold, not what the network holds.

use crate::command::ConnId;
use crate::engine::Engine;
use crate::journal::{Journal, Log};
use crate::outbox::Stored;
use crate::platform::Platform;
use alloc::collections::{BTreeMap, BTreeSet};
use alloc::vec::Vec;
use n333_msg::{Difference, Items, Range, Symbols};
use n333_roll::{Decoder, NONE, symbols};
use n333_rules::distance;
use n333_wire::{Frame, Kind};

/// Symbols in the first batch; each further batch doubles, up to [`MAX_BATCH`].
const FIRST_BATCH: u32 = 32;
/// The largest batch of symbols.
const MAX_BATCH: u32 = 4096;
/// Symbols after which a reconciliation gives up (a difference of about 48,000
/// records; a node that far behind catches up over several exchanges).
const MAX_SYMBOLS: u32 = 1 << 16;
/// One record a node holds, as reconciliation sees it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Entry {
    pub id: u64,
    pub kind: u16,
    pub log: Log,
    pub at: u32,
    /// The sample key of the identity the record is about.
    pub key: u64,
}

impl Entry {
    /// Where the record is, to be read when it is sent.
    const fn stored(&self) -> Stored {
        Stored { kind: self.kind, log: self.log, at: self.at }
    }
}

/// The reconciliation state of one connection.
#[derive(Debug, Default)]
pub(crate) enum Recon {
    /// Nothing under way.
    #[default]
    Idle,
    /// We opened: streaming symbols.
    Sending { entries: Vec<Entry>, next: u32, batch: u32 },
    /// The other side opened: decoding.
    Receiving { decoder: Decoder, entries: Vec<Entry> },
    /// We opened and sent what was wanted; waiting for `left` Items frames.
    Expecting { left: u32 },
}

/// Whether sample key `key` lies in `range` (no range: everything does).
fn inside(range: Option<Range>, key: u64) -> bool {
    range.is_none_or(|r| r.reach == u64::MAX || distance(key, r.centre) < r.reach)
}

impl<J: Journal, P: Platform> Engine<J, P> {
    /// The part of the record space this node samples, once it left anybody out.
    pub(crate) fn own_range(&self) -> Option<Range> {
        (self.watch.reach() != u64::MAX).then(|| Range { centre: self.watch.centre(), reach: self.watch.reach() })
    }

    /// The records this node offers in reconciliation: those of identities in its
    /// sample whose keys lie in `range`, and with `locals` its own identities'
    /// too. An old record still waiting for its identity's leaf is not passed on,
    /// so a replayed one of an identity that stopped goes no farther. Reads no
    /// record: every item id is kept in memory.
    /// Bridge records and crossings go only to a peer that takes them (`bridges`,
    /// [`n333_wire::CAP_BRIDGE`]): an older node would be offered again at
    /// every reconciliation what it refuses. So do moves to a new name
    /// (`renames`, [`n333_wire::CAP_RENAME`]).
    pub(crate) fn entries(&self, range: Option<Range>, locals: bool, (bridges, renames): (bool, bool)) -> Vec<Entry> {
        let mut out = Vec::with_capacity(self.watch.len() + self.batches.len());
        let mut keys = BTreeMap::new();
        for m in self.watch.iter().filter(|m| m.address_at != NONE && m.stated != NONE) {
            let local = self.is_local(&m.id);
            if !local && !n333_roll::Watch::in_sample(m, self.epoch) {
                continue;
            }
            if inside(range, m.key) || locals && local {
                keys.insert(m.id, m.key);
                out.push(Entry { id: m.key, kind: Kind::Address.number(), log: Log::Address, at: m.address_at, key: m.key });
            }
        }
        for ((id, _), (_, at, item)) in &self.batches {
            if let Some(key) = keys.get(id) {
                out.push(Entry { id: *item, kind: Kind::Batch.number(), log: Log::Batch, at: *at, key: *key });
            }
        }
        for (id, (at, item)) in &self.duplicity {
            if let Some(key) = keys.get(id) {
                out.push(Entry { id: *item, kind: Kind::Equivocation.number(), log: Log::Equivocation, at: *at, key: *key });
            }
        }
        // A retired identity left the table: its retirement goes by the sample
        // key it had, to every node whose sample holds it.
        for (id, t) in self.turns.iter().filter(|_| bridges) {
            let retired = t.head.is_none() && (inside(range, t.key) || locals && self.is_local(id));
            if let Some(key) = keys.get(id).copied().or_else(|| retired.then_some(t.key)) {
                out.push(Entry { id: t.item, kind: Kind::Recovery.number(), log: Log::Rotation, at: t.at, key });
            }
        }
        // A crossing goes while offered, by the new name's key or the old one's.
        for (new, c) in self.crossings.iter().filter(|(_, c)| (if c.renames() { renames } else { bridges }) && self.offered(c)) {
            if let Some(key) = keys.get(new).or_else(|| keys.get(&c.old)).copied() {
                out.push(Entry { id: c.item, kind: Kind::Crossing.number(), log: Log::Crossing, at: c.at, key });
            }
        }
        out
    }

    /// Opens a reconciliation: says which part of the record space this node
    /// samples (an old peer skips the frame), then streams symbols of its records
    /// in that part.
    pub(crate) fn start_recon(&mut self, conn: ConnId) {
        let range = self.own_range();
        if let Some(r) = range {
            self.send(conn, &Frame::of(Kind::Range.number(), &r));
        }
        let entries = self.entries(range, true, (self.takes_bridges(conn), self.takes_renames(conn)));
        let ids: Vec<u64> = entries.iter().map(|e| e.id).collect();
        let first = Symbols { start: 0, symbols: symbols(&ids, 0, FIRST_BATCH) };
        self.send(conn, &Frame::of(Kind::Symbols.number(), &first));
        if let Some(c) = self.conns.get_mut(&conn) {
            c.recon = Recon::Sending { entries, next: FIRST_BATCH, batch: FIRST_BATCH };
        }
    }

    /// The peer said which part of the record space it samples.
    pub(crate) fn on_range(&mut self, conn: ConnId, r: Range) -> bool {
        if let Some(c) = self.conns.get_mut(&conn) {
            c.range = Some(r);
        }
        true
    }

    pub(crate) fn on_symbols(&mut self, conn: ConnId, s: &Symbols) -> bool {
        let fresh = self.conns.get(&conn).is_some_and(|c| matches!(c.recon, Recon::Idle));
        if fresh {
            let range = self.conns.get(&conn).and_then(|c| c.range);
            let entries = self.entries(range, false, (self.takes_bridges(conn), self.takes_renames(conn)));
            let decoder = Decoder::new(entries.iter().map(|e| e.id).collect());
            if let Some(c) = self.conns.get_mut(&conn) {
                c.recon = Recon::Receiving { decoder, entries };
            }
        }
        let Some(c) = self.conns.get_mut(&conn) else {
            return true;
        };
        let Recon::Receiving { decoder, entries } = &mut c.recon else {
            return false;
        };
        if !decoder.add(s.start, &s.symbols) {
            if decoder.received() >= MAX_SYMBOLS {
                return false;
            }
            self.send(conn, &Frame::of(Kind::Difference.number(), &Difference { more: true, want: Vec::new(), frames: 0 }));
            return true;
        }
        let want = decoder.remote_only().to_vec();
        let only: BTreeSet<u64> = decoder.local_only().iter().copied().collect();
        let mut mine: Vec<Entry> = entries.iter().filter(|e| only.contains(&e.id)).copied().collect();
        c.recon = Recon::Idle;
        // So that the opener sends only what this node samples.
        if let Some(r) = self.own_range() {
            self.send(conn, &Frame::of(Kind::Range.number(), &r));
        }
        self.within_shares(conn, &mut mine);
        let frames = self.plan_frames(mine.iter().map(Entry::stored));
        let n = u32::try_from(frames.len()).unwrap_or(u32::MAX);
        self.send(conn, &Frame::of(Kind::Difference.number(), &Difference { more: false, want, frames: n }));
        self.queue_frames(conn, frames);
        true
    }

    pub(crate) fn on_difference(&mut self, conn: ConnId, d: &Difference) -> bool {
        let Some(c) = self.conns.get_mut(&conn) else {
            return true;
        };
        let range = c.range;
        let Recon::Sending { entries, next, batch } = &mut c.recon else {
            return false;
        };
        if d.more {
            *batch = (*batch * 2).min(MAX_BATCH);
            let ids: Vec<u64> = entries.iter().map(|e| e.id).collect();
            let s = Symbols { start: *next, symbols: symbols(&ids, *next, *next + *batch) };
            *next += *batch;
            self.send(conn, &Frame::of(Kind::Symbols.number(), &s));
            return true;
        }
        let want: BTreeSet<u64> = d.want.iter().copied().collect();
        let wanted: Vec<Entry> = entries.iter().filter(|e| want.contains(&e.id) && inside(range, e.key)).copied().collect();
        c.recon = Recon::Expecting { left: d.frames };
        self.queue_records(conn, wanted.iter().map(Entry::stored));
        if d.frames == 0 {
            self.finish(conn);
        }
        true
    }

    pub(crate) fn on_items(&mut self, conn: ConnId, items: Items) -> bool {
        self.take_items(items.items);
        let Some(c) = self.conns.get_mut(&conn) else {
            return true;
        };
        if let Recon::Expecting { left } = &mut c.recon {
            *left = left.saturating_sub(1);
            if *left == 0 {
                self.finish(conn);
            }
        }
        true
    }

    /// Keeps of the records a node that dialled in lacks those its shares hold
    /// (`crate::answer`), and counts them: a reconciliation that claims to hold
    /// nothing would take every record. The rest it hears in a later exchange.
    fn within_shares(&mut self, conn: ConnId, mine: &mut Vec<Entry>) {
        let room = self.answer_room(conn);
        if room == u64::MAX {
            return;
        }
        // A record's bytes and its share of an Items frame.
        let cost = |e: &Entry| u64::from(self.journal.size(e.log, e.at).unwrap_or(0)).saturating_add(8);
        let (mut used, mut keep) = (0u64, 0usize);
        for e in mine.iter() {
            if used.saturating_add(cost(e)) > room {
                break;
            }
            used = used.saturating_add(cost(e));
            keep += 1;
        }
        if keep < mine.len() {
            mine.truncate(keep);
            self.refuse_answer();
        }
        self.charge_answer(conn, used);
    }

    fn finish(&mut self, conn: ConnId) {
        if let Some(c) = self.conns.get_mut(&conn) {
            c.recon = Recon::Idle;
        }
        self.send(conn, &Frame::of(Kind::Bye.number(), &n333_msg::Bye));
        self.close(conn);
    }
}
