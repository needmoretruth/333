//! The DHT of a simulated population, built the way the engine builds its own:
//! a node's place is its routing id (its first 8 bytes stand for it here, as they
//! are its sample centre), its table holds up to 16 dialable contacts in each
//! bucket of shared leading bits (n333-dht's table), and the holders of a key are
//! the dialable nodes nearest `key || 0^24`.
//!
//! No table is stored: a node's bucket is drawn when it is needed, from the
//! dialable nodes whose ids fall in it, by a draw fixed by the node and the bucket,
//! so the same node always shows the same table. Buckets nearer the centre than
//! 16 nodes are whole (the engine looks its own centre up each epoch); farther
//! ones hold 16 of their nodes, as a table that keeps the first 16 it met does.

use core::net::{IpAddr, Ipv6Addr, SocketAddr};
use n333_dht::{Contact, K as BUCKET, Lookup, lookup::PATHS};
use n333_wire::Identity;

/// The engine's holders of a key (its `holders` default).
pub(crate) const HOLDERS: usize = 8;

/// A 64-bit mix (splitmix64): the deterministic draws of the simulation.
pub(crate) const fn mix(x: u64) -> u64 {
    let mut z = x.wrapping_add(0x9e37_79b9_7f4a_7c15);
    z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
    z ^ (z >> 31)
}

/// The routing id (first 8 bytes) of the node at identity position `id`: it comes
/// from the node's address, so it is a draw independent of the identity.
pub(crate) const fn route_of(id: u64) -> u64 {
    mix(id ^ 0x726f_7574_6500_0000)
}

/// Whether the node takes connections: seven in ten do.
pub(crate) const fn dialable(id: u64) -> bool {
    mix(id ^ 0x6469_616c_0000_0000) % 10 < 7
}

/// The bucket of `x` around `centre`: the index of the highest bit they differ in
/// (63 - shared leading bits); `None` when they are equal.
pub(crate) const fn bucket_of(centre: u64, x: u64) -> Option<u32> {
    let d = centre ^ x;
    if d == 0 { None } else { Some(63 - d.leading_zeros()) }
}

/// The indices of `v` (sorted by `at`) whose value lies in the block of `2^level`
/// values starting at `lo`.
fn block<T>(v: &[T], at: impl Fn(&T) -> u64, lo: u64, level: u32) -> core::ops::Range<usize> {
    let start = v.partition_point(|x| at(x) < lo);
    let end = match 1u64.checked_shl(level).and_then(|size| lo.checked_add(size)) {
        Some(hi) if level < 64 => v.partition_point(|x| at(x) < hi),
        _ => v.len(),
    };
    start..end.max(start)
}

/// The first value of the block of `2^level` values holding `x`.
const fn floor(x: u64, level: u32) -> u64 {
    if level >= 64 { 0 } else { x & !((1u64 << level) - 1) }
}

/// The population's DHT and keys in one epoch.
pub(crate) struct Net {
    /// The dialable nodes: (routing id, slot), by routing id.
    pub dial: Vec<(u64, u32)>,
    /// The dialable nodes running now (a lookup ends at those that answer).
    pub live: Vec<(u64, u32)>,
    /// Every identity's sample key, sorted.
    pub keys: Vec<u64>,
}

impl Net {
    /// The contacts a node at `route` holds in bucket `j`, in the order its table
    /// took them (a draw fixed by the node and the bucket).
    pub(crate) fn bucket(&self, route: u64, j: u32) -> Vec<u32> {
        let r = block(&self.dial, |x| x.0, floor(route ^ (1u64 << j), j), j);
        let span: Vec<(u64, u32)> = self.dial.get(r).map(<[(u64, u32)]>::to_vec).unwrap_or_default();
        if span.len() <= BUCKET {
            return span.into_iter().map(|x| x.1).collect();
        }
        let mut out: Vec<u32> = Vec::with_capacity(BUCKET);
        let mut i = 0u64;
        while out.len() < BUCKET {
            i += 1;
            let at = usize::try_from(mix(route ^ (u64::from(j) << 56) ^ i.wrapping_mul(0xa076_1d64_78bd_642f)) % span.len() as u64).unwrap_or(0);
            if let Some(&(_, slot)) = span.get(at)
                && !out.contains(&slot)
            {
                out.push(slot);
            }
        }
        out
    }

    /// [`Self::bucket`] of a node that met only some of the nodes it could hold:
    /// each contact stays with odds `keep / 2^64` (a draw fixed by node and
    /// contact), so a bucket can be empty although nodes lie there.
    pub(crate) fn bucket_known(&self, route: u64, j: u32, keep: u64) -> Vec<u32> {
        let mut b = self.bucket(route, j);
        if keep < u64::MAX {
            b.retain(|s| mix(route ^ u64::from(*s).wrapping_mul(0x9e37_79b9_7f4a_7c15) ^ 0x005b_a75e) <= keep);
        }
        b
    }

    /// How many contacts a whole table of a node at `route` holds, and in how many
    /// buckets.
    pub(crate) fn table_size(&self, route: u64) -> (usize, usize) {
        let mut contacts = 0;
        let mut buckets = 0;
        for j in 0..64 {
            let r = block(&self.dial, |x| x.0, floor(route ^ (1u64 << j), j), j);
            if !r.is_empty() {
                contacts += r.len().min(BUCKET);
                buckets += 1;
            }
        }
        (contacts, buckets)
    }

    /// The distance from `c` of the `n`-th nearest key (1-based); `u64::MAX` when
    /// there are fewer keys.
    pub(crate) fn kth(&self, c: u64, n: usize) -> u64 {
        let count = |lo: u64, level: u32| block(&self.keys, |x| *x, lo, level).len();
        if n == 0 || n > self.keys.len() {
            return u64::MAX;
        }
        // The smallest ball (a block holding c) with n keys.
        let mut level = 0u32;
        while level < 64 && count(floor(c, level), level) < n {
            level += 1;
        }
        if level == 0 {
            return 0;
        }
        // Inside it, the n-th lies in the half c is not in: descend bit by bit,
        // the half matching c first (nearer).
        let mut m = n - count(floor(c, level - 1), level - 1);
        let mut p = floor(c ^ (1u64 << (level - 1)), level - 1);
        for b in (0..level - 1).rev() {
            let near = p | (c & (1u64 << b));
            let cnt = count(near, b);
            if m <= cnt {
                p = near;
            } else {
                m -= cnt;
                p = near ^ (1u64 << b);
            }
        }
        p ^ c
    }

    /// The `HOLDERS` running dialable nodes nearest `key`, nearest first.
    pub(crate) fn holders(&self, key: u64) -> Vec<u32> {
        let mut level = 0u32;
        while level < 64 && block(&self.live, |x| x.0, floor(key, level), level).len() < HOLDERS {
            level += 1;
        }
        let r = block(&self.live, |x| x.0, floor(key, level), level);
        let mut near: Vec<(u64, u32)> = self.live.get(r).map(<[(u64, u32)]>::to_vec).unwrap_or_default();
        near.sort_unstable_by_key(|x| x.0 ^ key);
        near.into_iter().take(HOLDERS).map(|x| x.1).collect()
    }

    /// The whole table of the node at `route`, as engine contacts.
    fn table(&self, route: u64, routes: &impl Fn(u32) -> u64) -> Vec<Contact> {
        (0..64).flat_map(|j| self.bucket(route, j)).map(|s| contact(s, routes(s))).collect()
    }

    /// Runs the engine's lookup (n333-dht's disjoint paths) for `key` from the
    /// table of the node at `route`, every node answering with the 8 contacts of
    /// its table nearest the target, as `on_find` does. Returns the slots it ends
    /// with, nearest first, and the questions it asked.
    pub(crate) fn lookup(&self, route: u64, key: u64, routes: &impl Fn(u32) -> u64, live: &impl Fn(u32) -> bool) -> (Vec<u32>, usize) {
        let target = target(key);
        let mut seeds = self.table(route, routes);
        n333_dht::table::nearest_first(&mut seeds, &target);
        seeds.truncate(4 * BUCKET);
        let mut l = Lookup::new(target, &seeds, PATHS, HOLDERS);
        let mut asked = 0usize;
        while !l.done() && asked < 1_000 {
            let q = l.questions();
            if q.is_empty() {
                break;
            }
            for (path, c) in q {
                asked += 1;
                if !live(slot(&c.id)) {
                    l.failed(path, &c.id);
                    continue;
                }
                let mut found = self.table(prefix(&c.route), routes);
                n333_dht::table::nearest_first(&mut found, &target);
                found.truncate(HOLDERS);
                l.answer(path, &c.id, &found);
            }
        }
        (l.answered(HOLDERS).iter().map(|c| slot(&c.id)).collect(), asked)
    }
}

/// `key || 0^24`, the engine's `key_target`.
fn target(key: u64) -> [u8; 32] {
    let mut t = [0u8; 32];
    if let Some(head) = t.get_mut(..8) {
        head.copy_from_slice(&key.to_be_bytes());
    }
    t
}

fn prefix(route: &[u8; 32]) -> u64 {
    let [a, b, c, d, e, f, g, h, ..] = *route;
    u64::from_be_bytes([a, b, c, d, e, f, g, h])
}

fn slot(id: &Identity) -> u32 {
    let [a, b, c, d, ..] = id.0;
    u32::from_be_bytes([a, b, c, d])
}

/// The engine contact of the node in `slot` at routing id `route`: an IPv6
/// address of its own (IPv4 holds only 2^23 places, fewer than 10 million nodes).
fn contact(slot: u32, route: u64) -> Contact {
    let h = mix(u64::from(slot) ^ 0x6164_6472);
    let seg = |s: u32| u16::try_from((h >> s) & 0xffff).unwrap_or(0);
    let ip = IpAddr::V6(Ipv6Addr::new(0x2001 ^ seg(0), seg(16), seg(32), seg(48), 0, 0, 0, 1));
    let mut id = [0u8; 32];
    if let Some(head) = id.get_mut(..4) {
        head.copy_from_slice(&slot.to_be_bytes());
    }
    Contact { id: Identity(id), addr: SocketAddr::new(ip, 3333), route: target(route) }
}
