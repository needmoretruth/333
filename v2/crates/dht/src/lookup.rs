//! An iterative lookup over disjoint paths (S/Kademlia), started from different IP
//! groups.
//!
//! The starting contacts are split by wide IP group: the group nearest the target
//! starts path 0, the next path 1, and so on round the paths. Each path then asks
//! one contact at a time, nearest first, and takes into itself only the contacts no
//! other path has seen, so the paths never share a node. The caller joins what all
//! paths return (records from every holder answered, not the first answer). An
//! attacker who places many routing ids around a target captures the paths that
//! reach it first, but one path that starts at an honest node and meets an honest
//! holder is enough. Program default, not protocol.

use crate::route::{Level, distance, group};
use crate::table::Contact;
use alloc::collections::BTreeSet;
use alloc::vec::Vec;
use n333_wire::Identity;

/// Disjoint paths of a lookup (program default, S/Kademlia's d).
pub const PATHS: usize = 4;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum State {
    New,
    Asked,
    Answered,
    Failed,
}

#[derive(Clone, Debug, Default)]
struct Path {
    /// Candidates nearest the target first.
    cands: Vec<(Contact, State)>,
}

/// One lookup of a 32-byte target.
#[derive(Clone, Debug)]
pub struct Lookup {
    target: [u8; 32],
    paths: Vec<Path>,
    seen: BTreeSet<Identity>,
    k: usize,
}

impl Path {
    fn add(&mut self, c: Contact, target: &[u8; 32], cap: usize) {
        let d = distance(&c.route, target);
        let at = self.cands.partition_point(|(x, _)| distance(&x.route, target) <= d);
        if at < cap {
            self.cands.insert(at, (c, State::New));
            self.cands.truncate(cap);
        }
    }

    /// The `k` nearest candidates that did not fail.
    fn live(&self, k: usize) -> impl Iterator<Item = &(Contact, State)> {
        self.cands.iter().filter(|(_, s)| *s != State::Failed).take(k)
    }

    fn set(&mut self, id: &Identity, state: State) {
        if let Some(c) = self.cands.iter_mut().find(|(c, _)| c.id == *id) {
            c.1 = state;
        }
    }
}

impl Lookup {
    /// A lookup of `target` from `seeds` over `paths` disjoint paths, finishing when
    /// each path's `k` nearest live candidates answered.
    #[must_use]
    pub fn new(target: [u8; 32], seeds: &[Contact], paths: usize, k: usize) -> Self {
        let mut sorted: Vec<Contact> = seeds.to_vec();
        sorted.sort_by_key(|c| distance(&c.route, &target));
        let mut groups: Vec<[u8; 17]> = Vec::new();
        let mut me = Self { target, paths: alloc::vec![Path::default(); paths.max(1)], seen: BTreeSet::new(), k: k.max(1) };
        for c in sorted {
            if !me.seen.insert(c.id) {
                continue;
            }
            let g = group(c.addr.ip(), Level::Wide);
            let rank = groups.iter().position(|x| *x == g).unwrap_or_else(|| {
                groups.push(g);
                groups.len() - 1
            });
            let n = me.paths.len();
            if let Some(p) = me.paths.get_mut(rank % n) {
                p.add(c, &target, 4 * me.k);
            }
        }
        me
    }

    /// The target.
    #[must_use]
    pub const fn target(&self) -> &[u8; 32] {
        &self.target
    }

    /// The contacts to ask now, with their path: on each path with no question
    /// open, its nearest live candidate not yet asked.
    pub fn questions(&mut self) -> Vec<(usize, Contact)> {
        let k = self.k;
        let mut out = Vec::new();
        for (i, p) in self.paths.iter_mut().enumerate() {
            if p.cands.iter().any(|(_, s)| *s == State::Asked) {
                continue;
            }
            let Some(c) = p.live(k).find(|(_, s)| *s == State::New).map(|(c, _)| *c) else {
                continue;
            };
            p.set(&c.id, State::Asked);
            out.push((i, c));
        }
        out
    }

    /// `from` on `path` answered with `nodes`; those no path has seen join this path.
    pub fn answer(&mut self, path: usize, from: &Identity, nodes: &[Contact]) {
        let (target, cap) = (self.target, 4 * self.k);
        let Some(p) = self.paths.get_mut(path) else {
            return;
        };
        p.set(from, State::Answered);
        for c in nodes {
            if self.seen.insert(c.id) {
                p.add(*c, &target, cap);
            }
        }
    }

    /// `from` on `path` could not be asked or did not answer (a contact that already
    /// answered stays answered).
    pub fn failed(&mut self, path: usize, from: &Identity) {
        if let Some(c) = self.paths.get_mut(path).and_then(|p| p.cands.iter_mut().find(|(c, s)| c.id == *from && *s == State::Asked)) {
            c.1 = State::Failed;
        }
    }

    /// Whether every path is finished: nothing open and its `k` nearest live
    /// candidates answered.
    #[must_use]
    pub fn done(&self) -> bool {
        self.paths.iter().all(|p| p.live(self.k).all(|(_, s)| *s == State::Answered))
    }

    /// The contacts that answered, of all paths, nearest first, at most `n`.
    #[must_use]
    pub fn answered(&self, n: usize) -> Vec<Contact> {
        let mut out: Vec<Contact> = self.paths.iter().flat_map(|p| p.cands.iter()).filter(|(_, s)| *s == State::Answered).map(|(c, _)| *c).collect();
        out.sort_by_key(|c| distance(&c.route, &self.target));
        out.truncate(n);
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use core::net::{IpAddr, Ipv4Addr, SocketAddr};

    fn at(k: u16, a: u8, b: u8) -> Contact {
        let [x, y] = k.to_be_bytes();
        let mut id = [0u8; 32];
        id[0] = x;
        id[1] = y;
        Contact::new(Identity(id), SocketAddr::new(IpAddr::V4(Ipv4Addr::new(10, a, b, y)), 3333))
    }

    /// Runs a lookup where `hostile` contacts answer with only each other and the
    /// honest ones hold the record; returns whether any honest holder was asked.
    fn found(paths: usize) -> bool {
        // The attacker holds 10.66/16 and keeps the 40 addresses whose routing ids are
        // nearest the target: the region around it is theirs.
        let target = [0x55; 32];
        let mut hostile: Vec<Contact> = (0..4096u16).map(|k| at(k, 66, u8::try_from(k >> 8).unwrap())).collect();
        hostile.sort_by_key(|c| distance(&c.route, &target));
        hostile.truncate(40);
        let honest: Vec<Contact> = (1000..1003u16).map(|k| at(k, u8::try_from(k - 999).unwrap(), 0)).collect();
        let mut seeds: Vec<Contact> = hostile.iter().take(12).copied().collect();
        seeds.extend(&honest);
        let mut l = Lookup::new(target, &seeds, paths, 8);
        let mut asked_honest = false;
        for _ in 0..100 {
            for (p, c) in l.questions() {
                if honest.contains(&c) {
                    asked_honest = true;
                    l.answer(p, &c.id, &[]);
                } else {
                    l.answer(p, &c.id, &hostile);
                }
            }
        }
        assert!(l.done());
        asked_honest
    }

    #[test]
    fn one_path_from_an_honest_group_reaches_an_honest_holder() {
        assert!(found(PATHS));
        // One path, nearest first: the captured region is all it ever sees.
        assert!(!found(1));
    }
}
