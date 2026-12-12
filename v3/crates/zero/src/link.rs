//! One connection a board dialled, as its bytes see it: plain, or sealed the
//! way every 333 node seals (n333-seal, spec/stable.md 5.1 and 5.2).
//!
//! A board on Wi-Fi sends over its owner's home line, so it seals as `333-nano`
//! does by default (mode "on", D-110): a node whose record names a key gets a
//! handshake that must show that key; a node nothing names a key for gets a
//! handshake too, and is dialled again in plain if it answers without sealing; a
//! node whose record names none is dialled in plain. A board only dials, never
//! answers, so it holds the dialler's half alone: the handshake, the sealed
//! chunks, and the tickets that let the next connection to the same node resume
//! in 112 bytes instead of 2,488.
//!
//! No I/O: [`crate::board::Board`] hands in the bytes that arrived and sends
//! what this returns.

use crate::frames::{Piece, Reader};
use alloc::boxed::Box;
use alloc::collections::BTreeMap;
use alloc::string::String;
use alloc::vec::Vec;
use n333_engine::Seal;
use n333_seal::{Handshake, MAX_MESSAGE, Opener, PublicKey, Resume, Rng, Sealer, Session, Ticket, chunk_len};
use n333_wire::{Frame, Kind, LENGTH_LEN, frame_length};

/// How long tickets of one full handshake serve, in seconds: a week, as
/// `333-nano` keeps them, so the node that gave one still takes it.
pub const LIFETIME: u64 = 7 * 24 * 3600;

/// Seconds a handshake may take before the board gives up on it: as long as
/// `333-nano` waits.
pub const HANDSHAKE_TIME: u64 = 30;

/// The most tickets a board holds per address: each opens one connection.
const PER_ADDRESS: usize = 3;

/// The most tickets a board holds in all (a few for each neighbour).
const MAX_HELD: usize = 64;

/// A ticket the board holds to dial a node again.
#[derive(Clone)]
struct Held {
    ticket: Ticket,
    peer: PublicKey,
    until: u64,
}

/// The tickets a board holds, by address. Kept in memory only: after a restart
/// the first connection to each node is a full handshake again.
#[derive(Default)]
pub struct Tickets(BTreeMap<String, Vec<Held>>);

impl Tickets {
    /// A ticket for `addr` made with a node showing `expect` (any when `None`),
    /// not lapsed at `now`; it is used up.
    fn take(&mut self, addr: &str, expect: Option<PublicKey>, now: u64) -> Option<Held> {
        let list = self.0.get_mut(addr)?;
        list.retain(|h| h.until > now && expect.is_none_or(|k| k == h.peer));
        let held = list.pop();
        if list.is_empty() {
            self.0.remove(addr);
        }
        held
    }

    /// Keeps the ticket a sealed connection left.
    fn keep(&mut self, addr: &str, held: Held) {
        if self.len() >= MAX_HELD && !self.0.contains_key(addr) {
            let first = self.0.keys().next().cloned();
            if let Some(k) = first {
                self.0.remove(&k);
            }
        }
        let list = self.0.entry(addr.into()).or_default();
        list.push(held);
        if list.len() > PER_ADDRESS {
            list.remove(0);
        }
    }

    /// How many are held.
    #[must_use]
    pub fn len(&self) -> usize {
        self.0.values().map(Vec::len).sum()
    }

    /// Whether none is held.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }
}

/// Why a connection ends.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum End {
    /// The node answered the first sealed message without sealing (or closed):
    /// it does not seal, and may take the connection in plain.
    NotSealed,
    /// A broken or wrong handshake, a chunk that did not authenticate, or a
    /// frame bigger than the board takes.
    Broken,
}

/// What a connection's bytes came to.
#[derive(Debug, Default, PartialEq, Eq)]
pub struct Progress {
    /// Bytes to send now (handshake messages).
    pub send: Vec<u8>,
    /// The connection just became ready for frames: sealed with this node key,
    /// or plain (`None`).
    pub ready: Option<Option<PublicKey>>,
}

enum State<R: Rng> {
    /// Not open yet, or between two handshake steps.
    Waiting,
    Plain,
    Shake {
        hs: Box<Handshake<R>>,
        answered: bool,
    },
    Resume {
        r: Box<Resume<R>>,
        peer: PublicKey,
        until: u64,
    },
    Sealed {
        sealer: Sealer,
        opener: Opener,
    },
}

/// One dialled connection.
pub struct Link<R: Rng> {
    /// Where it goes.
    pub addr: String,
    /// What the engine knew of the node's key.
    pub seal: Seal,
    state: State<R>,
    /// Bytes of handshake frames or sealed chunks not whole yet.
    raw: Vec<u8>,
    reader: Reader,
    /// Unix time it opened.
    opened_at: u64,
    /// Seconds of its handshake the board spent away (see [`Self::excuse`]).
    away: u64,
    /// When the ticket it leaves lapses: a week after the full handshake it
    /// descends from.
    until: u64,
    /// The ticket it left, until it is kept.
    left: Option<Ticket>,
    /// Sealed by a resumption.
    pub resumed: bool,
}

impl<R: Rng> Link<R> {
    /// A connection to `addr` that seals as `seal` says.
    #[must_use]
    pub fn new(addr: String, seal: Seal) -> Self {
        Self { addr, seal, state: State::Waiting, raw: Vec::new(), reader: Reader::default(), opened_at: 0, away: 0, until: 0, left: None, resumed: false }
    }

    /// Whether frames go over it now.
    #[must_use]
    pub const fn ready(&self) -> bool {
        matches!(self.state, State::Plain | State::Sealed { .. })
    }

    /// Whether it seals once ready.
    #[must_use]
    pub const fn sealed(&self) -> bool {
        matches!(self.state, State::Sealed { .. })
    }

    /// Whether the node has not answered a sealed first message yet: closing
    /// now says it does not seal.
    #[must_use]
    pub const fn unanswered(&self) -> bool {
        matches!(self.state, State::Shake { answered: false, .. } | State::Resume { .. })
    }

    /// Whether a handshake has run past [`HANDSHAKE_TIME`] at `now`.
    #[must_use]
    pub const fn stuck(&self, now: u64) -> bool {
        // Not before the transport opened it: it has its own time to dial.
        !self.ready() && !matches!(self.state, State::Waiting) && now > self.opened_at + self.away + HANDSHAKE_TIME
    }

    /// The board was away `secs` (its loop held by a long check of records):
    /// that time does not count against a handshake, whose answer may be
    /// waiting unread.
    pub const fn excuse(&mut self, secs: u64) {
        if !self.ready() {
            self.away += secs;
        }
    }

    /// The transport opened it at Unix time `now`: plain is ready at once; a
    /// sealed one resumes with a ticket held for its address, or starts a full
    /// handshake.
    ///
    /// # Errors
    /// When the handshake cannot start.
    pub fn opened(&mut self, tickets: &mut Tickets, now: u64) -> Result<Progress, End> {
        self.opened_at = now;
        let expect = match self.seal {
            Seal::Plain => {
                self.state = State::Plain;
                return Ok(Progress { send: Vec::new(), ready: Some(None) });
            }
            Seal::Key(k) => Some(k),
            Seal::Unknown => None,
        };
        if let Some(h) = tickets.take(&self.addr, expect, now) {
            let (r, m1) = Resume::<R>::dial(&h.ticket, h.peer).map_err(|_| End::Broken)?;
            self.state = State::Resume { r: Box::new(r), peer: h.peer, until: h.until };
            return Ok(Progress { send: frame(Kind::Resume, m1), ready: None });
        }
        self.shake(expect)
    }

    /// Starts a full handshake; its ticket serves a week from now.
    fn shake(&mut self, expect: Option<PublicKey>) -> Result<Progress, End> {
        let mut hs = Handshake::<R>::dial(expect).map_err(|_| End::Broken)?;
        let first = hs.outgoing().map_err(|_| End::Broken)?.ok_or(End::Broken)?;
        self.state = State::Shake { hs: Box::new(hs), answered: false };
        self.until = self.opened_at + LIFETIME;
        Ok(Progress { send: frame(Kind::Seal, first), ready: None })
    }

    /// Bytes that arrived; frames and records go to `pieces`.
    ///
    /// # Errors
    /// When the connection must end.
    pub fn data(&mut self, bytes: &[u8], pieces: &mut Vec<Piece>, tickets: &mut Tickets) -> Result<Progress, End> {
        match self.state {
            State::Waiting => Err(End::Broken),
            State::Plain => self.reader.push(bytes, pieces).map(|()| Progress::default()).map_err(|_| End::Broken),
            State::Sealed { .. } => {
                self.raw.extend_from_slice(bytes);
                self.open_chunks(pieces).map(|()| Progress::default())
            }
            State::Shake { .. } | State::Resume { .. } => {
                self.raw.extend_from_slice(bytes);
                let mut progress = Progress::default();
                while progress.ready.is_none() {
                    let Some(f) = self.next_frame()? else { break };
                    self.answer(&f, &mut progress)?;
                }
                if let (Some(Some(peer)), Some(ticket)) = (progress.ready, self.left.take()) {
                    tickets.keep(&self.addr, Held { ticket, peer, until: self.until });
                }
                // Sealed chunks may have come in the same bytes as the last
                // handshake message.
                self.open_chunks(pieces)?;
                Ok(progress)
            }
        }
    }

    /// One handshake or resumption frame from the node.
    fn answer(&mut self, f: &Frame, progress: &mut Progress) -> Result<(), End> {
        match core::mem::replace(&mut self.state, State::Waiting) {
            State::Shake { mut hs, answered } => {
                if f.kind != Kind::Seal.number() {
                    return Err(if answered { End::Broken } else { End::NotSealed });
                }
                // A wrong key ends it like a broken message: the record that
                // named the key says the node seals.
                hs.take(&f.body).map_err(|_| End::Broken)?;
                while let Some(m) = hs.outgoing().map_err(|_| End::Broken)? {
                    progress.send.extend(frame(Kind::Seal, m));
                }
                if hs.is_finished() {
                    self.finished((*hs).finish().map_err(|_| End::Broken)?, progress);
                } else {
                    self.state = State::Shake { hs, answered: true };
                }
            }
            State::Resume { r, peer, until } => {
                if f.kind != Kind::Resume.number() {
                    return Err(End::NotSealed);
                }
                if f.body.is_empty() {
                    // The node holds no such ticket any more (it restarted, or
                    // the ticket lapsed): a full handshake, with the key the
                    // ticket was made with.
                    let p = self.shake(Some(peer))?;
                    progress.send.extend(p.send);
                    return Ok(());
                }
                self.until = until;
                self.resumed = true;
                self.finished((*r).finish(&f.body).map_err(|_| End::Broken)?, progress);
            }
            other => self.state = other,
        }
        Ok(())
    }

    fn finished(&mut self, s: Session, progress: &mut Progress) {
        progress.ready = Some(s.peer);
        self.left = Some(s.ticket);
        self.state = State::Sealed { sealer: s.sealer, opener: s.opener };
    }

    /// The bytes the engine sends, sealed when the connection is.
    ///
    /// # Errors
    /// When sealing fails (after 2^64 chunks: never in practice).
    pub fn wrap(&mut self, bytes: Vec<u8>) -> Result<Vec<u8>, End> {
        match &mut self.state {
            State::Sealed { sealer, .. } => sealer.seal(&bytes).map_err(|_| End::Broken),
            _ => Ok(bytes),
        }
    }

    /// The next whole frame of the handshake, if one arrived.
    fn next_frame(&mut self) -> Result<Option<Frame>, End> {
        let Some(prefix) = self.raw.first_chunk::<LENGTH_LEN>() else { return Ok(None) };
        let n = frame_length(*prefix).filter(|n| *n <= 2 + MAX_MESSAGE).ok_or(End::Broken)?;
        if self.raw.len() < LENGTH_LEN + n {
            return Ok(None);
        }
        let body: Vec<u8> = self.raw.drain(..LENGTH_LEN + n).skip(LENGTH_LEN).collect();
        Frame::from_bytes(body).map(Some).ok_or(End::Broken)
    }

    /// Opens every whole chunk that arrived.
    fn open_chunks(&mut self, pieces: &mut Vec<Piece>) -> Result<(), End> {
        let State::Sealed { opener, .. } = &mut self.state else { return Ok(()) };
        while let Some(prefix) = self.raw.first_chunk::<2>() {
            let n = chunk_len(*prefix).ok_or(End::Broken)?;
            let Some(chunk) = self.raw.get(2..2 + n) else { break };
            let plain = opener.open(chunk).map_err(|_| End::Broken)?;
            self.raw.drain(..2 + n);
            self.reader.push(&plain, pieces).map_err(|_| End::Broken)?;
        }
        Ok(())
    }
}

/// A frame of `kind` around `body`, as bytes.
fn frame(kind: Kind, body: Vec<u8>) -> Vec<u8> {
    Frame { kind: kind.number(), body }.to_bytes()
}

#[cfg(test)]
#[path = "link_tests.rs"]
pub(crate) mod tests;
