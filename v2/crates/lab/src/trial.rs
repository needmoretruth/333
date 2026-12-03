//! `n333-lab sample N K`: the sampling rules compared on one simulated population
//! of N identities, for a node that watches K. Prints the estimate errors in an
//! honest network with churn, what the chosen rule keeps and sends per epoch, and
//! what each attack buys.

use crate::observers::{HONEST, Heads, Intervals, Nearest, Paths};
use crate::population::{HABITS, Habits, Noise, Population, Signed};
use crate::traffic::Costs;
use std::time::Instant;

/// Observers of each rule (different centres, intervals or sources).
const OBSERVERS: usize = 12;
/// Epochs before measuring: the ghosts of departed identities build up.
const WARMUP: u64 = 120;

/// The epoch the simulation starts at.
const START: u64 = 10_000;

/// Relative errors of one rule, as fractions.
#[derive(Default)]
struct Errors(Vec<f64>);

impl Errors {
    fn add(&mut self, estimate: f64, truth: f64) {
        if truth > 0.0 {
            self.0.push(estimate / truth - 1.0);
        }
    }

    fn line(&self, name: &str) -> String {
        let n = self.0.len().max(1) as f64;
        let mean = self.0.iter().sum::<f64>() / n;
        let rms = (self.0.iter().map(|e| e * e).sum::<f64>() / n).sqrt();
        let mut abs: Vec<f64> = self.0.iter().map(|e| e.abs()).collect();
        abs.sort_by(f64::total_cmp);
        let p95 = abs.get(abs.len() * 95 / 100).copied().unwrap_or_default();
        format!("{name:<22} mean {:+6.2}%  rms {:5.2}%  p95 {:5.2}%  ({} samples)", mean * 100.0, rms * 100.0, p95 * 100.0, self.0.len())
    }
}

/// The observers of every rule over one population.
pub(crate) struct World {
    pub pop: Population,
    pub nearest: Vec<Nearest>,
    pub a1: Vec<Intervals>,
    pub a2: Vec<Intervals>,
    pub heads: Vec<Heads>,
    pub noise: Noise,
}

/// Every current record, as a newcomer's first sync brings them.
fn all_records(pop: &Population) -> Vec<Signed> {
    let at = |i: usize| u32::try_from(i).unwrap_or(u32::MAX);
    pop.slots.iter().enumerate().map(|(i, s)| Signed { joined: false, slot: at(i), inc: s.inc, key: s.key, stated: u64::from(s.stated) }).collect()
}

impl World {
    pub(crate) fn new(n: usize, k: usize, seed: u64, habits: Habits, live: bool) -> Self {
        let pop = Population::new(n, habits, seed, START);
        let mut noise = Noise::new(seed ^ 0x5eed);
        let m = if k >= 1000 { 32 } else { 16 };
        let records = all_records(&pop);
        let mut nearest: Vec<Nearest> = (0..OBSERVERS).map(|_| Nearest::new(k, noise.u64(), START)).collect();
        for o in &mut nearest {
            o.live = live;
            o.take(&records, START);
        }
        let a1 = (0..OBSERVERS).map(|_| Intervals::new(k, m, n, false, &pop, &mut noise)).collect();
        let a2 = (0..OBSERVERS).map(|_| Intervals::new(k, m, n, true, &pop, &mut noise)).collect();
        let heads = (0..4).map(|_| Heads { sources: (0..8).map(|_| noise.u64()).collect(), k }).collect();
        Self { pop, nearest, a1, a2, heads, noise }
    }

    /// One epoch: the population moves, every observer takes the new records and
    /// counts the leaves that reach it.
    pub(crate) fn step(&mut self, paths: &Paths, extra: &[Signed]) -> Vec<Signed> {
        let mut signed = self.pop.step();
        signed.extend_from_slice(extra);
        let lossy = (paths.hostile > 0).then_some(paths);
        let e = self.pop.epoch;
        for o in &mut self.nearest {
            o.take(&signed, e);
            o.fill(&self.pop, e);
            o.count(&self.pop, lossy, &mut self.noise);
        }
        for o in self.a1.iter_mut().chain(self.a2.iter_mut()) {
            o.take(&signed, &self.pop);
            o.count(&self.pop, paths, &mut self.noise);
        }
        signed
    }
}

/// The habits and rule of one comparison: `sample N K EPOCHS [R [MOVES [MODE]]]`
/// with R the re-sign age (0: never), MOVES the address changes per 10,000
/// running epochs, MODE 1 for liveness through leaves and 2 for that and records
/// that name no address.
pub(crate) fn variant(args: &[usize]) -> (Habits, bool) {
    let resign = match args.first() {
        None => HABITS.resign,
        Some(0) => u64::MAX,
        Some(r) => *r as u64,
    };
    let moves = args.get(1).map_or(HABITS.moves, |m| *m as f64 / 10_000.0);
    let mode = args.get(2).copied().unwrap_or(1);
    (Habits { resign, moves, split: mode == 2, ..HABITS }, mode >= 1)
}

/// The honest comparison and the chosen rule's costs.
pub(crate) fn compare(n: usize, k: usize, measure: u64, habits: Habits, live: bool) {
    let t = Instant::now();
    let mut w = World::new(n, k, 333 + k as u64, habits, live);
    println!("SETUP n={n} k={k} {habits:?} live={live} in {:.1} s", t.elapsed().as_secs_f64());
    for _ in 0..WARMUP {
        w.step(&HONEST, &[]);
    }
    let costs = Costs::new();
    let (mut c, mut a1, mut a2, mut b) = (Errors::default(), Errors::default(), Errors::default(), Errors::default());
    let mut per_epoch = Vec::new();
    for i in 0..measure {
        let before: Vec<u64> = w.nearest.first().map(|o| o.watch.iter().map(|e| e.key).collect()).unwrap_or_default();
        let swept = w.nearest.first().map_or(0, |o| o.swept);
        let signed = w.step(&HONEST, &[]);
        let (truth, _) = w.pop.present_count();
        let e = w.pop.epoch;
        // The estimate shown during epoch e + 1 is of epoch e, counted now.
        for o in &w.nearest {
            c.add(o.estimate(e), truth as f64);
        }
        for o in &w.a1 {
            a1.add(o.estimate(), truth as f64);
        }
        for o in &w.a2 {
            a2.add(o.estimate(), truth as f64);
        }
        if i % 10 == 0 {
            for h in &w.heads {
                b.add(h.estimate(&w.pop, n, &HONEST, &mut w.noise), truth as f64);
            }
        }
        if let Some(o) = w.nearest.first() {
            let mut epoch = costs.epoch(o, &before, &signed, &w.pop);
            epoch.records += o.swept - swept;
            per_epoch.push(epoch);
        }
    }
    println!("ERRORS n={n} k={k} (truth: identities present in the epoch)");
    println!("  {}", c.line("C nearest records"));
    println!("  {}", a1.line("A intervals, 1 path"));
    println!("  {}", a2.line("A intervals, 2 paths"));
    println!("  {}", b.line("B heads, K sources"));
    let watched = w.nearest.iter().map(|o| o.watch.len()).sum::<usize>() / OBSERVERS;
    let a_watched = w.a1.iter().map(Intervals::watched).sum::<usize>() / OBSERVERS;
    println!("  watched: C {watched}, A {a_watched}");
    costs.report(n, k, &per_epoch, w.nearest.first());
    if let (Some(a), Some(b)) = (w.nearest.first(), w.nearest.get(1)) {
        let (sent, bytes) = costs.cross(a, b);
        println!("RECONCILE n={n} k={k} with a node of another centre: {sent} symbols sent, {:.0} KB", bytes / 1024.0);
    }
    println!("TIME n={n} k={k} {:.0} s", t.elapsed().as_secs_f64());
}
