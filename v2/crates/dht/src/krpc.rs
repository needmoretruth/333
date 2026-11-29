//! Just enough of the BitTorrent mainline DHT (BEP 5) to meet other 333 nodes.
//!
//! The nodes of one 333 network announce their listening port under one
//! info-hash, the first 20 bytes of `H("333.v2.mainline", genesis)`, and ask for
//! the peers announced under it. What comes back is addresses only, with nothing
//! that proves an identity: they are candidates, and the node that answers there
//! must still show a Hello of the right network. Off by default; mainline nodes
//! learn which addresses ask for and announce the info-hash.

use crate::bencode::{Value, decode as bdecode, encode as bencode};
use alloc::vec::Vec;
use core::net::{Ipv4Addr, SocketAddrV4};
use n333_crypto::{domain, hash};
use n333_wire::Identity;

/// A mainline node id.
pub type NodeId = [u8; 20];

/// The info-hash the nodes of the network of `genesis` meet under.
#[must_use]
pub fn info_hash(genesis: &Identity) -> NodeId {
    let d = hash(domain::MAINLINE, &genesis.0);
    let mut out = [0u8; 20];
    for (o, x) in out.iter_mut().zip(d) {
        *o = x;
    }
    out
}

/// A query.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Query {
    /// `ping`.
    Ping,
    /// `find_node`.
    FindNode(NodeId),
    /// `get_peers`.
    GetPeers(NodeId),
    /// `announce_peer` of a port under an info-hash, with the token `get_peers` gave.
    Announce {
        /// The info-hash.
        info_hash: NodeId,
        /// The port.
        port: u16,
        /// The token.
        token: Vec<u8>,
    },
}

/// A response's contents.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Response {
    /// The answering node.
    pub id: NodeId,
    /// Nodes nearer the target (compact node info).
    pub nodes: Vec<(NodeId, SocketAddrV4)>,
    /// Peers announced under the info-hash (compact peer info).
    pub values: Vec<SocketAddrV4>,
    /// The token for a later announce.
    pub token: Option<Vec<u8>>,
}

/// What a message is.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Body {
    /// A query from node `id`.
    Query {
        /// The asking node.
        id: NodeId,
        /// The query.
        query: Query,
    },
    /// A response.
    Response(Response),
    /// An error with its code.
    Error(i64),
}

/// One KRPC message with its transaction id.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Message {
    /// The transaction id, echoed in the response.
    pub tid: Vec<u8>,
    /// The body.
    pub body: Body,
}

fn compact(addr: &SocketAddrV4) -> [u8; 6] {
    let [a, b, c, d] = addr.ip().octets();
    let [p, q] = addr.port().to_be_bytes();
    [a, b, c, d, p, q]
}

fn uncompact(b: &[u8]) -> Option<SocketAddrV4> {
    let [a, c, d, e, p, q] = <[u8; 6]>::try_from(b).ok()?;
    Some(SocketAddrV4::new(Ipv4Addr::new(a, c, d, e), u16::from_be_bytes([p, q])))
}

fn key(k: &[u8], v: Value) -> (Vec<u8>, Value) {
    (k.to_vec(), v)
}

fn args(id: &NodeId, q: &Query) -> (&'static [u8], Value) {
    let mut a = alloc::vec![key(b"id", Value::bytes(id))];
    let name: &'static [u8] = match q {
        Query::Ping => b"ping",
        Query::FindNode(t) => {
            a.push(key(b"target", Value::bytes(t)));
            b"find_node"
        }
        Query::GetPeers(h) => {
            a.push(key(b"info_hash", Value::bytes(h)));
            b"get_peers"
        }
        Query::Announce { info_hash, port, token } => {
            a.extend([
                key(b"info_hash", Value::bytes(info_hash)),
                key(b"port", Value::Int(i64::from(*port))),
                key(b"token", Value::bytes(token)),
                key(b"implied_port", Value::Int(0)),
            ]);
            b"announce_peer"
        }
    };
    (name, Value::Dict(a))
}

fn response(r: &Response) -> Value {
    let mut d = alloc::vec![key(b"id", Value::bytes(&r.id))];
    if !r.nodes.is_empty() {
        let nodes: Vec<u8> = r.nodes.iter().flat_map(|(id, a)| id.iter().copied().chain(compact(a))).collect();
        d.push(key(b"nodes", Value::Bytes(nodes)));
    }
    if !r.values.is_empty() {
        d.push(key(b"values", Value::List(r.values.iter().map(|a| Value::bytes(&compact(a))).collect())));
    }
    if let Some(t) = &r.token {
        d.push(key(b"token", Value::bytes(t)));
    }
    Value::Dict(d)
}

/// Encodes a message.
#[must_use]
pub fn encode(m: &Message) -> Vec<u8> {
    let mut d = alloc::vec![key(b"t", Value::bytes(&m.tid))];
    match &m.body {
        Body::Query { id, query } => {
            let (name, a) = args(id, query);
            d.extend([key(b"y", Value::bytes(b"q")), key(b"q", Value::bytes(name)), key(b"a", a)]);
        }
        Body::Response(r) => d.extend([key(b"y", Value::bytes(b"r")), key(b"r", response(r))]),
        Body::Error(code) => d.extend([key(b"y", Value::bytes(b"e")), key(b"e", Value::List(alloc::vec![Value::Int(*code), Value::bytes(b"error")]))]),
    }
    bencode(&Value::Dict(d))
}

fn id20(v: Option<&Value>) -> Option<NodeId> {
    <[u8; 20]>::try_from(v?.as_bytes()?).ok()
}

fn read_query(v: &Value) -> Option<Body> {
    let a = v.get(b"a")?;
    let id = id20(a.get(b"id"))?;
    let query = match v.get(b"q")?.as_bytes()? {
        b"ping" => Query::Ping,
        b"find_node" => Query::FindNode(id20(a.get(b"target"))?),
        b"get_peers" => Query::GetPeers(id20(a.get(b"info_hash"))?),
        b"announce_peer" => {
            let port = u16::try_from(a.get(b"port")?.as_int()?).ok()?;
            Query::Announce { info_hash: id20(a.get(b"info_hash"))?, port, token: a.get(b"token")?.as_bytes()?.to_vec() }
        }
        _ => return None,
    };
    Some(Body::Query { id, query })
}

fn read_response(r: &Value) -> Option<Body> {
    let id = id20(r.get(b"id"))?;
    let nodes = match r.get(b"nodes").and_then(Value::as_bytes) {
        Some(b) => b.chunks_exact(26).filter_map(|c| Some((<[u8; 20]>::try_from(c.get(..20)?).ok()?, uncompact(c.get(20..)?)?))).collect(),
        None => Vec::new(),
    };
    let values = match r.get(b"values") {
        Some(Value::List(l)) => l.iter().filter_map(|v| uncompact(v.as_bytes()?)).collect(),
        _ => Vec::new(),
    };
    let token = r.get(b"token").and_then(Value::as_bytes).map(<[u8]>::to_vec);
    Some(Body::Response(Response { id, nodes, values, token }))
}

/// Decodes a datagram; `None` for anything that is not a KRPC message this module
/// reads.
#[must_use]
pub fn decode(bytes: &[u8]) -> Option<Message> {
    let v = bdecode(bytes)?;
    let tid = v.get(b"t")?.as_bytes()?.to_vec();
    let body = match v.get(b"y")?.as_bytes()? {
        b"q" => read_query(&v)?,
        b"r" => read_response(v.get(b"r")?)?,
        b"e" => match v.get(b"e")? {
            Value::List(l) => Body::Error(l.first()?.as_int()?),
            _ => return None,
        },
        _ => return None,
    };
    Some(Message { tid, body })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn queries_and_responses_round_trip() {
        let id = [7u8; 20];
        let h = info_hash(&Identity([1; 32]));
        for query in [Query::Ping, Query::FindNode(h), Query::GetPeers(h), Query::Announce { info_hash: h, port: 3333, token: alloc::vec![1, 2] }] {
            let m = Message { tid: b"aa".to_vec(), body: Body::Query { id, query } };
            assert_eq!(decode(&encode(&m)), Some(m));
        }
        let peer = SocketAddrV4::new(Ipv4Addr::new(10, 33, 0, 2), 3333);
        let r = Response { id, nodes: alloc::vec![(h, peer)], values: alloc::vec![peer], token: Some(alloc::vec![9]) };
        let m = Message { tid: b"bb".to_vec(), body: Body::Response(r) };
        assert_eq!(decode(&encode(&m)), Some(m));
        // BEP 5's own example of a ping.
        let ping = b"d1:ad2:id20:abcdefghij0123456789e1:q4:ping1:t2:aa1:y1:qe";
        assert_eq!(decode(ping).map(|m| m.body), Some(Body::Query { id: *b"abcdefghij0123456789", query: Query::Ping }));
        assert_eq!(encode(&decode(ping).unwrap()), ping);
    }
}
