//! Sealing connections (n333-seal, spec/stable.md 5.1): the user's mode, the
//! node's static key, and the handshake on a fresh socket before the engine sees
//! the connection.
//!
//! A dialler that seals sends a Seal frame first; a node that answers sealed
//! answers with Seal frames, and one that does not seal answers it with a Bye (the
//! first frame of a connection must be a Hello there). So a sealing node and a
//! plain one still talk: an answering node in mode "on" takes a Hello first and
//! goes plain, and a dialler in mode "on" that knew no key dials again in plain.
//! Nothing that names a node or a network crosses before the handshake: the Hello
//! is the first frame inside it. A dialler holding a ticket from an earlier sealed
//! connection to the same address resumes instead (`crate::tickets`, section 5.2).

use crate::node::unix_now;
use crate::socks::{self, Via};
use crate::tickets::{Held, LIFETIME, Tickets};
use n333_crypto::{Seed, hash};
use n333_engine::Seal;
use n333_seal::{Handshake, MAX_MESSAGE, Resume, Session, StaticKey, named};
use n333_wire::{Frame, Kind, LENGTH_LEN, frame_length};
use std::io;
use std::sync::{Mutex, MutexGuard};
use std::time::Duration;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpStream;

/// The operating system's generator, for the ephemeral keys.
type Os = clatter::crypto::rng::DefaultRng;

/// The user's choice: whether this node seals its connections.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum Encrypt {
    /// Never: every connection is plain, as before sealing existed.
    Off,
    /// Seal with every node that seals; talk plain with the others (the default:
    /// a node that seals stays the bridge between plain nodes and sealed-only ones).
    #[default]
    On,
    /// Seal or do not connect. Plain nodes' leaves still arrive through others.
    Only,
}

impl Encrypt {
    /// The setting's word.
    #[must_use]
    pub const fn word(self) -> &'static str {
        match self {
            Self::Off => "off",
            Self::On => "on",
            Self::Only => "only",
        }
    }

    /// The mode a word names.
    #[must_use]
    pub fn parse(word: &str) -> Option<Self> {
        [Self::Off, Self::On, Self::Only].into_iter().find(|m| m.word() == word)
    }
}

/// The program default's derivation of a node's static key from its first
/// identity's seed: the key stays the same across restarts, so the address record
/// that names it stays true.
const KEY_DOMAIN: &[u8] = b"333.v2.seal.key";

/// The static key of a node whose first identity has `seed`; a random one for a
/// node without an identity (it states no address, so nothing names its key).
#[must_use]
pub fn static_key(seed: Option<&Seed>) -> StaticKey {
    let secret = seed.map_or_else(
        || {
            let mut b = [0u8; 32];
            n333_seal::rand_core::RngCore::fill_bytes(&mut Os::default(), &mut b);
            b
        },
        |s| hash(KEY_DOMAIN, s.as_bytes()),
    );
    StaticKey::from_secret(secret)
}

/// The mode, the key and the tickets, shared by every connection task.
pub(crate) struct Sealing {
    pub mode: Encrypt,
    pub key: StaticKey,
    tickets: Mutex<Tickets>,
}

impl Sealing {
    pub(crate) fn new(mode: Encrypt, key: StaticKey) -> Self {
        Self { mode, key, tickets: Mutex::new(Tickets::default()) }
    }

    fn tickets(&self) -> Option<MutexGuard<'_, Tickets>> {
        self.tickets.lock().ok()
    }

    /// How many tickets are held to dial with and kept to answer.
    #[cfg(test)]
    pub(crate) fn ticket_sizes(&self) -> (usize, usize) {
        self.tickets().map_or((0, 0), |t| t.sizes())
    }
}

/// An open connection, ready for frames: plain or sealed.
pub(crate) struct Link {
    pub stream: TcpStream,
    pub session: Option<Session>,
    /// A plain connection's first frame, read to see whether it sealed.
    pub first: Option<Frame>,
    /// Sealed by a resumption, not a full handshake.
    pub resumed: bool,
}

impl Link {
    const fn plain(stream: TcpStream, first: Option<Frame>) -> Self {
        Self { stream, session: None, first, resumed: false }
    }

    const fn sealed(stream: TcpStream, session: Session, resumed: bool) -> Self {
        Self { stream, session: Some(session), first: None, resumed }
    }
}

impl std::fmt::Debug for Link {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(if self.session.is_some() { "Link(sealed)" } else { "Link(plain)" })
    }
}

/// The connections a node opened, sealed and plain, in and out: the local API
/// shows them, so a user (and the lab) sees that a node in mode "only" never
/// opened a plain one.
#[derive(Debug, Default)]
pub(crate) struct Counts {
    sealed: [u64; 2],
    plain: [u64; 2],
}

impl Counts {
    pub(crate) fn add(&mut self, out: bool, sealed: bool) {
        let n = if sealed { &mut self.sealed } else { &mut self.plain };
        let [i, o] = n;
        *(if out { o } else { i }) += 1;
    }

    /// The status lines: the mode and the counts.
    pub(crate) fn lines(&self, mode: Encrypt) -> String {
        let ([si, so], [pi, po]) = (self.sealed, self.plain);
        format!("encrypt {}\nsealed-in {si}\nsealed-out {so}\nplain-in {pi}\nplain-out {po}\n", mode.word())
    }
}

/// How long a handshake may take: through Tor a round trip takes seconds.
const HANDSHAKE_TIME: Duration = Duration::from_secs(30);

/// The largest first frame an answering node reads before it knows what the
/// connection is: a Hello or a Seal frame is far smaller.
const FIRST_MAX: usize = 16 * 1024;

/// Why a dialler's handshake did not finish.
enum Fail {
    /// The node answered without sealing (a Bye, or it closed): it does not seal.
    NotSealed,
    /// Anything else: a wrong key, a broken message, a timeout.
    Broken,
}

async fn read_frame(s: &mut TcpStream, max: usize) -> io::Result<Frame> {
    let mut prefix = [0u8; LENGTH_LEN];
    s.read_exact(&mut prefix).await?;
    let n = frame_length(prefix).filter(|n| *n <= max).ok_or(io::ErrorKind::InvalidData)?;
    let mut body = vec![0u8; n];
    s.read_exact(&mut body).await?;
    crate::traffic::received(prefix.len() + body.len());
    Frame::from_bytes(body).ok_or_else(|| io::ErrorKind::InvalidData.into())
}

async fn send(s: &mut TcpStream, kind: Kind, body: Vec<u8>) -> io::Result<()> {
    let bytes = Frame { kind: kind.number(), body }.to_bytes();
    s.write_all(&bytes).await?;
    crate::traffic::sent(bytes.len());
    Ok(())
}

/// Runs a handshake on `s` to the end; `first` is a message already read.
async fn shake(s: &mut TcpStream, mut hs: Handshake<Os>, first: Option<&[u8]>) -> Result<Session, Fail> {
    if let Some(m) = first {
        hs.take(m).map_err(|_| Fail::Broken)?;
    }
    let mut answered = false;
    while !hs.is_finished() {
        match hs.outgoing().map_err(|_| Fail::Broken)? {
            Some(m) => send(s, Kind::Seal, m).await.map_err(|_| Fail::Broken)?,
            None => {
                let f = match read_frame(s, FIRST_MAX).await {
                    Ok(f) => f,
                    Err(e) if !answered && e.kind() == io::ErrorKind::UnexpectedEof => return Err(Fail::NotSealed),
                    Err(_) => return Err(Fail::Broken),
                };
                if f.kind != Kind::Seal.number() {
                    return Err(if answered { Fail::Broken } else { Fail::NotSealed });
                }
                answered = true;
                // A wrong key ends it like a broken message: no plain retry, since
                // the record that named the key says the node seals.
                hs.take(&f.body).map_err(|_| Fail::Broken)?;
            }
        }
    }
    hs.finish().map_err(|_| Fail::Broken)
}

/// A resumption with held ticket `h`: the keys, or `None` when the node holds no
/// such ticket any more (lapsed, or it restarted) and waits for a full handshake.
async fn resume(s: &mut TcpStream, h: &Held) -> Result<Option<Session>, Fail> {
    let (r, m1) = Resume::<Os>::dial(&h.ticket, h.peer).map_err(|_| Fail::Broken)?;
    send(s, Kind::Resume, m1).await.map_err(|_| Fail::Broken)?;
    let f = match read_frame(s, FIRST_MAX).await {
        Ok(f) => f,
        Err(e) if e.kind() == io::ErrorKind::UnexpectedEof => return Err(Fail::NotSealed),
        Err(_) => return Err(Fail::Broken),
    };
    match f.kind {
        k if k != Kind::Resume.number() => Err(Fail::NotSealed),
        _ if f.body.is_empty() => Ok(None),
        _ => r.finish(&f.body).map(Some).map_err(|_| Fail::Broken),
    }
}

/// Seals a dialled connection: a resumption when a ticket is held, else (or when
/// the node refused it) a full handshake that must show `expect`. Whether it resumed.
async fn seal_out(s: &mut TcpStream, held: Option<&Held>, expect: Option<[u8; 32]>) -> Result<(Session, bool), Fail> {
    let mut expect = expect;
    if let Some(h) = held {
        if let Some(session) = resume(s, h).await? {
            return Ok((session, true));
        }
        // The node is the one the ticket was made with only if it shows that key again.
        expect = expect.or(Some(h.peer));
    }
    let hs = Handshake::dial(expect).map_err(|_| Fail::Broken)?;
    shake(s, hs, None).await.map(|session| (session, false))
}

/// What a node that seals does with a dialler's first frame `f`: the keys and
/// whether they were resumed, or `f` back when it is the Hello of a plain
/// connection this node takes. `None` ends the connection.
async fn seal_in(s: &mut TcpStream, sealing: &Sealing, mut f: Frame) -> Option<(Option<Session>, Option<Frame>, bool)> {
    if f.kind == Kind::Resume.number() {
        let given = named(&f.body).and_then(|id| sealing.tickets()?.redeem(&id, unix_now()));
        if let Some((ticket, until)) = given {
            let (m2, session) = Resume::<Os>::answer(&ticket, &f.body).ok()?;
            send(s, Kind::Resume, m2).await.ok()?;
            sealing.tickets()?.give(session.ticket.clone(), until);
            return Some((Some(session), None, true));
        }
        // No such ticket here: say so, and a full handshake follows.
        send(s, Kind::Resume, Vec::new()).await.ok()?;
        f = read_frame(s, FIRST_MAX).await.ok()?;
        if f.kind != Kind::Seal.number() {
            return None;
        }
    }
    if f.kind == Kind::Seal.number() && f.body.len() <= MAX_MESSAGE {
        let hs = Handshake::answer(&sealing.key).ok()?;
        let session = shake(s, hs, Some(&f.body)).await.ok()?;
        sealing.tickets()?.give(session.ticket.clone(), unix_now() + LIFETIME);
        return Some((Some(session), None, false));
    }
    (sealing.mode == Encrypt::On && f.kind == Kind::Hello.number()).then_some((None, Some(f), false))
}

/// Sets up a connection this node accepted: a handshake (or a resumption) when the
/// dialler seals, plain when it sent a Hello and this node takes plain ones.
/// `None` ends it.
pub(crate) async fn answer(mut stream: TcpStream, sealing: &Sealing) -> Option<Link> {
    if sealing.mode == Encrypt::Off {
        return Some(Link::plain(stream, None));
    }
    let go = async {
        let f = read_frame(&mut stream, FIRST_MAX).await.ok()?;
        seal_in(&mut stream, sealing, f).await
    };
    let (session, first, resumed) = tokio::time::timeout(HANDSHAKE_TIME, go).await.ok()??;
    Some(Link { stream, session, first, resumed })
}

/// Opens a connection to `addr` the way `via` says and seals it as `seal` and the
/// mode say. `None` when it cannot be opened or must not be.
pub(crate) async fn dial(via: Via, addr: &str, seal: Seal, sealing: &Sealing) -> Option<Link> {
    let expect = match (sealing.mode, seal) {
        (Encrypt::Off, _) => return Some(Link::plain(socks::connect(via, addr).await.ok()?, None)),
        (Encrypt::Only, Seal::Plain) => return None,
        (Encrypt::On, Seal::Plain) => return Some(Link::plain(socks::connect(via, addr).await.ok()?, None)),
        (_, Seal::Key(k)) => Some(k),
        (_, Seal::Unknown) => None,
    };
    let stream = socks::connect(via, addr).await.ok()?;
    match over(stream, addr, expect, sealing).await {
        Ok(link) => Some(link),
        // A node no record named a key for, that does not seal: plain in mode "on".
        Err(Fail::NotSealed) if expect.is_none() && sealing.mode == Encrypt::On => Some(Link::plain(socks::connect(via, addr).await.ok()?, None)),
        Err(_) => None,
    }
}

/// Seals `stream`, already open to `addr`, as the dialling side: a connection met
/// through a door (`crate::punch`), which cannot be opened again plain.
pub(crate) async fn dial_on(stream: TcpStream, addr: &str, seal: Seal, sealing: &Sealing) -> Option<Link> {
    let expect = match (sealing.mode, seal) {
        (Encrypt::Off, _) | (Encrypt::On, Seal::Plain) => return Some(Link::plain(stream, None)),
        (Encrypt::Only, Seal::Plain) => return None,
        (_, Seal::Key(k)) => Some(k),
        (_, Seal::Unknown) => None,
    };
    over(stream, addr, expect, sealing).await.ok()
}

/// The dialler's handshake on `stream` (a resumption when a ticket for `addr` is
/// held), keeping the ticket it gives.
async fn over(mut stream: TcpStream, addr: &str, expect: Option<[u8; 32]>, sealing: &Sealing) -> Result<Link, Fail> {
    let held = sealing.tickets().and_then(|mut t| t.take(addr, expect, unix_now()));
    let (session, resumed) = tokio::time::timeout(HANDSHAKE_TIME, seal_out(&mut stream, held.as_ref(), expect)).await.map_err(|_| Fail::Broken)??;
    // A resumption hands on the lapse of the full handshake it descends from.
    let until = held.filter(|_| resumed).map_or_else(|| unix_now() + LIFETIME, |h| h.until);
    if let (Some(peer), Some(mut t)) = (session.peer, sealing.tickets()) {
        t.keep(addr, Held { ticket: session.ticket.clone(), peer, until });
    }
    Ok(Link::sealed(stream, session, resumed))
}

#[cfg(test)]
#[path = "seal_tests.rs"]
mod tests;
