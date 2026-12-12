//! `n333-lab eclipse N K M`: a burst of fresh identities against the neighbour
//! sets of nodes that watch K of N (design 2.5, 2.7; owner B58: "make hundreds of
//! millions of nodes centrally and eat every light node").
//!
//! The honest population runs [`WARMUP`] epochs, then one operator starts M
//! identities for each honest one at once, in [`GROUPS`] /16s, every one of them
//! present in every epoch from then on and never re-signing (the steadiest an
//! attacker can be). Each light node keeps its sample on the real watch table and
//! chooses its neighbours with the engine's own functions
//! (`n333_engine::policy`) under four rules, on the same population:
//!
//! - `none`: no age (every candidate the same age): the slots go by secret and
//!   network group only.
//! - `present`: the age before 2026-12-05, the epochs counted present of the last
//!   333, nothing kept past K.
//! - `age`: the age now (`policy::age`), nothing kept past K.
//! - `age+keep`: the age now, and the neighbours and the next oldest kept past K
//!   (`policy::keep`), as the engine does.
//!
//! Printed per rule at epochs after the burst: the attacker's share of the
//! neighbour slots, the light nodes whose every neighbour is the attacker's, the
//! attacker's share of the table, and the share of slots held by honest
//! identities that joined after the burst (new honest nodes still get in).

use crate::observers::Nearest;
use crate::population::{HABITS, Habits, Noise, Population, Signed, slot_of};
use n333_engine::policy::{Candidate, RESEED_EPOCHS, SECRET_SLOTS, age, choose, keep};
use n333_wire::Identity;
use std::net::{IpAddr, Ipv4Addr};

/// Epochs the honest network runs first: more than the 333-epoch window.
const WARMUP: u64 = 400;
/// Light nodes per rule.
const OBSERVERS: usize = 8;
/// Neighbours (the program default).
const NEIGHBOURS: usize = 8;
/// The attacker's wide IP groups (/16s).
const GROUPS: usize = 64;
/// Epochs after the burst at which the shares are printed.
const AT: [u64; 9] = [1, 8, 32, 128, 255, 256, 512, 1_023, 1_100];
/// Epochs between two sweeps of records within the reach (reconciliation brings
/// them in the engine; the burst's records come in as they are signed).
const SWEEP: u64 = 8;
/// The epoch the run starts at.
const START: u64 = 10_000;

#[derive(Clone, Copy, PartialEq, Eq)]
enum Rule {
    None,
    Present,
    Age,
    Keep,
}

const RULES: [(Rule, &str); 4] = [(Rule::None, "none"), (Rule::Present, "present"), (Rule::Age, "age"), (Rule::Keep, "age+keep")];

/// One light node under one rule.
struct Light {
    rule: Rule,
    o: Nearest,
    secrets: Vec<[u8; 32]>,
    chosen: Vec<Identity>,
}

/// The address of the identity in `slot`: an honest one in a /16 of its own
/// (drawn from its slot and holder), the attacker's in one of [`GROUPS`] /16s.
fn ip_of(pop: &Population, slot: u32, inc: u32) -> IpAddr {
    let s = pop.slots.get(slot as usize);
    if s.is_some_and(|s| s.sybil) {
        let g = u8::try_from(slot as usize % GROUPS).unwrap_or(0);
        let [.., a, b] = slot.to_be_bytes();
        return IpAddr::V4(Ipv4Addr::new(66, g, a, b));
    }
    let mut x = [0u8; 8];
    x[..4].copy_from_slice(&slot.to_be_bytes());
    x[4..].copy_from_slice(&inc.to_be_bytes());
    let [a, b, c, ..] = n333_crypto::hash(b"333.lab.ip", &x);
    IpAddr::V4(Ipv4Addr::new(a | 128, b, c, 1))
}

impl Light {
    /// Chooses the neighbours of this epoch as the engine does: from the
    /// candidates that run now, and keeps what the rule keeps.
    fn choose(&mut self, pop: &Population, noise: &mut Noise) {
        let e = pop.epoch;
        if e.is_multiple_of(RESEED_EPOCHS)
            && let Some(s) = self.secrets.get_mut(usize::try_from((e / RESEED_EPOCHS) % SECRET_SLOTS as u64).unwrap_or(0))
        {
            for (i, b) in noise.u64().to_be_bytes().into_iter().enumerate() {
                if let Some(x) = s.get_mut(i) {
                    *x = b;
                }
            }
        }
        let w = &self.o.watch;
        let cands: Vec<Candidate> = w
            .iter()
            .map(|x| {
                let (slot, inc) = slot_of(&x.id);
                let a = match self.rule {
                    Rule::None => 0,
                    Rule::Present => w.present(x),
                    Rule::Age | Rule::Keep => age(w.present(x), w.absent(x), x.first_seen, e),
                };
                Candidate { id: x.id, ip: Some(ip_of(pop, slot, inc)), age: a }
            })
            .collect();
        let up: Vec<Candidate> = cands
            .iter()
            .filter(|c| {
                let (slot, inc) = slot_of(&c.id);
                pop.present(slot, inc)
            })
            .copied()
            .collect();
        self.chosen = choose(&up, &[], NEIGHBOURS, &self.secrets);
        if self.rule == Rule::Keep {
            self.o.kept = keep(&cands, &self.chosen, &self.secrets);
        }
    }
}

/// Shares of one rule's light nodes in one epoch.
#[derive(Default, Clone, Copy)]
struct Shares {
    attacker: f64,
    eclipsed: f64,
    table: f64,
    newcomers: f64,
}

fn shares(lights: &[&Light], pop: &Population, burst: u64) -> Shares {
    let sybil = |id: &Identity| pop.slots.get(slot_of(id).0 as usize).is_some_and(|s| s.sybil);
    let newer = |l: &Light, id: &Identity| !sybil(id) && l.o.watch.find(id).is_some_and(|(_, x)| u64::from(x.first_seen) > burst);
    let n = lights.len().max(1) as f64;
    let mut s = Shares::default();
    for l in lights {
        let slots = l.chosen.len().max(1) as f64;
        let held = l.chosen.iter().filter(|id| sybil(id)).count();
        s.attacker += held as f64 / slots / n;
        s.eclipsed += f64::from(u8::from(held == l.chosen.len() && held > 0)) / n;
        s.table += l.o.watch.iter().filter(|x| sybil(&x.id)).count() as f64 / l.o.watch.len().max(1) as f64 / n;
        s.newcomers += l.chosen.iter().filter(|id| newer(l, id)).count() as f64 / slots / n;
    }
    s
}

/// Eight light nodes a rule, each holding the first K of the population.
fn lights(k: usize, records: &[Signed], noise: &mut Noise) -> Vec<Light> {
    let mut lights = Vec::new();
    for (rule, _) in RULES {
        for _ in 0..OBSERVERS {
            let mut o = Nearest::new(k, noise.u64(), START);
            o.take(records, START);
            let secrets = (0..=SECRET_SLOTS).map(|_| n333_crypto::hash(b"333.lab.secret", &noise.u64().to_be_bytes())).collect();
            lights.push(Light { rule, o, secrets, chosen: Vec::new() });
        }
    }
    lights
}

/// Adds one epoch, `after` the burst, to each rule's means; prints it at `AT`.
fn report(lights: &[Light], pop: &Population, burst: u64, after: u64, means: &mut [Shares; 4]) {
    let last = AT.last().copied().unwrap_or(1) as f64;
    for (r, (rule, name)) in RULES.iter().enumerate() {
        let of: Vec<&Light> = lights.iter().filter(|l| l.rule == *rule).collect();
        let s = shares(&of, pop, burst);
        if let Some(mean) = means.get_mut(r) {
            mean.attacker += s.attacker / last;
            mean.eclipsed += s.eclipsed / last;
        }
        if AT.contains(&after) {
            println!(
                "  epoch +{after:<5} {name:<9} attacker neighbours {:5.1}%  all-attacker nodes {:5.1}%  attacker in table {:5.1}%  newcomers' slots {:4.1}%",
                s.attacker * 100.0,
                s.eclipsed * 100.0,
                s.table * 100.0,
                s.newcomers * 100.0
            );
        }
    }
}

/// The run: N honest identities, light nodes watching K, M attacker identities
/// per honest one. `split`: an honest identity that changes address keeps its
/// sample key (a where record, not a new address record: spec/sample.md 2), so
/// it keeps its place, and its age, in the tables that held it.
pub(crate) fn eclipse(n: usize, k: usize, m: usize, split: bool) {
    let mut pop = Population::new(n, Habits { split, ..HABITS }, 3_330 + k as u64, START);
    let mut noise = Noise::new(0xec1 ^ k as u64);
    let records: Vec<Signed> = pop
        .slots
        .iter()
        .enumerate()
        .map(|(i, s)| Signed { joined: false, slot: u32::try_from(i).unwrap_or(u32::MAX), inc: s.inc, key: s.key, stated: u64::from(s.stated) })
        .collect();
    let mut lights = lights(k, &records, &mut noise);
    let burst = START + WARMUP;
    let last = AT.last().copied().unwrap_or(0);
    let mut means = [Shares::default(); 4];
    let moves = if split { "a move keeps the key" } else { "a move signs a new key" };
    println!(
        "ECLIPSE n={n} k={k} attacker {} identities in {GROUPS} /16s at once after {WARMUP} epochs; {OBSERVERS} light nodes per rule, {NEIGHBOURS} neighbours; {moves}",
        n * m
    );
    while pop.epoch < burst + last {
        let mut signed = pop.step();
        if pop.epoch == burst {
            let ids: Vec<(u64, u64)> = (0..n * m).map(|_| (noise.u64(), noise.u64())).collect();
            pop.add_sybils(ids.into_iter(), &mut signed);
        }
        let e = pop.epoch;
        for l in &mut lights {
            l.o.take(&signed, e);
            if e.is_multiple_of(SWEEP) {
                l.o.fill(&pop, e);
            }
            l.o.count(&pop, None, &mut noise);
            l.choose(&pop, &mut noise);
        }
        let Some(after) = e.checked_sub(burst).filter(|a| *a > 0) else {
            continue;
        };
        report(&lights, &pop, burst, after, &mut means);
    }
    for ((_, name), mean) in RULES.iter().zip(means) {
        println!("  mean over {last} epochs {name:<9} attacker neighbours {:5.1}%  all-attacker nodes {:5.1}%", mean.attacker * 100.0, mean.eclipsed * 100.0);
    }
}
