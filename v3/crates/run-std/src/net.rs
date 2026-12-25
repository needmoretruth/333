//! TCP connections: one reader and one writer task per connection, frames in and
//! bytes out over channels to the node's single loop. On a sealed connection
//! (`crate::seal`) the reader opens chunks and the writer seals them; the frames
//! inside are the same either way.
//!
//! Memory stays the same however much a peer sends: a reader takes a frame off the
//! socket only when the frames read but not yet handled by the loop, over all
//! connections, leave room for it ([`BUDGET`]); otherwise it waits and TCP slows
//! the sender. The other way, the engine hands a writer a few frames at a time and
//! hears when they are written (`Input::Flushed`).

use crate::node::Input;
use crate::seal::{self, Link, Sealing};
use crate::socks::Via;
use n333_engine::{ConnId, Seal};
use n333_seal::{CHUNK_PLAIN, Opener, Sealer, chunk_len};
use n333_wire::{Frame, LENGTH_LEN, frame_length};
use std::io;
use std::net::SocketAddr;
use std::sync::Arc;
use std::time::Duration;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpStream;
use tokio::net::tcp::{OwnedReadHalf, OwnedWriteHalf};
use tokio::sync::mpsc::{UnboundedReceiver, UnboundedSender, unbounded_channel};
use tokio::sync::{OwnedSemaphorePermit, Semaphore};

/// How long a connection may stay silent before it is dropped.
const IDLE: Duration = Duration::from_secs(60);

/// The bytes of frames read but not yet handled, over all connections: two Items
/// frames as this build sends them. A larger frame (a peer may send up to 2 MiB)
/// takes the whole budget and is read alone.
const BUDGET: usize = 256 * 1024;

/// What is left of [`BUDGET`].
#[derive(Clone, Debug)]
pub(crate) struct Budget(Arc<Semaphore>);

impl Budget {
    pub(crate) fn new() -> Self {
        Self(Arc::new(Semaphore::new(BUDGET)))
    }

    /// The share of the budget a frame of `n` bytes holds.
    fn share(n: usize) -> u32 {
        u32::try_from(n.min(BUDGET)).unwrap_or(u32::MAX)
    }
}

/// A frame's share of the budget, given back when the loop drops it.
pub(crate) type Held = OwnedSemaphorePermit;

/// What a writer task is told.
#[derive(Debug)]
pub(crate) enum Out {
    /// Bytes to write after a delay in milliseconds.
    Bytes(Vec<u8>, u32),
    /// Write what is queued, then close.
    Close,
}

/// A connection set up and split into its two halves, ready for frames.
pub(crate) struct Open {
    pub source: Source,
    pub w: OwnedWriteHalf,
    pub sealer: Option<Sealer>,
    /// A frame already read: a plain connection's first one, or the one an
    /// accepted connection was told apart by.
    pub first: Option<Frame>,
    /// Where the connection came from, as this node sees it.
    pub peer: Option<SocketAddr>,
    pub sealed: bool,
    pub resumed: bool,
}

impl From<Link> for Open {
    fn from(link: Link) -> Self {
        let _ = link.stream.set_nodelay(true);
        // A tab's connection through this node's gateway is judged by the tab's address.
        let peer = link.stream.peer_addr().ok().map(crate::gateway::real);
        let (r, w) = link.stream.into_split();
        let (sealed, resumed) = (link.session.is_some(), link.resumed);
        let (sealer, source) = match link.session {
            Some(s) => (Some(s.sealer), Source::Sealed { r, opener: s.opener, plain: Vec::new(), at: 0 }),
            None => (None, Source::Plain(r)),
        };
        Self { source, w, sealer, first: link.first, peer, sealed, resumed }
    }
}

impl std::fmt::Debug for Open {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(if self.sealed { "Open(sealed)" } else { "Open(plain)" })
    }
}

impl Open {
    /// Writes one frame (sealed on a sealed connection).
    pub(crate) async fn send(&mut self, frame: &Frame) -> io::Result<()> {
        write_out(&mut self.w, self.sealer.as_mut(), &frame.to_bytes()).await
    }
}

/// Starts the tasks of an open connection; returns its writer's channel.
pub(crate) fn attach(conn: ConnId, link: impl Into<Open>, to_node: &UnboundedSender<Input>, budget: &Budget) -> UnboundedSender<Out> {
    let Open { source, w, sealer, first, .. } = link.into();
    let (tx, rx) = unbounded_channel();
    tokio::spawn(read_frames(conn, source, first, to_node.clone(), budget.clone()));
    tokio::spawn(write_bytes(conn, w, sealer, rx, to_node.clone()));
    tx
}

/// The largest first frame of an accepted connection: a Hello or a Punch frame is
/// far smaller.
const FIRST_MAX: usize = 16 * 1024;

/// Sets up a connection the listener accepted (`crate::seal::answer`) and reads
/// its first frame: a Punch frame goes to the doors this node holds
/// (`crate::door`), anything else to the loop. One that may not stay is closed here.
pub(crate) fn accepted(stream: TcpStream, sealing: Arc<Sealing>, to_node: UnboundedSender<Input>, doors: Arc<crate::door::Doors>) {
    tokio::spawn(async move {
        let Some(link) = seal::answer(stream, &sealing).await else {
            return;
        };
        let mut open = Open::from(link);
        if open.first.is_none() {
            match open.source.read_frame(FIRST_MAX, IDLE).await {
                Ok(f) => open.first = Some(f),
                Err(_) => return,
            }
        }
        if open.first.as_ref().is_some_and(|f| f.kind == n333_wire::Kind::Punch.number()) {
            doors.serve(open).await;
        } else {
            let _ = to_node.send(Input::Accepted(open));
        }
    });
}

/// Dials `addr` the way `via` says, seals it the way `seal` and the mode say
/// (`crate::seal::dial`), and reports the result to the loop. When `addr` is the
/// door of `door`, the identity is met through it (`crate::punch`); never through
/// Tor, which would need this machine's own connections.
pub(crate) fn dial(
    conn: ConnId,
    addr: String,
    via: Via,
    seal: Seal,
    door: Option<n333_wire::Identity>,
    sealing: Arc<Sealing>,
    to_node: UnboundedSender<Input>,
) {
    tokio::spawn(async move {
        let link = match door {
            None => seal::dial(via, &addr, seal, &sealing).await,
            Some(id) if via == Via::Direct => crate::punch::through(&addr, id, seal, &sealing).await,
            Some(_) => None,
        };
        let _ = to_node.send(match link {
            Some(link) => Input::Connected(conn, link),
            None => Input::Failed(conn),
        });
    });
}

/// Where a reader's bytes come from: the socket, or the chunks opened from it.
pub(crate) enum Source {
    Plain(OwnedReadHalf),
    Sealed { r: OwnedReadHalf, opener: Opener, plain: Vec<u8>, at: usize },
}

impl Source {
    /// Reads one frame of at most `max` bytes, waiting at most `idle` for each
    /// piece from the socket.
    pub(crate) async fn read_frame(&mut self, max: usize, idle: Duration) -> io::Result<Frame> {
        let mut prefix = [0u8; LENGTH_LEN];
        self.read_exact(&mut prefix, idle).await?;
        let n = frame_length(prefix).filter(|n| *n <= max).ok_or(io::ErrorKind::InvalidData)?;
        let mut body = vec![0u8; n];
        self.read_exact(&mut body, idle).await?;
        Frame::from_bytes(body).ok_or_else(|| io::ErrorKind::InvalidData.into())
    }

    /// Fills `out`, waiting at most `wait` for each piece from the socket.
    async fn read_exact(&mut self, out: &mut [u8], wait: Duration) -> io::Result<()> {
        let idle = |e| io::Error::new(io::ErrorKind::TimedOut, e);
        let (r, opener, plain, at) = match self {
            Self::Plain(r) => {
                tokio::time::timeout(wait, r.read_exact(out)).await.map_err(idle)??;
                crate::traffic::received(out.len());
                return Ok(());
            }
            Self::Sealed { r, opener, plain, at } => (r, opener, plain, at),
        };
        let mut filled = 0;
        while filled < out.len() {
            if *at == plain.len() {
                let mut prefix = [0u8; 2];
                tokio::time::timeout(wait, r.read_exact(&mut prefix)).await.map_err(idle)??;
                let mut chunk = vec![0u8; chunk_len(prefix).ok_or(io::ErrorKind::InvalidData)?];
                tokio::time::timeout(wait, r.read_exact(&mut chunk)).await.map_err(idle)??;
                crate::traffic::received(prefix.len() + chunk.len());
                // A chunk that does not open ends the connection.
                *plain = opener.open(&chunk).map_err(|_| io::ErrorKind::InvalidData)?;
                *at = 0;
            }
            let take = (out.len() - filled).min(plain.len() - *at);
            let from = plain.get(*at..*at + take).ok_or(io::ErrorKind::InvalidData)?;
            out.get_mut(filled..filled + take).ok_or(io::ErrorKind::InvalidData)?.copy_from_slice(from);
            filled += take;
            *at += take;
        }
        Ok(())
    }
}

async fn read_frames(conn: ConnId, mut r: Source, first: Option<Frame>, to_node: UnboundedSender<Input>, budget: Budget) {
    if let Some(f) = first {
        let Ok(held) = budget.0.clone().acquire_many_owned(Budget::share(f.body.len())).await else {
            return;
        };
        if to_node.send(Input::Frame(conn, f, held)).is_err() {
            return;
        }
    }
    loop {
        let mut prefix = [0u8; LENGTH_LEN];
        let ok = r.read_exact(&mut prefix, IDLE).await.is_ok();
        let Some(n) = ok.then(|| frame_length(prefix)).flatten() else {
            break;
        };
        // Waits only for the loop to handle what was read before.
        let Ok(held) = budget.0.clone().acquire_many_owned(Budget::share(n)).await else {
            break;
        };
        let mut body = vec![0u8; n];
        if r.read_exact(&mut body, IDLE).await.is_err() {
            break;
        }
        let Some(frame) = Frame::from_bytes(body) else {
            break;
        };
        if to_node.send(Input::Frame(conn, frame, held)).is_err() {
            return;
        }
    }
    let _ = to_node.send(Input::Closed(conn));
}

/// Writes `b`, sealed chunk by chunk on a sealed connection: a whole sealed copy
/// of what the engine handed over would double the writer's memory.
pub(crate) async fn write_out(w: &mut OwnedWriteHalf, sealer: Option<&mut Sealer>, b: &[u8]) -> io::Result<()> {
    let Some(sealer) = sealer else {
        w.write_all(b).await?;
        crate::traffic::sent(b.len());
        return Ok(());
    };
    for part in b.chunks(CHUNK_PLAIN) {
        let sealed = sealer.seal(part).map_err(|_| io::ErrorKind::InvalidData)?;
        w.write_all(&sealed).await?;
        crate::traffic::sent(sealed.len());
    }
    Ok(())
}

async fn write_bytes(conn: ConnId, mut w: OwnedWriteHalf, mut sealer: Option<Sealer>, mut rx: UnboundedReceiver<Out>, to_node: UnboundedSender<Input>) {
    let mut next = None;
    while let Some(out) = match next.take() {
        Some(out) => Some(out),
        None => rx.recv().await,
    } {
        let Out::Bytes(mut b, delay) = out else {
            break;
        };
        if delay > 0 {
            tokio::time::sleep(Duration::from_millis(u64::from(delay))).await;
        }
        next = gather(&mut b, &mut rx);
        if write_out(&mut w, sealer.as_mut(), &b).await.is_err() {
            break;
        }
        if next.is_none() && rx.is_empty() && to_node.send(Input::Flushed(conn)).is_err() {
            break;
        }
    }
    let _ = w.shutdown().await;
}

/// Adds to `b` what the engine already handed over after it, up to one chunk:
/// the frames of one step go out as one chunk and one segment, not one each (on
/// a sealed connection each chunk costs 18 bytes of length and tag). Returns
/// what it took and could not add (a delayed write, a close, or too much).
fn gather(b: &mut Vec<u8>, rx: &mut UnboundedReceiver<Out>) -> Option<Out> {
    while let Ok(out) = rx.try_recv() {
        match out {
            Out::Bytes(more, 0) if b.len() + more.len() <= CHUNK_PLAIN => b.extend_from_slice(&more),
            other => return Some(other),
        }
    }
    None
}

/// Binds the listening socket and feeds its connections to the loop. Through a
/// Tor transport the node listens on a loopback port only, which the onion service
/// forwards to; others never learn the machine's address.
pub(crate) fn listen(addr: SocketAddr, tx: UnboundedSender<Input>, sealing: Arc<Sealing>, doors: Arc<crate::door::Doors>) -> io::Result<u16> {
    listen_held(addr, tx, sealing, doors).map(|(port, _)| port)
}

/// [`listen`], with the handle that stops listening (the VPN lock moves its
/// listener when the VPN comes up anew, `crate::lock`).
pub(crate) fn listen_held(
    addr: SocketAddr,
    tx: UnboundedSender<Input>,
    sealing: Arc<Sealing>,
    doors: Arc<crate::door::Doors>,
) -> io::Result<(u16, tokio::task::AbortHandle)> {
    let listener = crate::egress::listen(addr)?;
    let port = listener.local_addr()?.port();
    let task = tokio::spawn(async move {
        while let Ok((s, _)) = listener.accept().await {
            if tx.is_closed() {
                return;
            }
            accepted(s, sealing.clone(), tx.clone(), doors.clone());
        }
    });
    Ok((port, task.abort_handle()))
}

/// Opens the listening socket: the user's address, or with a Tor transport a
/// loopback port its onion service forwards to (design 11.2: then nothing that
/// shows this machine's address runs). Without one, also the WebSocket gateway
/// the settings name, answering with `gateway_of`: the node's first identity,
/// the epoch's length and the genesis.
/// `tor`: the node keeps to Tor, ready or not (`crate::hold`). Returns that port.
pub(crate) async fn bind(
    tor: bool,
    settings: &mut crate::home::Settings,
    tx: &UnboundedSender<Input>,
    sealing: &Arc<Sealing>,
    doors: &Arc<crate::door::Doors>,
    gateway_of: Option<(String, u32, Option<n333_wire::Identity>)>,
) -> io::Result<Option<u16>> {
    if !tor {
        // Under the VPN lock the lock listens, on the VPN's address while it is up.
        if let Some(l) = settings.listen.as_ref().filter(|_| settings.vpn.is_none()) {
            let local: SocketAddr = settings.bind.as_ref().unwrap_or(l).parse().map_err(|_| io::ErrorKind::InvalidInput)?;
            listen(local, tx.clone(), sealing.clone(), doors.clone())?;
            // The gateway is a listener too, so it is off under the lock with it.
            if let (Some(ws), Some((id, net, genesis))) = (&settings.websocket, gateway_of) {
                let ws = ws.parse().map_err(|_| io::ErrorKind::InvalidInput)?;
                crate::gateway::start(ws, local, crate::gateway::answer(&format!("{id}@{l}"), net, genesis)).await?;
            }
        }
        return Ok(None);
    }
    // Nothing of this run sees the machine's address: no beacons, no BitTorrent
    // DHT, no --listen, no router asked for a port, no door.
    (settings.nearby, settings.mainline_dht, settings.listen, settings.bind) = (false, false, None, None);
    listen(SocketAddr::from(([127, 0, 0, 1], 0)), tx.clone(), sealing.clone(), doors.clone()).map(Some)
}
