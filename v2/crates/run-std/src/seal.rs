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
//! is the first frame inside it.

use crate::socks::{self, Via};
use n333_crypto::{Seed, hash};
use n333_engine::Seal;
use n333_seal::{Handshake, MAX_MESSAGE, Session, StaticKey};
use n333_wire::{Frame, Kind, LENGTH_LEN, frame_length};
use std::io;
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

/// The mode and the key, shared by every connection task.
#[derive(Clone)]
pub(crate) struct Sealing {
    pub mode: Encrypt,
    pub key: StaticKey,
}

/// An open connection, ready for frames: plain or sealed.
pub(crate) struct Link {
    pub stream: TcpStream,
    pub session: Option<Session>,
    /// A plain connection's first frame, read to see whether it sealed.
    pub first: Option<Frame>,
}

impl Link {
    const fn plain(stream: TcpStream, first: Option<Frame>) -> Self {
        Self { stream, session: None, first }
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
    Frame::from_bytes(body).ok_or_else(|| io::ErrorKind::InvalidData.into())
}

/// Runs a handshake on `s` to the end; `first` is a message already read.
async fn shake(s: &mut TcpStream, mut hs: Handshake<Os>, first: Option<&[u8]>) -> Result<Session, Fail> {
    if let Some(m) = first {
        hs.take(m).map_err(|_| Fail::Broken)?;
    }
    let mut answered = false;
    while !hs.is_finished() {
        match hs.outgoing().map_err(|_| Fail::Broken)? {
            Some(m) => s.write_all(&Frame { kind: Kind::Seal.number(), body: m }.to_bytes()).await.map_err(|_| Fail::Broken)?,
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

/// Sets up a connection this node accepted: a handshake when the dialler seals,
/// plain when it sent a Hello and this node takes plain ones. `None` ends it.
pub(crate) async fn answer(mut stream: TcpStream, sealing: &Sealing) -> Option<Link> {
    if sealing.mode == Encrypt::Off {
        return Some(Link::plain(stream, None));
    }
    let go = async {
        let f = read_frame(&mut stream, FIRST_MAX).await.ok()?;
        if f.kind == Kind::Seal.number() && f.body.len() <= MAX_MESSAGE {
            let hs = Handshake::answer(&sealing.key).ok()?;
            let session = shake(&mut stream, hs, Some(&f.body)).await.ok()?;
            return Some((Some(session), None));
        }
        (sealing.mode == Encrypt::On && f.kind == Kind::Hello.number()).then_some((None, Some(f)))
    };
    let (session, first) = tokio::time::timeout(HANDSHAKE_TIME, go).await.ok()??;
    Some(Link { stream, session, first })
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
    let mut stream = socks::connect(via, addr).await.ok()?;
    let hs = Handshake::dial(expect).ok()?;
    match tokio::time::timeout(HANDSHAKE_TIME, shake(&mut stream, hs, None)).await {
        Ok(Ok(session)) => Some(Link { stream, session: Some(session), first: None }),
        // A node no record named a key for, that does not seal: plain in mode "on".
        Ok(Err(Fail::NotSealed)) if expect.is_none() && sealing.mode == Encrypt::On => Some(Link::plain(socks::connect(via, addr).await.ok()?, None)),
        _ => None,
    }
}

#[cfg(test)]
#[path = "seal_tests.rs"]
mod tests;
