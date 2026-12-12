//! `n333-lab route N K EPOCHS`: whether every node that samples an identity gets
//! the identity's leaf each epoch when N is far above K², with leaves moving the
//! way the engine moves them (spec/sample.md 5):
//!
//! - the identity pushes its leaf to the holders of its key, found by the
//!   engine's DHT lookup;
//! - every sixteenth of an epoch a node asks, for each bucket of its table that
//!   holds keys whose leaves it lacks, one contact of that bucket (in turn, a
//!   different one each round): any contact there is nearer those keys than the
//!   node, so it samples them too;
//! - from the eighth round of each epoch on it also asks a missing identity's own node, when
//!   that node takes connections.
//!
//! A node keeps a leaf only of an identity it samples (its key nearer than the
//! node's reach, the distance of its K+1-th nearest key). A leaf counts while it
//! arrives in its epoch or the next (RECEIVE_WINDOW), so 31 rounds. Every identity
//! runs; truth is N. The observers run the real watch table and estimate.

use crate::observers::Nearest;
use crate::population::{HABITS, Habits, Population, Signed, slot_of};
use crate::routing::{HOLDERS, Net, bucket_of, dialable, mix, route_of};
use n333_dht::{Contact, K as BUCKET};
use std::collections::{HashMap, HashSet};
use std::time::Instant;

/// Observers (each its own centre, so its own sample).
const OBSERVERS: usize = 24;
/// Gather rounds while a leaf counts: two epochs of sixteenths, less the first.
const ROUNDS: u8 = 31;
/// The round of an epoch (counted from 0) a node starts asking missing
/// identities' own nodes, as the engine's `DIRECT_FROM`.
const DIRECT_FROM: u8 = 7;

/// Whether round `r` (1 is the first of the leaf's epoch) asks own nodes: the
/// engine counts its rounds again in each epoch, so a leaf still missing in the
/// next epoch is asked of its own node from that epoch's eighth round on.
const fn direct_round(r: u8) -> bool {
    (r - 1) % 16 >= DIRECT_FROM
}
/// The round from which the lookup an empty bucket started in the first round
/// has filled the bucket (an eighth of an epoch later).
const LOOKED_FROM: u8 = 3;
/// A leaf that never arrives.
const NEVER: u8 = u8::MAX;
/// Every identity runs and none leaves; addresses change and records are renewed.
const ALL_RUN: Habits = Habits { depart: 0.0, stop: 0.0, start: 1.0, moves: 0.01, resign: u64::MAX, split: false };
/// The epoch the simulation starts at.
const START: u64 = 10_000;

/// Which contact of a bucket a node asks in a round.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Order {
    /// The bucket's contacts in turn (one connection per bucket per round).
    Turn,
    /// For each key, its nearest contact first (one connection per key's nearest).
    Nearest,
}

/// One identity's leaf on its way.
struct Leaf {
    slot: u32,
    key: u64,
    dialable: bool,
    holders: Vec<u32>,
}

/// One epoch's routing of leaves.
struct Router<'a> {
    net: &'a Net,
    pop: &'a Population,
    k: usize,
    order: Order,
    direct: bool,
    /// The share of the contacts it could hold that a node's table holds, of 2^64.
    keep: u64,
    reach: HashMap<u32, u64>,
}

impl Router<'_> {
    fn route(&self, slot: u32) -> u64 {
        self.pop.slots.get(slot as usize).map_or(0, |s| route_of(s.id))
    }

    fn reach_of(&mut self, slot: u32) -> u64 {
        if let Some(r) = self.reach.get(&slot) {
            return *r;
        }
        let r = self.net.kth(self.route(slot), self.k + 1);
        self.reach.insert(slot, r);
        r
    }

    /// The contacts a node at `route` asks for `leaf`, in the order of the rounds:
    /// before and after the lookup of the key that an empty bucket starts.
    fn asks(&self, route: u64, leaf: &Leaf) -> (Vec<u32>, Vec<u32>) {
        let Some(j) = bucket_of(route, leaf.key) else {
            return (Vec::new(), Vec::new());
        };
        // The key's bucket, or when it is empty the nearest one above it (no node
        // lies nearer the key than this one: those above hold its holders).
        let mut c = (j..64).map(|b| self.net.bucket_known(route, b, self.keep)).find(|b| !b.is_empty()).unwrap_or_default();
        if self.order == Order::Nearest {
            c.sort_unstable_by_key(|s| self.route(*s) ^ leaf.key);
        }
        // An empty own bucket starts a lookup of the key: the nodes it meets near
        // the key enter the table (all of the bucket, at most 16).
        let own_empty = self.keep < u64::MAX && self.net.bucket_known(route, j, self.keep).is_empty();
        let after = if own_empty { Some(self.net.bucket(route, j)).filter(|b| !b.is_empty()).unwrap_or_else(|| c.clone()) } else { c.clone() };
        (c, after)
    }

    /// The round from which node `route` (slot `me`, if a population node) holds
    /// `leaf`, or [`NEVER`].
    fn got(&mut self, me: Option<u32>, route: u64, leaf: &Leaf, memo: &mut HashMap<u32, u8>) -> u8 {
        if let Some(m) = me {
            if m == leaf.slot || leaf.holders.contains(&m) {
                return 0;
            }
            if let Some(v) = memo.get(&m) {
                return *v;
            }
            memo.insert(m, NEVER);
            // A stopped node does not answer; one that does not sample the key
            // keeps no leaf of it.
            if !self.pop.slots.get(m as usize).is_some_and(|s| s.online) || route ^ leaf.key >= self.reach_of(m) {
                return NEVER;
            }
        }
        let (before, after) = self.asks(route, leaf);
        let mut at = NEVER;
        for r in 1..=ROUNDS {
            if self.direct && direct_round(r) && leaf.dialable {
                at = r;
                break;
            }
            let asks = if r >= LOOKED_FROM { &after } else { &before };
            let Some(&c) = asks.get(usize::from(r - 1) % asks.len().max(1)) else {
                continue;
            };
            let rc = self.route(c);
            if self.got(Some(c), rc, leaf, memo) < r {
                at = r;
                break;
            }
        }
        if let Some(m) = me {
            memo.insert(m, at);
        }
        at
    }
}

/// What the observers saw over the measured epochs.
#[derive(Default)]
struct Tally {
    held: u64,
    by_epoch_end: u64,
    in_window: u64,
    asks: u64,
    epochs: u64,
    errors: Vec<f64>,
}

impl Tally {
    fn line(&self, name: &str) -> String {
        let held = self.held.max(1) as f64;
        let n = self.errors.len().max(1) as f64;
        let mean = self.errors.iter().sum::<f64>() / n;
        let rms = (self.errors.iter().map(|e| e * e).sum::<f64>() / n).sqrt();
        let mut abs: Vec<f64> = self.errors.iter().map(|e| e.abs()).collect();
        abs.sort_by(f64::total_cmp);
        let p95 = abs.get(abs.len() * 95 / 100).copied().unwrap_or_default();
        format!(
            "{name:<26} present {:7.3}% (by epoch end {:7.3}%)  estimate mean {:+6.2}% rms {:5.2}% p95 {:5.2}%  asks/epoch {:.0}",
            self.in_window as f64 / held * 100.0,
            self.by_epoch_end as f64 / held * 100.0,
            mean * 100.0,
            rms * 100.0,
            p95 * 100.0,
            self.asks as f64 / self.epochs.max(1) as f64,
        )
    }
}

/// One observer's epoch: which held identities' leaves reach it and when, and the
/// connections it opens for them (distinct contacts per round).
fn observe(router: &mut Router<'_>, o: &mut Nearest, centre: u64, epoch: u64, t: &mut Tally) {
    let held: Vec<_> = o.watch.iter().map(|e| (e.id, e.key)).collect();
    let mut delivered = Vec::new();
    let mut asked: HashSet<(u8, u32)> = HashSet::new();
    for (id, key) in held {
        let (slot, inc) = slot_of(&id);
        if !router.pop.present(slot, inc) {
            continue;
        }
        let s = router.pop.slots.get(slot as usize).copied().unwrap_or_default();
        let leaf = Leaf { slot, key, dialable: dialable(s.id), holders: router.net.holders(key) };
        let mut memo = HashMap::new();
        let at = router.got(None, centre, &leaf, &mut memo);
        let (before, after) = router.asks(centre, &leaf);
        for r in 1..=at.min(ROUNDS) {
            let asks = if r >= LOOKED_FROM { &after } else { &before };
            if let Some(&c) = asks.get(usize::from(r - 1) % asks.len().max(1)) {
                asked.insert((r, c));
            }
            if router.direct && direct_round(r) && leaf.dialable {
                asked.insert((r, slot | 1 << 31));
            }
        }
        t.held += 1;
        t.by_epoch_end += u64::from(at <= 15);
        if at <= ROUNDS {
            t.in_window += 1;
            delivered.push(id);
        }
    }
    t.asks += asked.len() as u64;
    t.epochs += 1;
    o.count_delivered(epoch, &delivered);
    let (truth, _) = router.pop.present_count();
    t.errors.push(o.estimate(epoch) / truth.max(1) as f64 - 1.0);
}

fn net_of(pop: &Population) -> Net {
    let at = |i: usize| u32::try_from(i).unwrap_or(u32::MAX);
    let mut dial: Vec<(u64, u32)> = pop.slots.iter().enumerate().filter(|(_, s)| dialable(s.id)).map(|(i, s)| (route_of(s.id), at(i))).collect();
    dial.sort_unstable();
    let live = dial.iter().filter(|(_, s)| pop.slots.get(*s as usize).is_some_and(|x| x.online)).copied().collect();
    let mut keys: Vec<u64> = pop.slots.iter().map(|s| s.key).collect();
    keys.sort_unstable();
    Net { dial, live, keys }
}

/// Runs the comparison: N identities, observers watching K, `epochs` measured.
pub(crate) fn route_run(n: usize, k: usize, epochs: u64, churn: bool) {
    let t0 = Instant::now();
    let habits = if churn { HABITS } else { ALL_RUN };
    let mut pop = Population::new(n, habits, 777 + k as u64, START);
    let records: Vec<Signed> = pop
        .slots
        .iter()
        .enumerate()
        .map(|(i, s)| Signed { joined: false, slot: u32::try_from(i).unwrap_or(0), inc: s.inc, key: s.key, stated: u64::from(s.stated) })
        .collect();
    let centres: Vec<u64> = (0..OBSERVERS as u64).map(|i| mix(i ^ 0x0b5e_7e00 ^ n as u64)).collect();
    let mut obs: Vec<Nearest> = centres.iter().map(|c| Nearest::new(k, *c, START)).collect();
    for o in &mut obs {
        o.take(&records, START);
    }
    drop(records);
    let mode = if churn { "churn" } else { "all run" };
    println!("ROUTE SETUP n={n} k={k} {mode} in {:.0} s", t0.elapsed().as_secs_f64());
    let variants = [
        (Order::Turn, false, u64::MAX, "bucket in turn"),
        (Order::Turn, true, u64::MAX, "bucket in turn + direct"),
        (Order::Nearest, true, u64::MAX, "nearest contact + direct"),
        (Order::Turn, true, u64::MAX / 4, "quarter table + lookup"),
    ];
    let mut tallies: Vec<Tally> = variants.iter().map(|_| Tally::default()).collect();
    for _ in 0..epochs {
        let signed = pop.step();
        let e = pop.epoch;
        for o in &mut obs {
            o.take(&signed, e);
        }
        let net = net_of(&pop);
        for ((order, direct, keep, _), t) in variants.iter().zip(tallies.iter_mut()) {
            let mut router = Router { net: &net, pop: &pop, k, order: *order, direct: *direct, keep: *keep, reach: HashMap::new() };
            let mut copies: Vec<Nearest> = obs.iter().map(Nearest::fork).collect();
            for (o, c) in copies.iter_mut().zip(&centres) {
                observe(&mut router, o, *c, e, t);
            }
        }
    }
    for ((_, _, _, name), t) in variants.iter().zip(&tallies) {
        println!("ROUTE n={n} k={k} {mode} {}", t.line(name));
    }
    let net = net_of(&pop);
    report_tables(&net, &pop, &centres, n, k);
    println!("ROUTE TIME n={n} k={k} {:.0} s", t0.elapsed().as_secs_f64());
}

/// The routing table's size at this N, and how often the engine's lookup finds
/// the true holders.
fn report_tables(net: &Net, pop: &Population, centres: &[u64], n: usize, k: usize) {
    let sizes: Vec<(usize, usize)> = centres.iter().map(|c| net.table_size(*c)).collect();
    let contacts = sizes.iter().map(|s| s.0).sum::<usize>() as f64 / sizes.len().max(1) as f64;
    let buckets = sizes.iter().map(|s| s.1).sum::<usize>() as f64 / sizes.len().max(1) as f64;
    let per_bucket = size_of::<Vec<Contact>>() + size_of::<u16>() + 16;
    let bytes = contacts * size_of::<Contact>() as f64 + buckets * per_bucket as f64;
    println!(
        "TABLE n={n} contacts {contacts:.0} in {buckets:.1} buckets, {:.1} KB ({} B a contact, at most {BUCKET} a bucket)",
        bytes / 1024.0,
        size_of::<Contact>()
    );
    let routes = |s: u32| pop.slots.get(s as usize).map_or(0, |x| route_of(x.id));
    let (mut exact, mut found, mut asked, tries) = (0usize, 0usize, 0usize, 200u64);
    for i in 0..tries {
        let x = usize::try_from(mix(i ^ 0x100c) % pop.slots.len().max(1) as u64).unwrap_or(0);
        let Some(s) = pop.slots.get(x) else { continue };
        let truth = net.holders(s.key);
        let live = |s: u32| pop.slots.get(s as usize).is_some_and(|x| x.online);
        let (got, q) = net.lookup(route_of(s.id), s.key, &routes, &live);
        asked += q;
        found += got.iter().filter(|g| truth.contains(g)).count();
        exact += usize::from(got == truth);
    }
    println!(
        "LOOKUP n={n} k={k} {tries} lookups of a key: {:.1}% found all {HOLDERS} true holders, {:.2}% of holders found, {:.1} questions each",
        exact as f64 / tries as f64 * 100.0,
        found as f64 / (tries as f64 * HOLDERS as f64) * 100.0,
        asked as f64 / tries as f64
    );
}

/// `n333-lab table N`: the routing table of a node in a network of N dialable
/// nodes (no population, only routing ids), to show it grows with log N.
pub(crate) fn table_run(n: usize) {
    let mut dial: Vec<(u64, u32)> = (0..n as u64).map(|i| (mix(i ^ 0x7ab1e), u32::try_from(i).unwrap_or(0))).collect();
    dial.sort_unstable();
    let net = Net { dial, live: Vec::new(), keys: Vec::new() };
    let sizes: Vec<(usize, usize)> = (0..24u64).map(|i| net.table_size(mix(i ^ 0xce47e))).collect();
    let contacts = sizes.iter().map(|s| s.0).sum::<usize>() as f64 / 24.0;
    let buckets = sizes.iter().map(|s| s.1).sum::<usize>() as f64 / 24.0;
    let per_bucket = size_of::<Vec<Contact>>() + size_of::<u16>() + 16;
    let bytes = contacts * size_of::<Contact>() as f64 + buckets * per_bucket as f64;
    println!("TABLE n={n} contacts {contacts:.0} in {buckets:.1} buckets, {:.1} KB", bytes / 1024.0);
}
