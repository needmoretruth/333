//! `n333-lab attacks N K`: what the three attacks of the brief buy against each
//! rule, on the simulated population.
//!
//! (a) Sybils crowded into one corner of identity space; (b) an attacker holding
//! some of a node's relays, hiding what passes (relays cannot invent: leaves and
//! records are signed); (c) Sybils placed where one node looks: in its intervals
//! (design A; identities are cheap to grind) or near its centre (the nearest
//! records; only a new signature moves a record key).

use crate::observers::{HONEST, Paths};
use crate::population::Signed;
use crate::trial::World;

/// Epochs before an attack starts, and epochs it is measured over.
const WARMUP: u64 = 100;
const MEASURE: u64 = 40;

/// Mean estimates of each rule's observers over `epochs`, starting with the
/// records `first` (signed by the attacker in the first epoch).
fn run(w: &mut World, paths: &Paths, first: &[Signed], epochs: u64, only: Option<usize>) -> [f64; 3] {
    let mut sums = [0.0; 3];
    let pick = |v: usize| only.map_or(v, |_| 1);
    for i in 0..epochs {
        let extra = if i == 0 { first } else { &[] };
        w.step(paths, extra);
        let e = w.pop.epoch;
        let at = only.unwrap_or(0);
        sums[0] += w.nearest.iter().skip(at).take(pick(w.nearest.len())).map(|o| o.estimate(e)).sum::<f64>() / pick(w.nearest.len()) as f64;
        sums[1] += w.a1.iter().skip(at).take(pick(w.a1.len())).map(|o| o.estimate()).sum::<f64>() / pick(w.a1.len()) as f64;
        sums[2] += w.a2.iter().skip(at).take(pick(w.a2.len())).map(|o| o.estimate()).sum::<f64>() / pick(w.a2.len()) as f64;
    }
    sums.map(|s| s / epochs as f64)
}

fn warm(n: usize, k: usize, seed: u64) -> World {
    let mut w = World::new(n, k, seed, crate::population::HABITS, true);
    for _ in 0..WARMUP {
        w.step(&HONEST, &[]);
    }
    w
}

/// Prints `what` for the rules: the estimate it reached against the honest
/// truth, and the counted identities per signature the attacker paid.
fn show(what: &str, base: [f64; 3], hit: [f64; 3], truth: f64, signatures: f64) {
    let names = ["C nearest", "A 1 path", "A 2 paths"];
    for ((name, b), h) in names.iter().zip(base).zip(hit) {
        let per = if signatures > 0.0 { format!("{:7.2} counted per signature", (h - b) / signatures) } else { String::new() };
        println!(
            "  {what:<34} {name:<10} estimate {:+7.2}% of the honest truth (honest run {:+6.2}%) {per}",
            (h / truth - 1.0) * 100.0,
            (b / truth - 1.0) * 100.0
        );
    }
}

/// Every attack at one size.
pub(crate) fn attacks(n: usize, k: usize) {
    let seed = 777 + k as u64;
    // The honest run every attack is held against (same seed, same population).
    let mut honest = warm(n, k, seed);
    let base = run(&mut honest, &HONEST, &[], MEASURE, None);
    let truth = honest.pop.present_count().0 as f64;
    let base0 = {
        let mut h = warm(n, k, seed);
        run(&mut h, &HONEST, &[], MEASURE, Some(0))
    };
    println!("ATTACKS n={n} k={k} (honest present about {truth:.0})");

    // (a) 2% of N Sybils, every id within 0.1% of identity space; keys from
    // their signatures.
    let mut w = warm(n, k, seed);
    let m = n / 50;
    let corner = w.noise.u64();
    let span = u64::MAX / 1000;
    let ids: Vec<(u64, u64)> = (0..m).map(|_| (corner.wrapping_add(w.noise.u64() % span), w.noise.u64())).collect();
    let mut first = Vec::new();
    w.pop.add_sybils(ids.into_iter(), &mut first);
    let hit = run(&mut w, &HONEST, &first, MEASURE, None);
    show("(a) 2% Sybils in 0.1% of id space", base, hit, truth, m as f64);

    // (b) relays in hostile hands: 2, 3 and all 4 of 4.
    for hostile in [2, 4] {
        let mut w = warm(n, k, seed);
        let paths = Paths { hostile, ..HONEST };
        let hit = run(&mut w, &paths, &[], MEASURE, None);
        show(&format!("(b) {hostile} of 4 relays hide"), base, hit, truth, 0.0);
    }

    // (c) Sybils placed for observer 0. Against A: ground into the intervals,
    // spread over a majority of them. Against C: signatures until a key lands
    // within its reach; only those are kept.
    let budget = (n / 20) as u64;
    let mut w = warm(n, k, seed);
    let (reach, centre) = w.nearest.first().map_or((0, 0), |o| (o.watch.reach(), o.watch.centre()));
    let mut keys = Vec::new();
    for _ in 0..budget {
        let key = w.noise.u64();
        if key ^ centre < reach {
            keys.push((w.noise.u64(), key));
        }
    }
    let landed = keys.len();
    let mut first = Vec::new();
    w.pop.add_sybils(keys.into_iter(), &mut first);
    let hit_c = run(&mut w, &HONEST, &first, MEASURE, Some(0));
    let hit_a1 = aimed_at_intervals(n, k, seed, budget, false);
    let hit_a2 = aimed_at_intervals(n, k, seed, budget, true);
    println!("  (c) budget {budget} signatures; {landed} landed within node 0's reach (C), all {budget} ground into its intervals (A)");
    show("(c) aimed at node 0", base0, [hit_c[0], hit_a1[1], hit_a2[2]], truth, budget as f64);
}

/// Design A's node 0 with `budget` Sybils ground into a majority of its
/// intervals. They are secret only until it asks for their leaves: its pulls
/// name the identities it watches, so the attacker learns them.
fn aimed_at_intervals(n: usize, k: usize, seed: u64, budget: u64, two: bool) -> [f64; 3] {
    let mut w = warm(n, k, seed);
    let a = if two { w.a2.first() } else { w.a1.first() };
    let (starts, width) = a.map_or((Vec::new(), 0), |a| (a.starts.clone(), a.width));
    let majority = starts.len() / 2 + 1;
    let ids: Vec<(u64, u64)> = (0..budget as usize)
        .map(|i| (starts.get(i % majority).copied().unwrap_or_default().wrapping_add(w.noise.u64() % width.max(1)), w.noise.u64()))
        .collect();
    let mut first = Vec::new();
    w.pop.add_sybils(ids.into_iter(), &mut first);
    run(&mut w, &HONEST, &first, MEASURE, Some(0))
}
