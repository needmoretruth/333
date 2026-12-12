//! The node on a board: the engine over the flash journal, between the firmware's
//! clock and transport.
//!
//! The firmware only moves bytes and time; everything that decides lives here so
//! that the computer tests it: which connections may open (the lab build dials
//! only local addresses), how they seal ([`crate::link`]), how a connection's
//! bytes become frames and single records ([`crate::frames`]), and when an
//! address record the computer signed in advance is taken ([`crate::ahead`]).
//!
//! Connection numbers are the engine's, but a node that names no key and does not
//! seal is dialled again in plain under a new number, so nothing late from the
//! first connection reaches the second.

use crate::ahead::take_due;
use crate::flash::Flash;
use crate::frames::Piece;
use crate::journal::FlashJournal;
use crate::link::{End, Link, Progress, Tickets};
use crate::settings::{Network, Secret};
use alloc::collections::{BTreeMap, VecDeque};
use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;
use n333_engine::{Command, Config, ConnId, Engine, Event, Local, Platform, Seal, Source};
use n333_seal::Rng;
use n333_wire::{Identity, Kind};

pub use crate::ahead::{AHEAD, keep, signed_ahead};
pub use crate::settings::identity;

/// Record bytes per Items frame a board sends: one signed record, or some leaves.
pub const FRAME_BYTES: usize = 16 * 1024;

/// Records a board holds while their signer's record is missing: two.
pub const PENDING_BYTES: usize = 64 * 1024;

/// Neighbours a board keeps, as many as `333-nano` (its default): each may be
/// in the middle of sending it a record (up to 30 KB in memory), which the
/// board's 8 MB of PSRAM holds many times over (design 6.2, D-123).
pub const NEIGHBOURS: usize = 8;

/// Where the numbers of connections dialled again in plain start: far above
/// any the engine gives.
const REDIAL: ConnId = 1 << 48;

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
    /// The node went on under a new name (a crossing the computer made): keep
    /// this as the identity, so a restart opens it.
    Identity(Secret),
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

/// A connection the transport carries.
struct Wire<R: Rng> {
    /// The engine's number for it.
    conn: ConnId,
    link: Link<R>,
    /// The engine sent on it since the transport last said all was written.
    unflushed: bool,
}

/// The node; `R` is the randomness its handshakes draw.
pub struct Board<F: Flash, P: Platform, R: Rng> {
    engine: Engine<FlashJournal<F>, P>,
    wires: BTreeMap<ConnId, Wire<R>>,
    tickets: Tickets,
    out: VecDeque<Out>,
    pieces: Vec<Piece>,
    net: u32,
    now: u64,
    redials: ConnId,
    /// The only addresses it dials, when its transport reaches no others (a
    /// browser tab reaches the nodes behind its gateways alone).
    only: Option<Vec<String>>,
    /// Connections that became ready sealed, and plain.
    opened: [u64; 2],
}

impl<F: Flash, P: Platform, R: Rng> Board<F, P, R> {
    /// The node of identity `local` ([`identity`]) on `network`, at Unix time `now`.
    pub fn new(network: &Network, local: Local, journal: FlashJournal<F>, platform: P, now: u64) -> Self {
        let mut cfg = Config::new(network.net, None, local.inception.height);
        cfg.watch = usize::from(network.watch);
        cfg.genesis = Some(Identity(network.genesis));
        (cfg.serve, cfg.neighbours, cfg.holders) = (false, NEIGHBOURS, NEIGHBOURS);
        (cfg.frame_bytes, cfg.pending_bytes) = (FRAME_BYTES, PENDING_BYTES);
        // No tags (spec/stable.md 11): its Hello leaves out CAP_TAGS, so peers
        // send it no Tag or Tags frames, and its RAM keeps no candidates. It
        // still counts tagged identities, whose leaves are unchanged.
        cfg.tags = false;
        // Its computer makes its crossings, and names the switch in them when
        // the release does not.
        cfg.cross_here = false;
        cfg.switch = n333_engine::RELEASED_SWITCH.or_else(|| crate::crossing::kit(&journal).and_then(|k| k.switch()));
        let mut engine = Engine::new(cfg, journal, platform, now);
        engine.add_local(local);
        for c in &network.contacts {
            if let Ok(addr) = c.addr.parse() {
                engine.offer(Source::File, addr, Some(Identity(c.id)));
            }
        }
        let mut board = Self {
            engine,
            wires: BTreeMap::new(),
            tickets: Tickets::default(),
            out: VecDeque::new(),
            pieces: Vec::new(),
            net: network.net,
            now,
            redials: REDIAL,
            only: None,
            opened: [0; 2],
        };
        board.go_on(now);
        board.take_signed(now);
        board.collect();
        board
    }

    /// The clock moved on: Unix time `now`.
    pub fn tick(&mut self, now: u64) {
        // Ticks come each half second; a longer gap is the board away.
        let away = now.saturating_sub(self.now).saturating_sub(1);
        self.wires.values_mut().for_each(|w| w.link.excuse(away));
        self.now = now;
        // After the engine's tick: before it, a record of a new epoch is early.
        self.engine.tick(now);
        self.go_on(now);
        self.take_signed(now);
        let stuck: Vec<ConnId> = self.wires.iter().filter(|(_, w)| w.link.stuck(now)).map(|(id, _)| *id).collect();
        for id in stuck {
            self.end(id, End::Broken, "the handshake took too long");
        }
        self.collect();
    }

    /// The connection [`Out::Open`] asked for is open.
    pub fn opened(&mut self, id: ConnId) {
        let Some(w) = self.wires.get_mut(&id) else { return };
        match w.link.opened(&mut self.tickets, self.now) {
            Ok(p) => self.progress(id, p),
            Err(e) => self.end(id, e, "the handshake did not start"),
        }
        self.collect();
    }

    /// The connection could not open, or closed from the other side.
    pub fn failed(&mut self, id: ConnId) {
        if let Some(w) = self.wires.get(&id) {
            if w.link.unanswered() {
                self.end(id, End::NotSealed, "closed before it answered");
            } else if let Some(w) = self.wires.remove(&id) {
                self.engine.closed(w.conn);
            }
        }
        self.collect();
    }

    /// Bytes arrived on connection `id`.
    pub fn data(&mut self, id: ConnId, bytes: &[u8]) {
        let Some(w) = self.wires.get_mut(&id) else { return };
        let conn = w.conn;
        let result = w.link.data(bytes, &mut self.pieces, &mut self.tickets);
        // Ready before the frames that came with the last handshake message:
        // the engine takes frames only on a connection it knows is open.
        let result = result.map(|p| self.progress(id, p));
        for piece in core::mem::take(&mut self.pieces) {
            match piece {
                Piece::Frame(f) => self.engine.received(conn, &f),
                Piece::Record(item) => {
                    self.engine.take_record(item.kind, item.bytes);
                }
            }
        }
        if let Err(e) = result {
            self.end(id, e, "it sent what the board does not take");
        }
        self.collect();
    }

    /// Everything sent on connection `id` so far is written.
    pub fn written(&mut self, id: ConnId) {
        if let Some(w) = self.wires.get_mut(&id)
            && core::mem::take(&mut w.unflushed)
        {
            let conn = w.conn;
            self.engine.flushed(conn);
            self.collect();
        }
    }

    /// The next thing to do.
    pub fn next_out(&mut self) -> Option<Out> {
        self.out.pop_front()
    }

    /// Dials only `addrs` from now on: its transport reaches no others, and an
    /// address it cannot reach is not tried every epoch.
    pub fn dial_only(&mut self, addrs: Vec<String>) {
        self.only = Some(addrs);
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
        let [sealed, plain] = self.opened;
        let mut out = alloc::vec![
            format!("epoch {}", s.epoch),
            format!("watched {} of {}", s.watched, s.limit),
            format!("file {}", u8::from(s.file)),
            format!("neighbours {}", s.neighbours.len()),
            format!("took-leaf {}", s.took_leaf),
            format!("signed-ahead {}", signed_ahead(self.engine.journal()).len()),
            format!("sealed-out {sealed}"),
            format!("plain-out {plain}"),
            format!("tickets {}", self.tickets.len()),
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

    /// What a handshake step came to.
    fn progress(&mut self, id: ConnId, p: Progress) {
        match p.ready {
            Some(key) => self.ready(id, key, p.send),
            None if !p.send.is_empty() => self.out.push_back(Out::Send { conn: id, bytes: p.send }),
            None => {}
        }
    }

    /// Connection `id` is ready for frames, sealed with node key `key` or
    /// plain; `send` is a last handshake message to go first.
    fn ready(&mut self, id: ConnId, key: Option<[u8; 32]>, send: Vec<u8>) {
        let Some(w) = self.wires.get(&id) else { return };
        let conn = w.conn;
        if !send.is_empty() {
            self.out.push_back(Out::Send { conn: id, bytes: send });
        }
        if let (Some(slot), Some(w)) = (self.opened.get_mut(usize::from(key.is_none())), self.wires.get(&id)) {
            *slot += 1;
            let how = if key.is_none() {
                "plain"
            } else if w.link.resumed {
                "sealed, resumed"
            } else {
                "sealed"
            };
            self.out.push_back(Out::Log(format!("conn {id} to {}: {how}", w.link.addr)));
        }
        self.engine.shown(conn, key);
        self.engine.connected(conn);
    }

    /// Ends connection `id` for `why`; a node that names no key and does not
    /// seal is dialled again in plain.
    fn end(&mut self, id: ConnId, e: End, why: &str) {
        let Some(w) = self.wires.remove(&id) else { return };
        self.out.push_back(Out::Close(id));
        if e == End::NotSealed && w.link.seal == Seal::Unknown {
            self.redials += 1;
            let again = self.redials;
            self.out.push_back(Out::Log(format!("conn {id} to {}: it does not seal; dialling it in plain as conn {again}", w.link.addr)));
            self.out.push_back(Out::Open { conn: again, addr: w.link.addr.clone() });
            self.wires.insert(again, Wire { conn: w.conn, link: Link::new(w.link.addr, Seal::Plain), unflushed: false });
            return;
        }
        self.out.push_back(Out::Log(format!("conn {id} to {}: {why}", w.link.addr)));
        self.engine.closed(w.conn);
    }

    /// The transport's number for engine connection `conn`.
    fn wire_of(&self, conn: ConnId) -> Option<ConnId> {
        self.wires.iter().find(|(_, w)| w.conn == conn).map(|(id, _)| *id)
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
                    _ if door.is_some() => Some("it waits behind a door and a board does not punch"),
                    _ if !crate::lab::allowed(&addr) => Some("not an address this build dials"),
                    _ if self.only.as_ref().is_some_and(|o| !o.contains(&addr)) => Some("its transport reaches only its gateways"),
                    _ => None,
                };
                if let Some(why) = why {
                    self.out.push_back(Out::Log(format!("not dialling {addr}: {why}")));
                    self.engine.closed(conn);
                } else {
                    self.out.push_back(Out::Open { conn, addr: addr.clone() });
                    self.wires.insert(conn, Wire { conn, link: Link::new(addr, seal), unflushed: false });
                }
            }
            Command::Send { conn, bytes, .. } => {
                let Some(id) = self.wire_of(conn) else { return };
                let Some(w) = self.wires.get_mut(&id) else { return };
                w.unflushed = true;
                match w.link.wrap(bytes) {
                    Ok(bytes) => self.out.push_back(Out::Send { conn: id, bytes }),
                    Err(e) => self.end(id, e, "sealing failed"),
                }
            }
            Command::Close { conn } => {
                if let Some(id) = self.wire_of(conn) {
                    self.wires.remove(&id);
                    self.out.push_back(Out::Close(id));
                    self.engine.closed(conn);
                }
            }
            Command::Log(e) => {
                if let Event::Epoch { epoch, .. } = e {
                    self.out.push_back(Out::Log(format!("epoch {epoch} began")));
                }
                self.out.push_back(Out::Log(format!("{e}")));
            }
        }
    }

    /// Takes each crossing the computer made whose epoch has come.
    fn go_on(&mut self, now: u64) {
        let said = crate::crossing::go_on(&mut self.engine, n333_rules::epoch_at(now, self.net));
        self.out.extend(said);
    }

    /// Takes the newest address record signed ahead whose epoch has come.
    fn take_signed(&mut self, now: u64) {
        let epoch = n333_rules::epoch_at(now, self.net);
        if let Some((due, Some(bytes))) = take_due(self.engine.journal_mut(), epoch) {
            let stored = self.engine.take_record(Kind::Address.number(), bytes);
            self.out.push_back(Out::Log(format!("address record of epoch {due} taken: {}", if stored { "stored" } else { "refused" })));
        }
    }
}

#[cfg(test)]
#[path = "board_tests.rs"]
mod tests;
