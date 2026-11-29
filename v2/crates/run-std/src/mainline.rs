//! The mainline DHT rendezvous over UDP: one search for the network's info-hash
//! from the bootstrap nodes the user gave, then an announce of this node's port if
//! others can dial it. The pure part is `n333_dht::mainline`.

use n333_dht::krpc::NodeId;
use n333_dht::mainline::Search;
use std::net::{SocketAddr, SocketAddrV4};
use std::time::Duration;
use tokio::net::UdpSocket;
use tokio::time::Instant;

/// How long one round of questions waits for answers.
const ROUND: Duration = Duration::from_secs(1);

/// Rounds before a search gives up.
const ROUNDS: usize = 16;

/// Searches for the peers announced under `info_hash`, announces `port` if given,
/// and returns the peers met. `own` is a random node id for this search only.
pub(crate) async fn rendezvous(bootstrap: Vec<SocketAddrV4>, info_hash: NodeId, own: NodeId, port: Option<u16>) -> Vec<SocketAddr> {
    let Ok(sock) = UdpSocket::bind("0.0.0.0:0").await else {
        return Vec::new();
    };
    let mut search = Search::new(info_hash, own, &bootstrap);
    let mut buf = vec![0u8; 2048];
    for _ in 0..ROUNDS {
        for (to, bytes) in search.questions() {
            let _ = sock.send_to(&bytes, to).await;
        }
        let deadline = Instant::now() + ROUND;
        while search.waiting() > 0 {
            let Ok(Ok((n, from))) = tokio::time::timeout_at(deadline, sock.recv_from(&mut buf)).await else {
                break;
            };
            if let (SocketAddr::V4(from), Some(bytes)) = (from, buf.get(..n)) {
                search.answer(from, bytes);
            }
        }
        search.expire();
        if search.done() {
            break;
        }
    }
    if let Some(port) = port {
        for (to, bytes) in search.announces(port) {
            let _ = sock.send_to(&bytes, to).await;
        }
    }
    search.peers().into_iter().map(SocketAddr::V4).collect()
}
