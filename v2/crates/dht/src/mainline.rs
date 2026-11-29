//! One rendezvous in the BitTorrent mainline DHT: an iterative `get_peers` for the
//! network's info-hash from the bootstrap nodes the user gave, then `announce_peer`
//! to the nearest nodes that handed out a token.
//!
//! Pure: the runtime sends the datagrams, feeds the answers back and says when a
//! round timed out. Bootstrap nodes come only from the user (no built-in public
//! nodes and no name lookups), so a node never contacts the public mainline DHT
//! unless its user asked it to.

use crate::krpc::{Body, Message, NodeId, Query, Response, decode, encode};
use alloc::collections::BTreeSet;
use alloc::vec::Vec;
use core::net::SocketAddrV4;

/// Questions out at once (Kademlia's alpha).
pub const ALPHA: usize = 3;

/// Nodes that must answer before the search ends (and that get the announce).
pub const NEAREST: usize = 8;

/// Most candidates kept, nearest first.
const KEPT: usize = 64;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum State {
    New,
    Asked(u16),
    Answered,
    Failed,
}

#[derive(Clone, Debug)]
struct Cand {
    /// The XOR distance to the info-hash; bootstrap nodes (id unknown) sort last.
    distance: [u8; 20],
    addr: SocketAddrV4,
    state: State,
    token: Option<Vec<u8>>,
}

/// One search under way.
#[derive(Clone, Debug)]
pub struct Search {
    info_hash: NodeId,
    own: NodeId,
    cands: Vec<Cand>,
    peers: BTreeSet<SocketAddrV4>,
    next_tid: u16,
}

fn xor(a: &NodeId, b: &NodeId) -> [u8; 20] {
    let mut out = [0u8; 20];
    for ((o, x), y) in out.iter_mut().zip(a).zip(b) {
        *o = x ^ y;
    }
    out
}

impl Search {
    /// A search for `info_hash` by node `own` (a random id), starting at
    /// `bootstrap`.
    #[must_use]
    pub fn new(info_hash: NodeId, own: NodeId, bootstrap: &[SocketAddrV4]) -> Self {
        let cands = bootstrap.iter().map(|a| Cand { distance: [0xff; 20], addr: *a, state: State::New, token: None }).collect();
        Self { info_hash, own, cands, peers: BTreeSet::new(), next_tid: 0 }
    }

    /// The next `get_peers` datagrams, keeping at most [`ALPHA`] out.
    pub fn questions(&mut self) -> Vec<(SocketAddrV4, Vec<u8>)> {
        let out_now = self.cands.iter().filter(|c| matches!(c.state, State::Asked(_))).count();
        let mut out = Vec::new();
        for _ in out_now..ALPHA {
            let Some(c) = self.cands.iter_mut().find(|c| c.state == State::New) else {
                break;
            };
            self.next_tid = self.next_tid.wrapping_add(1);
            c.state = State::Asked(self.next_tid);
            let m = Message { tid: self.next_tid.to_be_bytes().to_vec(), body: Body::Query { id: self.own, query: Query::GetPeers(self.info_hash) } };
            out.push((c.addr, encode(&m)));
        }
        out
    }

    /// A datagram from `from`: a response to one of this search's questions adds its
    /// nodes, peers and token; anything else is ignored.
    pub fn answer(&mut self, from: SocketAddrV4, bytes: &[u8]) {
        let Some(Message { tid, body: Body::Response(r) }) = decode(bytes) else {
            return;
        };
        let Some(c) = self.cands.iter_mut().find(|c| c.addr == from && matches!(c.state, State::Asked(t) if t.to_be_bytes().as_slice() == tid)) else {
            return;
        };
        c.state = State::Answered;
        c.distance = xor(&r.id, &self.info_hash);
        c.token.clone_from(&r.token);
        self.take(&r);
    }

    fn take(&mut self, r: &Response) {
        self.peers.extend(r.values.iter().copied());
        for (id, addr) in &r.nodes {
            if *id != self.own && !self.cands.iter().any(|c| c.addr == *addr) {
                self.cands.push(Cand { distance: xor(id, &self.info_hash), addr: *addr, state: State::New, token: None });
            }
        }
        self.cands.sort_by_key(|c| c.distance);
        // Drop the farthest candidates not yet asked, never one waiting for an answer.
        while self.cands.len() > KEPT {
            let Some(at) = self.cands.iter().rposition(|c| c.state == State::New || c.state == State::Failed) else {
                break;
            };
            self.cands.remove(at);
        }
    }

    /// How many questions are out.
    #[must_use]
    pub fn waiting(&self) -> usize {
        self.cands.iter().filter(|c| matches!(c.state, State::Asked(_))).count()
    }

    /// The questions out got no answer in time.
    pub fn expire(&mut self) {
        for c in &mut self.cands {
            if matches!(c.state, State::Asked(_)) {
                c.state = State::Failed;
            }
        }
    }

    /// Whether the search is over: the [`NEAREST`] nearest live candidates
    /// answered, or nothing is left to ask.
    #[must_use]
    pub fn done(&self) -> bool {
        let live: Vec<&Cand> = self.cands.iter().filter(|c| c.state != State::Failed).take(NEAREST).collect();
        live.iter().all(|c| c.state == State::Answered)
    }

    /// The peers announced under the info-hash that the search met.
    #[must_use]
    pub fn peers(&self) -> Vec<SocketAddrV4> {
        self.peers.iter().copied().collect()
    }

    /// The `announce_peer` datagrams for `port` to the nearest nodes that gave a
    /// token.
    #[must_use]
    pub fn announces(&mut self, port: u16) -> Vec<(SocketAddrV4, Vec<u8>)> {
        let mut out = Vec::new();
        for c in self.cands.iter().filter(|c| c.state == State::Answered).take(NEAREST) {
            let Some(token) = c.token.clone() else {
                continue;
            };
            self.next_tid = self.next_tid.wrapping_add(1);
            let query = Query::Announce { info_hash: self.info_hash, port, token };
            out.push((c.addr, encode(&Message { tid: self.next_tid.to_be_bytes().to_vec(), body: Body::Query { id: self.own, query } })));
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use core::net::Ipv4Addr;

    fn addr(k: u8) -> SocketAddrV4 {
        SocketAddrV4::new(Ipv4Addr::new(10, 0, 0, k), 6881)
    }

    fn reply(to: &[u8], id: NodeId, nodes: Vec<(NodeId, SocketAddrV4)>, values: Vec<SocketAddrV4>) -> Vec<u8> {
        let tid = decode(to).unwrap().tid;
        encode(&Message { tid, body: Body::Response(Response { id, nodes, values, token: Some(alloc::vec![1]) }) })
    }

    #[test]
    fn a_search_walks_to_the_peers_and_announces() {
        let h = [0x33; 20];
        let mut s = Search::new(h, [1; 20], &[addr(1)]);
        let q = s.questions();
        assert_eq!(q.len(), 1);
        // A stranger's datagram and a reply from the wrong address change nothing.
        s.answer(addr(9), &reply(&q[0].1, [2; 20], alloc::vec![], alloc::vec![addr(99)]));
        assert!(s.peers().is_empty());
        s.answer(addr(1), &reply(&q[0].1, [2; 20], alloc::vec![([0x32; 20], addr(2))], alloc::vec![]));
        let q = s.questions();
        assert_eq!(q.iter().map(|x| x.0).collect::<Vec<_>>(), alloc::vec![addr(2)]);
        s.answer(addr(2), &reply(&q[0].1, [0x32; 20], alloc::vec![], alloc::vec![addr(50)]));
        assert!(s.done());
        assert_eq!(s.peers(), alloc::vec![addr(50)]);
        assert_eq!(s.announces(3333).len(), 2);
        // A silent node fails and the search still ends.
        let mut t = Search::new(h, [1; 20], &[addr(1)]);
        let _ = t.questions();
        t.expire();
        assert!(t.done() && t.questions().is_empty());
    }
}
