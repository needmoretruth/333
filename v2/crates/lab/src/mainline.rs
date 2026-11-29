//! A stand-in for the BitTorrent mainline DHT in the lab: a few nodes that answer
//! `ping`, `find_node`, `get_peers` and `announce_peer` (BEP 5) and know each
//! other, so a 333 node's rendezvous can be tried without touching the public DHT.

use n333_crypto::hash;
use n333_dht::krpc::{Body, Message, NodeId, Query, Response, decode, encode};
use std::collections::{BTreeMap, BTreeSet};
use std::net::{SocketAddr, SocketAddrV4, UdpSocket};

fn id_of(addr: &SocketAddrV4) -> NodeId {
    let d = hash(b"333.lab.mainline", addr.to_string().as_bytes());
    let mut out = [0u8; 20];
    for (o, x) in out.iter_mut().zip(d) {
        *o = x;
    }
    out
}

/// The token a querier at `ip` must bring back to announce.
fn token(secret: &[u8; 32], ip: &SocketAddrV4) -> Vec<u8> {
    hash(b"333.lab.token", &[secret.as_slice(), &ip.ip().octets()].concat()).get(..4).map(<[u8]>::to_vec).unwrap_or_default()
}

/// Answers one query from `from`.
fn answer(
    own: &SocketAddrV4,
    peers: &[SocketAddrV4],
    held: &mut BTreeMap<NodeId, BTreeSet<SocketAddrV4>>,
    secret: &[u8; 32],
    from: SocketAddrV4,
    m: Message,
) -> Option<Message> {
    let Body::Query { query, .. } = m.body else {
        return None;
    };
    let nodes: Vec<(NodeId, SocketAddrV4)> = peers.iter().map(|p| (id_of(p), *p)).collect();
    let mut r = Response { id: id_of(own), ..Response::default() };
    match query {
        Query::Ping => {}
        Query::FindNode(_) => r.nodes = nodes,
        Query::GetPeers(h) => {
            r.nodes = nodes;
            r.values = held.get(&h).map(|s| s.iter().copied().collect()).unwrap_or_default();
            r.token = Some(token(secret, &from));
        }
        Query::Announce { info_hash, port, token: t } => {
            if t != token(secret, &from) {
                return Some(Message { tid: m.tid, body: Body::Error(203) });
            }
            held.entry(info_hash).or_default().insert(SocketAddrV4::new(*from.ip(), port));
            println!("announce {}:{port}", from.ip());
        }
    }
    Some(Message { tid: m.tid, body: Body::Response(r) })
}

/// Runs a stand-in node on `listen` that lists `peers` as its neighbours, until
/// the process ends.
///
/// # Errors
/// When the address cannot be bound.
pub(crate) fn serve(listen: SocketAddrV4, peers: &[SocketAddrV4]) -> std::io::Result<()> {
    let sock = UdpSocket::bind(listen)?;
    let mut secret = [0u8; 32];
    let _ = getrandom::fill(&mut secret);
    let mut held = BTreeMap::new();
    let mut buf = [0u8; 2048];
    println!("stand-in mainline node on {listen}");
    loop {
        let (n, from) = sock.recv_from(&mut buf)?;
        let (SocketAddr::V4(from), Some(m)) = (from, buf.get(..n).and_then(decode)) else {
            continue;
        };
        if let Some(reply) = answer(&listen, peers, &mut held, &secret, from, m) {
            let _ = sock.send_to(&encode(&reply), from);
        }
    }
}
