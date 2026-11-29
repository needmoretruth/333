//! The visit a node pays a meeting point. The server anyone can run is the module
//! `333-mod-meet`.
//!
//! A meeting point keeps the signed address records its visitors leave and hands
//! them to later visitors of the same network. It can hide records, choose which
//! to hand out, or vanish; it cannot make one, because each is signed by its
//! identity and the node at the address must show that identity. It does learn the
//! address of every visitor: that is what a meeting point is.

use crate::socks::{self, Via};
use n333_msg::{Meet, Met};
use n333_wire::{Frame, Identity, Kind, LENGTH_LEN, frame_length};
use std::time::Duration;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpStream;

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

/// Leaves `record` (if any) at the meeting point `name` (`HOST:PORT`) and, if
/// `want`, returns the records it hands out for the network of `genesis` (a node
/// already on the network does not read them: up to [`n333_msg::MEET_MAX`]
/// records of about 30 KB). Directly, the name is resolved here; through Tor, Tor
/// resolves it.
pub(crate) async fn visit(name: String, via: Via, genesis: Identity, record: Option<Vec<u8>>, want: bool) -> Vec<Vec<u8>> {
    let exchange = async {
        let target = match via {
            Via::Direct => crate::entry::resolve(&name).await.first()?.to_string(),
            _ => name,
        };
        let mut s = socks::connect(via, &target).await.ok()?;
        s.write_all(&Frame::of(Kind::Meet.number(), &Meet { genesis, visit: record }).to_bytes()).await.ok()?;
        if !want {
            let _ = s.shutdown().await;
            return None;
        }
        let f = read_frame(&mut s).await?;
        (f.kind == Kind::Met.number()).then(|| f.read::<Met>().ok()).flatten()
    };
    let limit = if via == Via::Direct { EXCHANGE } else { EXCHANGE * 6 };
    tokio::time::timeout(limit, exchange).await.ok().flatten().map_or_else(Vec::new, |m| m.records)
}
