//! The mainline DHT rendezvous over UDP: one search for the network's info-hash
//! from the bootstrap nodes, then an announce of this node's port if others can
//! dial it. The pure part is `n333_dht::mainline`.

use n333_dht::krpc::NodeId;
use n333_dht::mainline::Search;
use std::net::{SocketAddr, SocketAddrV4};
use std::time::Duration;
use tokio::time::Instant;

/// How long one round of questions waits for answers.
const ROUND: Duration = Duration::from_secs(1);

/// Rounds before a search gives up.
const ROUNDS: usize = 16;

/// Searches for the peers announced under `info_hash`, announces `port` if given,
/// and returns the peers met. `own` is a random node id for this search only.
pub(crate) async fn rendezvous(bootstrap: Vec<SocketAddrV4>, info_hash: NodeId, own: NodeId, port: Option<u16>) -> Vec<SocketAddr> {
    let Ok(sock) = crate::egress::udp(SocketAddr::from(([0, 0, 0, 0], 0))) else {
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

#[cfg(test)]
mod tests {
    use super::*;
    use n333_dht::krpc::{Body, Message, Query, Response, encode};
    use n333_dht::mainline::{ALPHA, NEAREST};
    use std::net::Ipv4Addr;

    /// IPv4 and UDP headers of one datagram.
    const HEADERS: usize = 28;

    #[test]
    fn announcing_on_its_timer_costs_a_node_little() {
        let (id, a) = ([7u8; 20], SocketAddrV4::new(Ipv4Addr::new(192, 0, 2, 1), 6881));
        let tid = vec![0, 1];
        let ask = encode(&Message { tid: tid.clone(), body: Body::Query { id, query: Query::GetPeers(id) } }).len();
        // A large answer: eight nodes, 32 peers, a 20-byte token.
        let full = Response { id, nodes: vec![(id, a); 8], values: vec![a; 32], token: Some(vec![9; 20]) };
        let answer = encode(&Message { tid: tid.clone(), body: Body::Response(full) }).len();
        let announce =
            encode(&Message { tid: tid.clone(), body: Body::Query { id, query: Query::Announce { info_hash: id, port: 3333, token: vec![9; 20] } } }).len();
        let ack = encode(&Message { tid, body: Body::Response(Response { id, nodes: vec![], values: vec![], token: None }) }).len();
        let per_search = ROUNDS * ALPHA * (ask + answer + 2 * HEADERS) + NEAREST * (announce + ack + 2 * HEADERS);
        let per_hour = per_search as u64 * 3600 / crate::entry::ANNOUNCE_EVERY;
        n333_modkit::outln!(
            "mainline: query {ask} B, answer {answer} B, announce {announce} B, ack {ack} B; at most {per_search} B a search, {per_hour} B an hour"
        );
        assert!(per_hour < 100_000, "{per_hour}");
    }
}
