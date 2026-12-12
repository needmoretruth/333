//! Ranking by a secret only this node holds (the idea of Basalt).
//!
//! Program default, not protocol: other implementations may rank otherwise. A rank
//! hashes this node's secret with the candidate's wide IP group, then its site
//! group, then its whole address and identity, and compares in that order. So a
//! slot is won by a uniformly drawn wide group first, whatever the number of
//! addresses in it: an attacker with a million addresses in one /16 has the chance
//! of one honest /16. Nobody else knows the secret, so nobody can place addresses
//! where this node will rank them first. Secrets come from the operating system's
//! randomness and stay in memory.

use crate::route::{Level, group};
use core::net::IpAddr;
use n333_crypto::hash_parts;

/// Local hashing domain of ranks. Not part of the protocol: nothing another node
/// computes depends on it.
const RANK: &[u8] = b"333.nano.rank";

/// A rank: lower wins, compared wide group first, then site, then host.
pub type Rank = [u64; 3];

fn h(secret: &[u8; 32], part: &[u8], tail: &[u8]) -> u64 {
    let d = hash_parts(RANK, &[secret, part, tail]);
    let [a, b, c, e, f, g, i, j, ..] = d;
    u64::from_be_bytes([a, b, c, e, f, g, i, j])
}

/// The rank of a candidate at `ip` (if its address is an IP address) whose identity
/// or other distinguishing bytes are `tail`, under `secret`.
#[must_use]
pub fn rank(secret: &[u8; 32], ip: Option<IpAddr>, tail: &[u8]) -> Rank {
    match ip {
        Some(ip) => [h(secret, &group(ip, Level::Wide), &[]), h(secret, &group(ip, Level::Site), &[]), h(secret, &group(ip, Level::Host), tail)],
        // Without an IP address the candidate is a group of its own.
        None => {
            let x = h(secret, &[], tail);
            [x, x, x]
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use core::net::Ipv4Addr;

    #[test]
    fn a_crowded_group_wins_no_more_often_than_a_lone_address() {
        // 200 addresses in 10.66/16 against one address in each of 10.1/16 and 10.2/16:
        // over many secrets each group wins about a third of the time.
        let mut wins = [0u32; 3];
        for s in 0u32..3000 {
            let secret = n333_crypto::hash(b"test", &s.to_be_bytes());
            let mut best: Option<(Rank, usize)> = None;
            let mut consider = |ip: Ipv4Addr, g: usize| {
                let r = rank(&secret, Some(IpAddr::V4(ip)), &[]);
                if best.is_none_or(|(b, _)| r < b) {
                    best = Some((r, g));
                }
            };
            for k in 0..200u8 {
                consider(Ipv4Addr::new(10, 66, k, 1), 0);
            }
            consider(Ipv4Addr::new(10, 1, 0, 1), 1);
            consider(Ipv4Addr::new(10, 2, 0, 1), 2);
            wins[best.unwrap().1] += 1;
        }
        assert!(wins.iter().all(|w| (800..1200).contains(w)), "{wins:?}");
    }
}
