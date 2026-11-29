//! Whole networks of engines over hundreds of epochs on a virtual clock.

#![allow(clippy::unwrap_used, clippy::expect_used, clippy::indexing_slicing, missing_docs)]

mod sim;

use n333_engine::Event;
use sim::Net;

/// Epoch length of the simulated networks, seconds.
const NET: u32 = 64;

/// Founds a network on machine 0 and lets the others join through it one epoch
/// apart (the admission bound is one newcomer per member per epoch).
fn grow(listen: &[Option<&str>]) -> Net {
    let mut net = Net::new(NET, 5);
    for l in listen {
        net.add(*l);
    }
    net.found(0);
    for i in 1..listen.len() {
        net.join(i, 0);
        net.run(1);
        assert!(
            !net.node(i).joining(),
            "machine {i} joined: {:?} / {:?} / {:?}",
            &net.machines[i].events,
            &net.machines[0].events,
            net.node(i).status().refused
        );
    }
    net
}

fn absent_anywhere(net: &Net, members: &[usize]) -> Vec<(usize, usize, u16)> {
    let mut out = Vec::new();
    for at in 0..net.machines.len() {
        if !net.machines[at].up {
            continue;
        }
        for &of in members {
            let (_, absent) = net.attendance(at, of);
            if absent > 0 {
                out.push((at, of, absent));
            }
        }
    }
    out
}

#[test]
fn three_nodes_one_behind_a_router_count_each_other() {
    // A and B take connections; C is behind a router: it presents itself to A and B,
    // and goes to ask them for their presence when it is their verifier.
    let mut net = grow(&[Some("a:1"), Some("b:1"), None]);
    net.run(120);
    for at in 0..3 {
        assert_eq!(net.node(at).roll().len(), 3);
        for of in 0..3 {
            let (present, absent) = net.attendance(at, of);
            assert!(present >= 100, "machine {at} counts {of} present {present} times");
            assert_eq!(absent, 0, "machine {at} counts {of} absent");
        }
    }
    // Every node judged the same: the verdicts of one epoch agree everywhere.
    let e = net.epoch() - 10;
    for of in 0..3 {
        let id = net.id(of);
        let v: Vec<_> = (0..3).map(|at| net.node(at).verdict_of(e, &id)).collect();
        assert!(v.iter().all(|x| *x == Some(true)), "{v:?}");
    }
    // Batches of 32 epochs: each identity committed later trees and kept counting.
    for m in &net.machines {
        assert!(m.events.iter().filter(|e| matches!(e, Event::Batch { .. })).count() >= 3);
    }
}

#[test]
fn a_restarted_node_carries_on() {
    let mut net = grow(&[Some("a:1"), Some("b:1"), Some("c:1")]);
    net.run(20);
    net.restart(1);
    net.run(20);
    let (present, absent) = net.attendance(0, 1);
    assert!(present >= 35, "{present}");
    assert_eq!(absent, 0);
    assert!(absent_anywhere(&net, &[0, 1, 2]).is_empty());
}

#[test]
fn dead_verifiers_never_make_an_honest_prover_absent() {
    let mut net = grow(&[Some("a:1"), Some("b:1"), Some("c:1"), Some("d:1"), Some("e:1")]);
    net.run(10);
    // Two of five stop. Every living prover still has living verifiers within
    // reach; the dead are drawn for a few epochs (their last leaves are fresh) and
    // then skipped. Nobody alive is counted absent at any point.
    net.down(3);
    net.down(4);
    net.run(30);
    assert!(absent_anywhere(&net, &[0, 1, 2]).is_empty(), "{:?}", absent_anywhere(&net, &[0, 1, 2]));
    // The dead are counted absent by the living: their verifiers were alive and
    // reachable and saw nothing.
    let (_, absent) = net.attendance(0, 3);
    assert!(absent > 0);
    // Once their leaves are stale they may not verify.
    let s = net.node(0).status();
    let dead = net.id(3);
    assert!(!s.members.iter().find(|m| m.id == dead).unwrap().eligible);
}

#[test]
fn a_prover_whose_verifiers_are_all_gone_is_excluded_not_absent() {
    let mut net = grow(&[Some("a:1"), Some("b:1"), Some("c:1")]);
    net.run(10);
    let before = net.attendance(0, 0);
    net.down(1);
    net.down(2);
    net.run(10);
    let after = net.attendance(0, 0);
    assert_eq!(after.1, 0, "A is never absent");
    // A's own verdicts stop growing: there is nobody to see it.
    assert!(after.0 <= before.0 + 3, "{before:?} {after:?}");
}

#[test]
fn two_nodes_behind_routers_meet_everyone_else() {
    // C and D cannot reach each other; their pair is excluded, every other pair
    // meets, and all four are counted present.
    let mut net = grow(&[Some("a:1"), Some("b:1"), None, None]);
    net.run(60);
    assert!(absent_anywhere(&net, &[0, 1, 2, 3]).is_empty(), "{:?}", absent_anywhere(&net, &[0, 1, 2, 3]));
    for at in 0..4 {
        for of in 0..4 {
            assert!(net.attendance(at, of).0 >= 40, "{at} {of} {:?}", net.attendance(at, of));
        }
    }
}

#[test]
fn one_newcomer_per_member_per_epoch() {
    let mut net = Net::new(NET, 5);
    for l in [Some("a:1"), None, None] {
        net.add(l);
    }
    net.found(0);
    net.join(1, 0);
    net.join(2, 0);
    net.run(1);
    // A enrolls one of them this epoch, the other is told to come back and does.
    let joined = (1..3).filter(|i| !net.node(*i).joining()).count();
    assert_eq!(joined, 1);
    net.run(2);
    assert!((1..3).all(|i| !net.node(i).joining()));
    assert_eq!(net.node(0).roll().len(), 3);
}
