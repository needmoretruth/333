//! For measurement: the bytes this node sent in each epoch by frame kind, how
//! many identities its pulls named and its answers carried, and how many of its
//! sealed connections took a full handshake and how many resumed, and the records
//! inside Items and Found frames by kind, as one log line per epoch. Off unless
//! `N333_LOG_WIRE` is set (the labs set it).

use n333_msg::{Found, Item, Items, Leaves, Pull};
use n333_wire::{Frame, Kind, LENGTH_LEN};
use std::collections::BTreeMap;
use std::fmt::Write;

/// One epoch's sending.
#[derive(Debug, Default)]
pub(crate) struct WireLog {
    on: bool,
    /// Frames and bytes by kind.
    kinds: BTreeMap<u16, (u64, u64)>,
    /// Identities named in pulls.
    named: u64,
    /// Answers in Leaves frames.
    answers: u64,
    /// Sealed connections by full handshake and by resumption.
    full: u64,
    resumed: u64,
    /// Records sent inside Items and Found frames: count and bytes by kind.
    records: BTreeMap<u16, (u64, u64)>,
}

impl WireLog {
    /// On when the environment asks for it.
    pub(crate) fn from_env() -> Self {
        Self { on: std::env::var_os("N333_LOG_WIRE").is_some(), ..Self::default() }
    }

    /// Notes a frame about to be sent (its whole bytes, length prefix included).
    pub(crate) fn note(&mut self, bytes: &[u8]) {
        if !self.on {
            return;
        }
        let Some(frame) = bytes.get(LENGTH_LEN..).and_then(|b| Frame::from_bytes(b.to_vec())) else {
            return;
        };
        let k = self.kinds.entry(frame.kind).or_default();
        k.0 += 1;
        k.1 += u64::try_from(bytes.len()).unwrap_or(u64::MAX);
        if frame.kind == Kind::Pull.number() {
            self.named += frame.read::<Pull>().map_or(0, |p| u64::try_from(p.want.len()).unwrap_or(0));
        } else if frame.kind == Kind::Leaves.number() {
            self.answers += frame.read::<Leaves>().map_or(0, |l| u64::try_from(l.answers.len()).unwrap_or(0));
        } else if frame.kind == Kind::Items.number() {
            self.note_records(&frame.read::<Items>().map(|i| i.items).unwrap_or_default());
        } else if frame.kind == Kind::Found.number() {
            self.note_records(&frame.read::<Found>().map(|f| f.items).unwrap_or_default());
        }
    }

    fn note_records(&mut self, items: &[Item]) {
        for i in items {
            let r = self.records.entry(i.kind).or_default();
            r.0 += 1;
            r.1 += u64::try_from(i.bytes.len()).unwrap_or(u64::MAX);
        }
    }

    /// Notes a sealed connection, in or out.
    pub(crate) fn sealed(&mut self, resumed: bool) {
        if !self.on {
            return;
        }
        *(if resumed { &mut self.resumed } else { &mut self.full }) += 1;
    }

    /// The line for the epoch that ended, and a fresh count.
    pub(crate) fn take_line(&mut self) -> Option<String> {
        if !self.on {
            return None;
        }
        let mut line = format!("wire sent: named {} answers {}", self.named, self.answers);
        for (kind, (frames, bytes)) in &self.kinds {
            let _ = write!(line, " k{kind}={frames}/{bytes}");
        }
        let _ = write!(line, " handshakes full {} resumed {}", self.full, self.resumed);
        for (kind, (n, bytes)) in &self.records {
            let _ = write!(line, " r{kind}={n}/{bytes}");
        }
        *self = Self { on: true, ..Self::default() };
        Some(line)
    }
}
