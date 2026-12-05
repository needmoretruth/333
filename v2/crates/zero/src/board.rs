//! The node on a board: the engine over the flash journal, between the firmware's
//! clock and transport.
//!
//! The firmware only moves bytes and time; everything that decides lives here so
//! that the computer tests it: which connections may open (a board does not
//! seal, and the lab build dials only local addresses), how a connection's bytes
//! become frames and single records ([`crate::frames`]), and when an address
//! record the computer signed in advance is taken. A board never signs (deriving
//! and signing take it minutes and seconds in software, design 3), so the
//! computer that made its identity signs its address records for epochs ahead,
//! [`AHEAD`] epochs apart, and the board takes each when its epoch comes.

use crate::flash::Flash;
use crate::frames::{Piece, Reader};
use crate::journal::FlashJournal;
use crate::settings::{Network, Secret};
use alloc::collections::{BTreeMap, VecDeque};
use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;
use n333_crypto::{SecretKey, Seed};
use n333_engine::{Command, Config, ConnId, Engine, Event, Journal, Local, Platform, Seal, Source};
use n333_msg::Address;
use n333_wire::{Identity, Inception, Kind, Signed, decode};

/// Epochs between two address records the computer signs ahead: under the age
/// at which others take a record as stale (`n333_rules::RESIGN_AGE`, 99).
pub const AHEAD: u64 = 90;

/// Record bytes per Items frame a board sends: one signed record alone, or a
/// few hundred leaves.
pub const FRAME_BYTES: usize = 16 * 1024;

/// Records a board holds while their signer's record is missing: two.
pub const PENDING_BYTES: usize = 64 * 1024;

/// Neighbours a board keeps, as many as `333-nano` (its default): each may be
/// in the middle of sending it a record (up to 30 KB in memory), which the
/// board's 8 MB of PSRAM holds many times over (design 6.2, D-123).
pub const NEIGHBOURS: usize = 8;

/// The journal value listing the epochs of address records still to take.
const SIGNED: &str = "signed";

/// What the firmware is to do.
#[derive(Debug, PartialEq, Eq)]
pub enum Out {
    /// Open a connection to `addr` (`ip:port`) and say [`Board::opened`] or
    /// [`Board::failed`].
    Open {
        /// The connection.
        conn: ConnId,
        /// Where to.
        addr: String,
    },
    /// Write bytes, then say [`Board::written`].
    Send {
        /// The connection.
        conn: ConnId,
        /// The bytes.
        bytes: Vec<u8>,
    },
    /// Close the connection.
    Close(ConnId),
    /// A line for the log.
    Log(String),
}

/// The node's numbers on the board's screen.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Glance {
    /// Neighbours in touch.
    pub neighbours: usize,
    /// Identities in standing (two thirds of the last 333 epochs).
    pub believers: usize,
    /// Identities counted present this epoch so far.
    pub praying: usize,
    /// Identities watched, and the most.
    pub watched: (usize, usize),
    /// The current epoch.
    pub epoch: u64,
    /// Seconds into it, and its length.
    pub into_epoch: (u64, u64),
}

/// The node.
pub struct Board<F: Flash, P: Platform> {
    engine: Engine<FlashJournal<F>, P>,
    readers: BTreeMap<ConnId, Reader>,
    out: VecDeque<Out>,
    pieces: Vec<Piece>,
    net: u32,
}

impl<F: Flash, P: Platform> Board<F, P> {
    /// The node of identity `local` ([`identity`]) on `network`, at Unix
    /// time `now`.
    pub fn new(network: &Network, local: Local, journal: FlashJournal<F>, platform: P, now: u64) -> Self {
        let mut cfg = Config::new(network.net, None, local.inception.height);
        cfg.watch = usize::from(network.watch);
        cfg.genesis = Some(Identity(network.genesis));
        (cfg.serve, cfg.neighbours, cfg.holders) = (false, NEIGHBOURS, NEIGHBOURS);
        (cfg.frame_bytes, cfg.pending_bytes) = (FRAME_BYTES, PENDING_BYTES);
        let mut engine = Engine::new(cfg, journal, platform, now);
        engine.add_local(local);
        for c in &network.contacts {
            if let Ok(addr) = c.addr.parse() {
                engine.offer(Source::File, addr, Some(Identity(c.id)));
            }
        }
        let mut board = Self { engine, readers: BTreeMap::new(), out: VecDeque::new(), pieces: Vec::new(), net: network.net };
        board.take_signed(now);
        board.collect();
        board
    }

    /// The clock moved on: Unix time `now`.
    pub fn tick(&mut self, now: u64) {
        // After the engine's tick: a record of the epoch that begins now is
        // from the future until the engine is in that epoch.
        self.engine.tick(now);
        self.take_signed(now);
        self.collect();
    }

    /// The connection [`Out::Open`] asked for is open.
    pub fn opened(&mut self, conn: ConnId) {
        self.readers.insert(conn, Reader::default());
        self.engine.shown(conn, None);
        self.engine.connected(conn);
        self.collect();
    }

    /// The connection could not open, or closed from the other side.
    pub fn failed(&mut self, conn: ConnId) {
        self.readers.remove(&conn);
        self.engine.closed(conn);
        self.collect();
    }

    /// Bytes arrived on `conn`.
    pub fn data(&mut self, conn: ConnId, bytes: &[u8]) {
        let Some(reader) = self.readers.get_mut(&conn) else {
            return;
        };
        let refused = reader.push(bytes, &mut self.pieces).is_err();
        for piece in core::mem::take(&mut self.pieces) {
            match piece {
                Piece::Frame(f) => self.engine.received(conn, &f),
                Piece::Record(item) => {
                    self.engine.take_record(item.kind, item.bytes);
                }
            }
        }
        if refused {
            self.out.push_back(Out::Log(format!("conn {conn}: a frame too big for the board")));
            self.close(conn);
        }
        self.collect();
    }

    /// Everything sent on `conn` so far is written.
    pub fn written(&mut self, conn: ConnId) {
        if self.readers.contains_key(&conn) {
            self.engine.flushed(conn);
            self.collect();
        }
    }

    /// The next thing to do.
    pub fn next_out(&mut self) -> Option<Out> {
        self.out.pop_front()
    }

    /// The engine, for its status.
    #[must_use]
    pub const fn engine(&self) -> &Engine<FlashJournal<F>, P> {
        &self.engine
    }

    /// What the board's screen shows of the node ([`crate::views::Info`]).
    #[must_use]
    pub fn glance(&self) -> Glance {
        let s = self.engine.status();
        let net = u64::from(s.net.max(1));
        Glance {
            neighbours: s.neighbours.len(),
            believers: s.identities.iter().filter(|m| m.standing).count(),
            praying: s.praying,
            // The board's own identity is watched beyond K: the screen counts
            // the others against K, so a full watch reads 300 of 300, not 301.
            watched: (s.identities.iter().filter(|m| !m.local).count(), s.limit),
            epoch: s.epoch,
            into_epoch: (s.now % net, net),
        }
    }

    /// The engine's status as `key value` lines, the identity lines in the form
    /// `333-nano status` prints them, so the same tools read both.
    #[must_use]
    pub fn status_lines(&self) -> Vec<String> {
        let s = self.engine.status();
        let mut out = alloc::vec![
            format!("epoch {}", s.epoch),
            format!("watched {} of {}", s.watched, s.limit),
            format!("file {}", u8::from(s.file)),
            format!("neighbours {}", s.neighbours.len()),
            format!("took-leaf {}", s.took_leaf),
            format!("signed-ahead {}", signed_list(self.engine.journal()).len()),
        ];
        for m in &s.identities {
            out.push(format!(
                "identity {} local={} seen={} present={} absent={} standing={} now={} reachable={} duplicity={}",
                m.id.text(),
                u8::from(m.local),
                m.seen_for,
                m.present,
                m.absent,
                u8::from(m.standing),
                u8::from(m.now),
                u8::from(m.reachable),
                u8::from(m.duplicity)
            ));
        }
        out
    }

    /// The journal, to keep what the computer puts in ([`keep`]).
    pub fn journal_mut(&mut self) -> &mut FlashJournal<F> {
        self.engine.journal_mut()
    }

    fn close(&mut self, conn: ConnId) {
        if self.readers.remove(&conn).is_some() {
            self.out.push_back(Out::Close(conn));
            self.engine.closed(conn);
        }
    }

    /// Turns the engine's commands into the firmware's.
    fn collect(&mut self) {
        loop {
            let commands = self.engine.drain();
            if commands.is_empty() {
                return;
            }
            for c in commands {
                self.command(c);
            }
        }
    }

    fn command(&mut self, c: Command) {
        match c {
            Command::Connect { conn, addr, seal, door } => {
                let why = match seal {
                    Seal::Key(_) => Some("it seals and a board does not"),
                    _ if door.is_some() => Some("it waits behind a door and a board does not punch"),
                    _ if !crate::lab::allowed(&addr) => Some("not an address this build dials"),
                    _ => None,
                };
                if let Some(why) = why {
                    self.out.push_back(Out::Log(format!("not dialling {addr}: {why}")));
                    self.engine.closed(conn);
                } else {
                    self.out.push_back(Out::Open { conn, addr });
                }
            }
            Command::Send { conn, bytes, .. } => self.out.push_back(Out::Send { conn, bytes }),
            Command::Close { conn } => self.close(conn),
            Command::Log(e) => {
                if let Event::Epoch { epoch, .. } = e {
                    self.out.push_back(Out::Log(format!("epoch {epoch} began")));
                }
                self.out.push_back(Out::Log(format!("{e}")));
            }
        }
    }

    /// Takes the newest address record signed ahead whose epoch has come.
    fn take_signed(&mut self, now: u64) {
        let epoch = n333_rules::epoch_at(now, self.net);
        let journal = self.engine.journal_mut();
        let mut list = signed_list(journal);
        let Some(due) = list.iter().copied().filter(|e| *e <= epoch).max() else {
            return;
        };
        let record = journal.get(&signed_key(due));
        for e in list.iter().filter(|e| **e <= due) {
            journal.remove(&signed_key(*e));
        }
        list.retain(|e| *e > due);
        journal.put(SIGNED, &postcard::to_allocvec(&list).unwrap_or_default());
        if let Some(bytes) = record {
            let stored = self.engine.take_record(Kind::Address.number(), bytes);
            self.out.push_back(Out::Log(format!("address record of epoch {due} taken: {}", if stored { "stored" } else { "refused" })));
        }
    }
}

/// The identity the computer put in, checked; `Err` says which part does
/// not fit.
///
/// # Errors
/// When the identity's parts do not belong together.
pub fn identity(secret: &Secret) -> Result<Local, &'static str> {
    let inception = Inception::from_bytes(&secret.inception).ok_or("identity document")?;
    let key = SecretKey::from_bytes(&secret.key).ok_or("signing key")?;
    Local::with_key(Seed::from_bytes(secret.seed), inception, key).ok_or("key of another identity")
}

fn signed_key(epoch: u64) -> String {
    format!("signed-{epoch}")
}

fn signed_list(journal: &impl Journal) -> Vec<u64> {
    journal.get(SIGNED).and_then(|b| postcard::from_bytes(&b).ok()).unwrap_or_default()
}

/// Keeps an item the computer put into the journal: a presence chain's
/// checkpoints (`chain-…`, under its own name) or an address record signed ahead
/// (`signed`, under its epoch). Returns what it was, or `None` if neither.
pub fn keep(journal: &mut impl Journal, name: &str, bytes: &[u8]) -> Option<String> {
    if name.starts_with("chain-") {
        journal.put(name, bytes);
        return Some(format!("{name} kept"));
    }
    if name != SIGNED {
        return None;
    }
    let signed: Signed = decode(bytes).ok()?;
    let address: Address = decode(&signed.body).ok()?;
    let mut list = signed_list(journal);
    if !list.contains(&address.epoch) {
        list.push(address.epoch);
        list.sort_unstable();
    }
    journal.put(&signed_key(address.epoch), bytes);
    journal.put(SIGNED, &postcard::to_allocvec(&list).ok()?);
    Some(format!("address record of epoch {} kept", address.epoch))
}

/// The epochs of the address records signed ahead that the board still holds.
#[must_use]
pub fn signed_ahead(journal: &impl Journal) -> Vec<u64> {
    signed_list(journal)
}

#[cfg(test)]
#[path = "board_tests.rs"]
mod tests;
