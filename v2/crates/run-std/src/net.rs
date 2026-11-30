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
use tokio::net::tcp::{OwnedReadHalf, OwnedWriteHalf};
use tokio::net::{TcpListener, TcpStream};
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

/// Starts the tasks of an open connection; returns its writer's channel.
pub(crate) fn attach(conn: ConnId, link: Link, to_node: &UnboundedSender<Input>, budget: &Budget) -> UnboundedSender<Out> {
    let _ = link.stream.set_nodelay(true);
    let (r, w) = link.stream.into_split();
    let (sealer, source) = match link.session {
        Some(s) => (Some(s.sealer), Source::Sealed { r, opener: s.opener, plain: Vec::new(), at: 0 }),
        None => (None, Source::Plain(r)),
    };
    let (tx, rx) = unbounded_channel();
    tokio::spawn(read_frames(conn, source, link.first, to_node.clone(), budget.clone()));
    tokio::spawn(write_bytes(conn, w, sealer, rx, to_node.clone()));
    tx
}

/// Sets up a connection the listener accepted (`crate::seal::answer`) and hands
/// it to the loop; one that may not stay is closed here.
pub(crate) fn accepted(stream: TcpStream, sealing: Arc<Sealing>, to_node: UnboundedSender<Input>) {
    tokio::spawn(async move {
        if let Some(link) = seal::answer(stream, &sealing).await {
            let _ = to_node.send(Input::Accepted(link));
        }
    });
}

/// Dials `addr` the way `via` says, seals it the way `seal` and the mode say
/// (`crate::seal::dial`), and reports the result to the loop.
pub(crate) fn dial(conn: ConnId, addr: String, via: Via, seal: Seal, sealing: Arc<Sealing>, to_node: UnboundedSender<Input>) {
    tokio::spawn(async move {
        let _ = to_node.send(match seal::dial(via, &addr, seal, &sealing).await {
            Some(link) => Input::Connected(conn, link),
            None => Input::Failed(conn),
        });
    });
}

/// Where a reader's bytes come from: the socket, or the chunks opened from it.
enum Source {
    Plain(OwnedReadHalf),
    Sealed { r: OwnedReadHalf, opener: Opener, plain: Vec<u8>, at: usize },
}

impl Source {
    /// Fills `out`, waiting at most [`IDLE`] for each piece from the socket.
    async fn read_exact(&mut self, out: &mut [u8]) -> io::Result<()> {
        let idle = |e| io::Error::new(io::ErrorKind::TimedOut, e);
        let (r, opener, plain, at) = match self {
            Self::Plain(r) => return tokio::time::timeout(IDLE, r.read_exact(out)).await.map_err(idle)?.map(|_| ()),
            Self::Sealed { r, opener, plain, at } => (r, opener, plain, at),
        };
        let mut filled = 0;
        while filled < out.len() {
            if *at == plain.len() {
                let mut prefix = [0u8; 2];
                tokio::time::timeout(IDLE, r.read_exact(&mut prefix)).await.map_err(idle)??;
                let mut chunk = vec![0u8; chunk_len(prefix).ok_or(io::ErrorKind::InvalidData)?];
                tokio::time::timeout(IDLE, r.read_exact(&mut chunk)).await.map_err(idle)??;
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
        let ok = r.read_exact(&mut prefix).await.is_ok();
        let Some(n) = ok.then(|| frame_length(prefix)).flatten() else {
            break;
        };
        // Waits only for the loop to handle what was read before.
        let Ok(held) = budget.0.clone().acquire_many_owned(Budget::share(n)).await else {
            break;
        };
        let mut body = vec![0u8; n];
        if r.read_exact(&mut body).await.is_err() {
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
async fn write_out(w: &mut OwnedWriteHalf, sealer: Option<&mut Sealer>, b: &[u8]) -> io::Result<()> {
    let Some(sealer) = sealer else {
        return w.write_all(b).await;
    };
    for part in b.chunks(CHUNK_PLAIN) {
        let sealed = sealer.seal(part).map_err(|_| io::ErrorKind::InvalidData)?;
        w.write_all(&sealed).await?;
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
async fn listen(addr: SocketAddr, tx: UnboundedSender<Input>, sealing: Arc<Sealing>) -> io::Result<u16> {
    let listener = TcpListener::bind(addr).await?;
    let port = listener.local_addr()?.port();
    tokio::spawn(async move {
        while let Ok((s, _)) = listener.accept().await {
            if tx.is_closed() {
                return;
            }
            accepted(s, sealing.clone(), tx.clone());
        }
    });
    Ok(port)
}

/// Opens the listening socket: the user's address, or with a Tor transport a
/// loopback port its onion service forwards to (design 11.2: then nothing that
/// shows this machine's address runs). Returns the transport and that port.
pub(crate) async fn bind(
    home: &crate::home::Home,
    settings: &mut crate::home::Settings,
    tx: &UnboundedSender<Input>,
    sealing: &Arc<Sealing>,
) -> io::Result<(Option<String>, Option<u16>)> {
    let transport = n333_modkit::Registry::of_home(&home.dir).transport()?;
    if transport.is_none() {
        if let Some(l) = &settings.listen {
            listen(l.parse().map_err(|_| io::ErrorKind::InvalidInput)?, tx.clone(), sealing.clone()).await?;
        }
        return Ok((None, None));
    }
    // Nothing of this run sees the machine's address: no beacons, no BitTorrent
    // DHT, no --listen.
    (settings.nearby, settings.mainline_dht, settings.listen) = (false, false, None);
    let forward = listen(SocketAddr::from(([127, 0, 0, 1], 0)), tx.clone(), sealing.clone()).await?;
    Ok((transport, Some(forward)))
}
