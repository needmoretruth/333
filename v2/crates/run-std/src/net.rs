//! TCP connections: one reader and one writer task per connection, frames in and
//! bytes out over channels to the node's single loop.
//!
//! Memory stays the same however much a peer sends: a reader takes a frame off the
//! socket only when the frames read but not yet handled by the loop, over all
//! connections, leave room for it ([`BUDGET`]); otherwise it waits and TCP slows
//! the sender. The other way, the engine hands a writer a few frames at a time and
//! hears when they are written (`Input::Flushed`).

use crate::node::Input;
use n333_engine::ConnId;
use n333_wire::{Frame, LENGTH_LEN, frame_length};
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
/// How long a dial may take.
const DIAL: Duration = Duration::from_secs(10);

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
pub(crate) fn attach(conn: ConnId, stream: TcpStream, to_node: &UnboundedSender<Input>, budget: &Budget) -> UnboundedSender<Out> {
    let _ = stream.set_nodelay(true);
    let (r, w) = stream.into_split();
    let (tx, rx) = unbounded_channel();
    tokio::spawn(read_frames(conn, r, to_node.clone(), budget.clone()));
    tokio::spawn(write_bytes(conn, w, rx, to_node.clone()));
    tx
}

/// Dials `addr` (an IP address and port; names are not looked up, which would need
/// a thread pool) and reports the result to the loop.
pub(crate) fn dial(conn: ConnId, addr: String, to_node: UnboundedSender<Input>) {
    tokio::spawn(async move {
        let result = match addr.parse::<SocketAddr>() {
            Ok(a) => tokio::time::timeout(DIAL, TcpStream::connect(a)).await.ok().and_then(Result::ok),
            Err(_) => None,
        };
        let _ = to_node.send(match result {
            Some(s) => Input::Connected(conn, s),
            None => Input::Failed(conn),
        });
    });
}

async fn read_frames(conn: ConnId, mut r: OwnedReadHalf, to_node: UnboundedSender<Input>, budget: Budget) {
    loop {
        let mut prefix = [0u8; LENGTH_LEN];
        let ok = matches!(tokio::time::timeout(IDLE, r.read_exact(&mut prefix)).await, Ok(Ok(_)));
        let Some(n) = ok.then(|| frame_length(prefix)).flatten() else {
            break;
        };
        // Waits only for the loop to handle what was read before.
        let Ok(held) = budget.0.clone().acquire_many_owned(Budget::share(n)).await else {
            break;
        };
        let mut body = vec![0u8; n];
        if !matches!(tokio::time::timeout(IDLE, r.read_exact(&mut body)).await, Ok(Ok(_))) {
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

async fn write_bytes(conn: ConnId, mut w: OwnedWriteHalf, mut rx: UnboundedReceiver<Out>, to_node: UnboundedSender<Input>) {
    while let Some(out) = rx.recv().await {
        match out {
            Out::Bytes(b, delay) => {
                if delay > 0 {
                    tokio::time::sleep(Duration::from_millis(u64::from(delay))).await;
                }
                if w.write_all(&b).await.is_err() {
                    break;
                }
                if rx.is_empty() && to_node.send(Input::Flushed(conn)).is_err() {
                    break;
                }
            }
            Out::Close => break,
        }
    }
    let _ = w.shutdown().await;
}
