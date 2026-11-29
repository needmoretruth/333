//! Meeting points: the server anyone can run (`333-nano meet`), and the visit a
//! node pays one.
//!
//! A meeting point keeps the signed address records its visitors leave and hands
//! them to later visitors of the same network. It can hide records, choose which
//! to hand out, or vanish; it cannot make one, because each is signed by its
//! identity and the node at the address must show that identity. It does learn the
//! address of every visitor: that is what a meeting point is.

use n333_meet::Board;
use n333_msg::{Meet, Met};
use n333_wire::{Frame, Identity, Kind, LENGTH_LEN, frame_length};
use std::io;
use std::net::SocketAddr;
use std::sync::{Arc, Mutex};
use std::time::Duration;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::{TcpListener, TcpStream};

/// How long one exchange with a meeting point may take.
const EXCHANGE: Duration = Duration::from_secs(10);

/// Reads one frame.
async fn read_frame(s: &mut TcpStream) -> Option<Frame> {
    let mut prefix = [0u8; LENGTH_LEN];
    s.read_exact(&mut prefix).await.ok()?;
    let mut body = vec![0u8; frame_length(prefix)?];
    s.read_exact(&mut body).await.ok()?;
    Frame::from_bytes(body)
}

/// Leaves `record` (if any) at the meeting point at `addr` and, if `want`, returns
/// the records it hands out for the network of `genesis` (a node already on the
/// network does not read them: up to [`n333_msg::MEET_MAX`] records of about 30 KB).
pub(crate) async fn visit(addr: SocketAddr, genesis: Identity, record: Option<Vec<u8>>, want: bool) -> Vec<Vec<u8>> {
    let exchange = async {
        let mut s = TcpStream::connect(addr).await.ok()?;
        s.write_all(&Frame::of(Kind::Meet.number(), &Meet { genesis, visit: record }).to_bytes()).await.ok()?;
        if !want {
            let _ = s.shutdown().await;
            return None;
        }
        let f = read_frame(&mut s).await?;
        (f.kind == Kind::Met.number()).then(|| f.read::<Met>().ok()).flatten()
    };
    tokio::time::timeout(EXCHANGE, exchange).await.ok().flatten().map_or_else(Vec::new, |m| m.records)
}

/// Answers one visitor.
async fn answer(mut s: TcpStream, from: SocketAddr, board: Arc<Mutex<Board>>) -> Option<()> {
    let f = read_frame(&mut s).await?;
    let m: Meet = (f.kind == Kind::Meet.number()).then(|| f.read().ok()).flatten()?;
    let met = {
        // A poisoned lock means a visit panicked; the board is still whole records.
        let mut b = board.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
        if let Some(r) = &m.visit {
            let kept = b.visit(&m.genesis, from.ip(), r, &mut |k, d, body, scheme, sig| n333_crypto::verify(k, d, body, scheme, sig).is_ok());
            println!("{} visit {}", crate::node::unix_now(), if kept.is_ok() { "kept" } else { "refused" });
        }
        Met { records: b.answer(&m.genesis) }
    };
    s.write_all(&Frame::of(Kind::Met.number(), &met).to_bytes()).await.ok()?;
    s.shutdown().await.ok()
}

/// Runs a meeting point on `listen` until the process ends.
///
/// # Errors
/// When the address cannot be bound.
pub async fn serve(listen: SocketAddr) -> io::Result<()> {
    let listener = TcpListener::bind(listen).await?;
    let board = Arc::new(Mutex::new(Board::new()));
    println!("{} meeting point on {listen}; it learns the address of every visitor", crate::node::unix_now());
    loop {
        let (s, from) = listener.accept().await?;
        let board = Arc::clone(&board);
        tokio::spawn(async move { tokio::time::timeout(EXCHANGE, answer(s, from, board)).await });
    }
}
