//! Set reconciliation on a connection.
//!
//! The side that opened the connection streams coded symbols of everything it
//! holds (the roll's records, batch records, and the witnesses and testimonies of
//! epochs not yet judged); the
//! other side decodes the difference, sends what the opener lacks and names what it
//! lacks itself. One exchange, both sides end with the union.

use crate::command::ConnId;
use crate::engine::Engine;
use crate::journal::{Journal, Log};
use crate::platform::Platform;
use alloc::vec::Vec;
use n333_msg::{Difference, Item, Items, Symbols, item_id};
use n333_roll::{Decoder, NONE, symbols};
use n333_wire::{Frame, Kind, MAX_FRAME};

/// Symbols in the first batch; each further batch doubles, up to [`MAX_BATCH`].
const FIRST_BATCH: u32 = 32;
/// The largest batch of symbols.
const MAX_BATCH: u32 = 4096;
/// Symbols after which a reconciliation gives up (a difference of about 48,000
/// records; a node that far behind catches up over several exchanges).
const MAX_SYMBOLS: u32 = 1 << 16;
/// Records per Items frame.
const ITEMS_PER_FRAME: usize = 48;

/// One record a node holds, as reconciliation sees it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Entry {
    pub id: u64,
    pub kind: u16,
    pub log: Log,
    pub at: u32,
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

impl<J: Journal, P: Platform> Engine<J, P> {
    /// Everything this node offers in reconciliation.
    pub(crate) fn entries(&self) -> Vec<Entry> {
        let mut out = Vec::with_capacity(self.roll.len() * 3);
        let mut add = |log: Log, kind: Kind, at: u32, journal: &J| {
            if at != NONE
                && let Some(b) = journal.read(log, at)
            {
                out.push(Entry { id: item_id(kind.number(), &b), kind: kind.number(), log, at });
            }
        };
        for m in self.roll.iter() {
            add(Log::Enrollment, Kind::Enrollment, m.enrollment_at, &self.journal);
            add(Log::Live, Kind::LiveProof, m.live_at, &self.journal);
            add(Log::Address, Kind::Address, m.address_at, &self.journal);
        }
        for at in self.journal.positions(Log::Batch) {
            add(Log::Batch, Kind::Batch, at, &self.journal);
        }
        for epoch in self.open.keys() {
            for at in self.journal.positions(Log::Witness(*epoch)) {
                add(Log::Witness(*epoch), Kind::Witness, at, &self.journal);
            }
            for at in self.journal.positions(Log::Testimony(*epoch)) {
                add(Log::Testimony(*epoch), Kind::Testimony, at, &self.journal);
            }
        }
        out
    }

    pub(crate) fn start_recon(&mut self, conn: ConnId) {
        let entries = self.entries();
        let ids: Vec<u64> = entries.iter().map(|e| e.id).collect();
        let first = Symbols { start: 0, symbols: symbols(&ids, 0, FIRST_BATCH) };
        self.send(conn, &Frame::of(Kind::Symbols.number(), &first));
        if let Some(c) = self.conns.get_mut(&conn) {
            c.recon = Recon::Sending { entries, next: FIRST_BATCH, batch: FIRST_BATCH };
        }
    }

    pub(crate) fn on_symbols(&mut self, conn: ConnId, s: &Symbols) -> bool {
        let fresh = self.conns.get(&conn).is_some_and(|c| matches!(c.recon, Recon::Idle));
        if fresh {
            let entries = self.entries();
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
        let mine: Vec<Entry> = entries.iter().filter(|e| decoder.local_only().contains(&e.id)).copied().collect();
        c.recon = Recon::Idle;
        let frames = self.item_frames(&mine);
        let n = u32::try_from(frames.len()).unwrap_or(u32::MAX);
        self.send(conn, &Frame::of(Kind::Difference.number(), &Difference { more: false, want, frames: n }));
        for f in frames {
            self.send(conn, &f);
        }
        true
    }

    pub(crate) fn on_difference(&mut self, conn: ConnId, d: &Difference) -> bool {
        let Some(c) = self.conns.get_mut(&conn) else {
            return true;
        };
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
        let wanted: Vec<Entry> = entries.iter().filter(|e| d.want.contains(&e.id)).copied().collect();
        c.recon = Recon::Expecting { left: d.frames };
        for f in self.item_frames(&wanted) {
            self.send(conn, &f);
        }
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

    fn finish(&mut self, conn: ConnId) {
        if let Some(c) = self.conns.get_mut(&conn) {
            c.recon = Recon::Idle;
        }
        self.send(conn, &Frame::of(Kind::Bye.number(), &n333_msg::Bye));
        self.close(conn);
    }

    /// The records of `entries` read from storage, in Items frames.
    fn item_frames(&self, entries: &[Entry]) -> Vec<Frame> {
        let mut frames = Vec::new();
        let mut batch: Vec<Item> = Vec::new();
        let mut size = 0usize;
        for e in entries {
            let Some(bytes) = self.journal.read(e.log, e.at) else {
                continue;
            };
            if batch.len() == ITEMS_PER_FRAME || size + bytes.len() > MAX_FRAME / 2 {
                frames.push(Frame::of(Kind::Items.number(), &Items { items: core::mem::take(&mut batch) }));
                size = 0;
            }
            size += bytes.len();
            batch.push(Item { kind: e.kind, bytes });
        }
        if !batch.is_empty() {
            frames.push(Frame::of(Kind::Items.number(), &Items { items: batch }));
        }
        frames
    }
}
