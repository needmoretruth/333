//! Age in choosing neighbours (design 2.5): an attacker brings many fresh nodes
//! to a network that ran for a while. How many neighbour slots do they take at an
//! established node and at a node invited after them, and is an honest newcomer
//! still counted in the epoch it joins?

#![allow(clippy::print_stdout, clippy::print_stderr, reason = "a tool of this repository, not a program people run")]
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::indexing_slicing, missing_docs)]

mod sim;

use n333_wire::Identity;
use sim::Net;
use std::collections::BTreeSet;

const NET: u32 = 64;
/// Honest nodes, each in its own /16.
const HONEST: usize = 12;
/// The attacker's fresh nodes.
const FRESH: usize = 48;
/// Epochs the honest network runs before the attacker comes.
const SETTLED: u64 = 24;
/// Epochs the attacker's nodes run before the newcomer is invited.
const BEFORE_NEWCOMER: u64 = 3;
/// Epochs over which the shares are averaged.
const MEASURED: u64 = 6;

/// The share of `at`'s neighbours that are in `attacker`.
fn share(net: &Net, at: usize, attacker: &BTreeSet<Identity>) -> f64 {
    let n = net.node(at).neighbours();
    n.iter().filter(|id| attacker.contains(id)).count() as f64 / n.len().max(1) as f64
}

/// Runs to the last step of the current epoch.
fn to_epoch_end(net: &mut Net) {
    let step = u64::from(NET / 16);
    let e = net.epoch();
    while sim_epoch_after(net, step) == e {
        net.step(step);
    }
}

fn sim_epoch_after(net: &Net, step: u64) -> u64 {
    n333_rules::epoch_at(net.now + step, NET)
}

struct Shares {
    established: f64,
    newcomer: f64,
    /// Honest nodes that counted the honest newcomer present in its join epoch.
    counted: usize,
    /// Honest nodes that chose the honest newcomer as a neighbour in the epochs
    /// measured (no fixed core of old nodes).
    chose: usize,
}

/// The scene with the attacker's nodes spread over `groups` /16s.
fn scene(groups: usize) -> Shares {
    let mut net = Net::new(NET, 5);
    for i in 0..HONEST {
        net.add(Some(&format!("10.{}.0.1:3333", i + 1)));
    }
    net.genesis(0);
    for i in 1..HONEST {
        net.join(i, 0);
    }
    net.run(SETTLED);
    let mut attacker = BTreeSet::new();
    for k in 0..FRESH {
        let m = net.add(Some(&format!("66.{}.{}.1:3333", k % groups + 1, k / groups + 1)));
        attacker.insert(net.id(m));
        net.join(m, 1);
    }
    net.run(BEFORE_NEWCOMER);
    let newcomer = net.add(Some("10.200.0.1:3333"));
    net.join(newcomer, 2);
    to_epoch_end(&mut net);
    let joined = net.id(newcomer);
    let counted = (0..HONEST).filter(|at| net.node(*at).status().identities.iter().any(|m| m.id == joined && m.now)).count();
    let (mut established, mut fresh, mut chose) = (0.0, 0.0, BTreeSet::new());
    for _ in 0..MEASURED {
        net.run(1);
        established += (0..HONEST).map(|at| share(&net, at, &attacker)).sum::<f64>() / HONEST as f64;
        fresh += share(&net, newcomer, &attacker);
        chose.extend((0..HONEST).filter(|at| net.node(*at).neighbours().contains(&joined)));
    }
    Shares { established: established / MEASURED as f64, newcomer: fresh / MEASURED as f64, counted, chose: chose.len() }
}

#[test]
fn fresh_nodes_take_few_neighbour_slots_and_a_newcomer_is_still_counted() {
    for groups in [2, FRESH] {
        let s = scene(groups);
        eprintln!(
            "AGE attacker {FRESH} fresh nodes in {groups} /16s against {HONEST} honest: share of neighbour slots at established nodes {:.0}%, at a node invited after them {:.0}%; honest newcomer counted in its join epoch by {} of {HONEST}, chosen as a neighbour by {} of them within {MEASURED} epochs",
            s.established * 100.0,
            s.newcomer * 100.0,
            s.counted,
            s.chose
        );
        assert_eq!(s.counted, HONEST, "every honest node counts the newcomer in the epoch it joins");
        // Half the slots go by age, which fresh nodes lack, here and at a node
        // invited after them (its contact's ages); the other half by secret over
        // network groups, which an attacker in many groups shares in.
        assert!(s.established <= 0.5 && s.newcomer <= 0.5, "{groups} groups");
        assert!(s.chose >= 1, "the honest newcomer is somebody's neighbour soon");
    }
}
