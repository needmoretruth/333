//! What a connection still has to send, read from storage only as the wire takes it.
//!
//! A reconciliation can owe a peer every record the node holds (K of them, about
//! 30 KB each). Reading them all into frames at once made the memory of a sync grow
//! with the number of identities: 1,000 records were 32 MB in both nodes. So the
//! records a connection owes wait here as positions in the journal (12 bytes each),
//! a node's own pushes as identities, and only [`WINDOW`] of them at a time are
//! read and handed to the runtime;
//! the next ones when the runtime says it wrote what it was given
//! ([`Engine::flushed`]). Whatever else is sent on the connection while records
//! wait queues behind them, so frames keep their order.

use crate::command::{Command, ConnId};
use crate::engine::Engine;
use crate::journal::{Journal, Log};
use crate::platform::Platform;
use alloc::collections::VecDeque;
use alloc::vec::Vec;
use n333_msg::{Item, Items};
use n333_wire::{Frame, Identity, Kind};

/// Records per Items frame.
const ITEMS_PER_FRAME: usize = 48;
/// Record bytes per Items frame (a longer record goes alone).
const FRAME_BYTES: usize = 128 * 1024;
/// Items frames handed to the runtime before it says it wrote them.
pub(crate) const WINDOW: u8 = 2;

/// A record in the journal, to be read when it is sent.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Stored {
    pub kind: u16,
    pub log: Log,
    pub at: u32,
}

/// One thing a connection still has to send.
#[derive(Debug)]
pub(crate) enum Queued {
    /// One Items frame of these records.
    Records(Vec<Stored>),
    /// A local identity's push: its fresh address record and its leaf.
    Own(Identity),
    /// A frame queued behind records.
    Frame(Frame),
    /// The connection closes once everything before is sent.
    Close,
}

/// A connection's queue.
#[derive(Debug, Default)]
pub(crate) struct Outbox {
    queue: VecDeque<Queued>,
    /// Items frames handed to the runtime since it last said it wrote everything.
    unwritten: u8,
}

impl Outbox {
    pub(crate) fn is_empty(&self) -> bool {
        self.queue.is_empty()
    }
}

impl<J: Journal, P: Platform> Engine<J, P> {
    /// Splits `records` into Items frames by their stored sizes (no record is
    /// read): the frames, in order.
    pub(crate) fn plan_frames(&self, records: impl IntoIterator<Item = Stored>) -> Vec<Vec<Stored>> {
        let mut frames = Vec::new();
        let mut frame: Vec<Stored> = Vec::new();
        let mut size = 0usize;
        for r in records {
            let Some(n) = self.journal.size(r.log, r.at).and_then(|n| usize::try_from(n).ok()) else {
                continue;
            };
            if frame.len() == ITEMS_PER_FRAME || !frame.is_empty() && size + n > FRAME_BYTES {
                frames.push(core::mem::take(&mut frame));
                size = 0;
            }
            size += n;
            frame.push(r);
        }
        if !frame.is_empty() {
            frames.push(frame);
        }
        frames
    }

    /// Queues planned Items frames on `conn` and sends what the window allows.
    pub(crate) fn queue_frames(&mut self, conn: ConnId, frames: Vec<Vec<Stored>>) {
        let Some(c) = self.conns.get_mut(&conn) else {
            return;
        };
        c.outbox.queue.extend(frames.into_iter().map(Queued::Records));
        self.pump(conn);
    }

    /// Queues `records` on `conn`; returns how many Items frames they make.
    pub(crate) fn queue_records(&mut self, conn: ConnId, records: impl IntoIterator<Item = Stored>) -> u32 {
        let frames = self.plan_frames(records);
        let n = u32::try_from(frames.len()).unwrap_or(u32::MAX);
        self.queue_frames(conn, frames);
        n
    }

    /// Queues the pushes of local identities `ids` on `conn`.
    pub(crate) fn queue_own(&mut self, conn: ConnId, ids: Vec<Identity>) {
        let Some(c) = self.conns.get_mut(&conn) else {
            return;
        };
        c.outbox.queue.extend(ids.into_iter().map(Queued::Own));
        self.pump(conn);
    }

    /// The runtime wrote everything it was given for `conn`.
    pub(crate) fn on_flushed(&mut self, conn: ConnId) {
        if let Some(c) = self.conns.get_mut(&conn) {
            c.outbox.unwritten = 0;
        }
        self.pump(conn);
    }

    /// Sends from the head of `conn`'s queue until the window is full.
    fn pump(&mut self, conn: ConnId) {
        while let Some(next) = self.next_queued(conn) {
            let frames = match next {
                Queued::Records(records) => {
                    let items = records.iter().filter_map(|r| Some(Item { kind: r.kind, bytes: self.journal.read(r.log, r.at)? })).collect();
                    alloc::vec![Frame::of(Kind::Items.number(), &Items { items }).to_bytes()]
                }
                Queued::Own(id) => {
                    if self.holds_leaf(&id, self.epoch) {
                        self.took_leaf(conn);
                    }
                    self.own_frames(&id)
                }
                Queued::Frame(f) => alloc::vec![f.to_bytes()],
                Queued::Close => {
                    self.out.push(Command::Close { conn });
                    continue;
                }
            };
            self.out.extend(frames.into_iter().map(|bytes| Command::Send { conn, bytes, delay_ms: 0 }));
        }
    }

    /// The head of `conn`'s queue, unless it reads records and the window is full.
    fn next_queued(&mut self, conn: ConnId) -> Option<Queued> {
        let o = &mut self.conns.get_mut(&conn)?.outbox;
        let reads = matches!(o.queue.front(), Some(Queued::Records(_) | Queued::Own(_)));
        if reads {
            if o.unwritten >= WINDOW {
                return None;
            }
            o.unwritten += 1;
        }
        o.queue.pop_front()
    }

    /// Sends `frame` on `conn`, behind any records still queued there.
    pub(crate) fn send(&mut self, conn: ConnId, frame: &Frame) {
        match self.conns.get_mut(&conn) {
            Some(c) if !c.outbox.is_empty() => c.outbox.queue.push_back(Queued::Frame(frame.clone())),
            _ => self.out.push(Command::Send { conn, bytes: frame.to_bytes(), delay_ms: 0 }),
        }
    }

    /// Closes `conn` once what is queued on it is sent.
    pub(crate) fn close(&mut self, conn: ConnId) {
        match self.conns.get_mut(&conn) {
            Some(c) if !c.outbox.is_empty() => c.outbox.queue.push_back(Queued::Close),
            _ => self.out.push(Command::Close { conn }),
        }
    }
}
