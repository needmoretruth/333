//! First contacts: how many come from each entry source.
//!
//! Program default, not protocol. A node with no live contact on its network takes
//! candidates from every entry source it runs (same-network discovery, the DHT, the
//! mainline rendezvous, meeting points, a contact file) and dials at most
//! [`SLOTS`] of them, at most [`PER_SOURCE`] from any one source, ranked inside each
//! source by this node's secret. A poisoned source with a million fresh identities
//! still fills only its third; one honest contact among the rest is enough, because
//! the node then takes the union of what all its contacts hold and stops asking the
//! sources.

use crate::rank::{Rank, rank};
use alloc::vec::Vec;
use core::net::SocketAddr;
use n333_wire::Identity;

/// First contacts dialled at once (program default).
pub const SLOTS: usize = 9;

/// The most first contacts from one source: a third of the slots (program default).
pub const PER_SOURCE: usize = SLOTS / 3;

/// A first-contact candidate from an entry source.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Candidate {
    /// The source's number (the caller's numbering).
    pub source: u8,
    /// Where to dial.
    pub addr: SocketAddr,
    /// The identity the source vouched with a signed record, if any: the node that
    /// answers must show it.
    pub id: Option<Identity>,
}

/// The candidates to dial, as indices into `cands`: inside each source the best
/// ranked under `secret`, at most `per_source` from each, `slots` in all, one source
/// after another so every source gets its share before any gets more. An address
/// offered by two sources counts once.
#[must_use]
pub fn choose(cands: &[Candidate], secret: &[u8; 32], slots: usize, per_source: usize) -> Vec<usize> {
    let mut ranked: Vec<(u8, Rank, usize)> = cands
        .iter()
        .enumerate()
        .map(|(i, c)| {
            let tail = c.id.map_or([0u8; 32], |id| id.0);
            (c.source, rank(secret, Some(c.addr.ip()), &[&c.addr.port().to_be_bytes()[..], &tail[..]].concat()), i)
        })
        .collect();
    ranked.sort_unstable();
    let mut sources: Vec<u8> = ranked.iter().map(|r| r.0).collect();
    sources.dedup();
    let mut out: Vec<usize> = Vec::new();
    let addr = |i: usize| cands.get(i).map(|c| c.addr);
    for _round in 0..per_source {
        for s in &sources {
            if out.len() >= slots {
                return out;
            }
            if let Some(i) = ranked.iter().filter(|r| r.0 == *s).map(|r| r.2).find(|i| !out.iter().any(|o| addr(*o) == addr(*i))) {
                out.push(i);
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use core::net::{IpAddr, Ipv4Addr};

    fn cand(source: u8, a: u8, b: u8) -> Candidate {
        Candidate { source, addr: SocketAddr::new(IpAddr::V4(Ipv4Addr::new(10, a, b, 1)), 3333), id: None }
    }

    #[test]
    fn a_flooding_source_gets_its_third_and_no_more() {
        let mut cands: Vec<Candidate> = (0..250u8).map(|k| cand(7, 66, k)).collect();
        cands.push(cand(1, 1, 0));
        cands.push(cand(2, 2, 0));
        cands.push(cand(2, 2, 1));
        let chosen = choose(&cands, &[9; 32], SLOTS, PER_SOURCE);
        let from = |s: u8| chosen.iter().filter(|i| cands[**i].source == s).count();
        assert_eq!(from(7), PER_SOURCE);
        assert_eq!((from(1), from(2)), (1, 2));
        // Alone, a source still gives a node its first contacts.
        assert_eq!(choose(&cands[..250], &[9; 32], SLOTS, PER_SOURCE).len(), PER_SOURCE);
        // The same address from two sources counts once.
        let twice = [cand(1, 5, 5), cand(2, 5, 5)];
        assert_eq!(choose(&twice, &[9; 32], SLOTS, PER_SOURCE).len(), 1);
    }
}
