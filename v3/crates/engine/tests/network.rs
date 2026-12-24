//! Whole networks of engines over hundreds of epochs on a virtual clock.

#![allow(clippy::print_stdout, clippy::print_stderr, reason = "a tool of this repository, not a program people run")]
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::indexing_slicing, missing_docs)]

mod sim;

use n333_engine::{Event, JoinFailure};
use sim::Net;

/// Epoch length of the simulated networks, seconds.
const NET: u32 = 64;

/// Makes a network's genesis on machine 0 and lets the others join through its
/// invitation.
fn grow(listen: &[Option<&str>]) -> Net {
    let mut net = Net::new(NET, 5);
    for l in listen {
        net.add(*l);
    }
    joined(net)
}

/// Machine 0 makes the genesis, every other machine joins through it.
pub fn joined(mut net: Net) -> Net {
    net.genesis(0);
    for i in 1..net.machines.len() {
        net.join(i, 0);
    }
    net.run(1);
    for i in 1..net.machines.len() {
        assert!(!net.node(i).joining(), "machine {i}: {:?} / {:?}", &net.machines[i].events, net.node(i).status().refused);
    }
    net
}

#[test]
fn three_nodes_one_behind_a_router_count_each_other() {
    // A and B take connections; C is behind a router: it pushes its leaves to A and
    // B and pulls theirs.
    let mut net = grow(&[Some("a:1"), Some("b:1"), None]);
    let start: Vec<u64> = net.machines.iter().map(|m| m.sent.values().sum()).collect();
    net.run(120);
    for at in 0..3 {
        assert!(net.node(at).has_file(), "machine {at} got 333.txt from its contact");
        assert_eq!(net.node(at).watch().len(), 3);
        let took = net.node(at).status().took_leaf_before;
        assert!((1..=2).contains(&took), "machine {at}: {took} peers took its leaf in the last whole epoch");
        for of in 0..3 {
            let (present, absent) = net.attendance(at, of).unwrap();
            assert!(present >= 115, "machine {at} counts {of} present {present} times");
            assert_eq!(absent, 0, "machine {at} counts {of} absent");
        }
    }
    // Batches of 32 epochs: each identity committed later trees and kept counting.
    for m in &net.machines {
        assert!(m.events.iter().filter(|e| matches!(e, Event::Batch { .. })).count() >= 3);
    }
    for (i, m) in net.machines.iter().enumerate() {
        let total: u64 = m.sent.values().sum::<u64>() - start[i];
        eprintln!("machine {i}: {} bytes sent per epoch; by kind {:?}", total / 120, m.sent);
    }
}

#[test]
fn a_restarted_node_carries_on() {
    let mut net = grow(&[Some("a:1"), Some("b:1"), Some("c:1")]);
    net.run(20);
    net.restart(1);
    net.run(20);
    let (present, absent) = net.attendance(0, 1).unwrap();
    assert!(present >= 38, "{present}");
    assert_eq!(absent, 0);
    assert!(net.absent_anywhere(&[0, 1, 2]).is_empty(), "{:?}", net.absent_anywhere(&[0, 1, 2]));
}

#[test]
fn the_dead_are_counted_absent_and_the_living_never() {
    let mut net = grow(&[Some("a:1"), Some("b:1"), Some("c:1"), Some("d:1"), Some("e:1")]);
    net.run(10);
    net.down(3);
    net.down(4);
    net.run(30);
    assert!(net.absent_anywhere(&[0, 1, 2]).is_empty(), "{:?}", net.absent_anywhere(&[0, 1, 2]));
    let (_, absent) = net.attendance(0, 3).unwrap();
    assert!(absent >= 28, "{absent}");
}

/// `333-nano begin` opens the engine as the node's program does and ends
/// without a loop: the genesis's first address record is signed at once, not
/// handed to a thread nobody runs (a build did, and begin failed).
#[test]
fn a_network_begun_apart_has_its_genesis_watched_at_once() {
    let mut net = Net::new(NET, 5);
    net.add_with(Some("a:1"), |c| c.apart = true);
    net.genesis(0);
    assert!(net.node_mut(0).next_job().is_none(), "nothing of the genesis is left for a loop to do");
}

#[test]
fn a_lone_node_counts_itself() {
    let mut net = grow(&[Some("a:1")]);
    net.run(10);
    let (present, absent) = net.attendance(0, 0).unwrap();
    assert!(present >= 10, "{present}");
    assert_eq!(absent, 0);
    assert_eq!(net.node(0).status().took_leaf, 0, "nobody else is there to take it");
}

#[test]
fn two_nodes_behind_routers_count_each_other() {
    // C and D cannot reach each other: they pull each other's leaves from A and B.
    let mut net = grow(&[Some("a:1"), Some("b:1"), None, None]);
    net.run(60);
    assert!(net.absent_anywhere(&[0, 1, 2, 3]).is_empty(), "{:?}", net.absent_anywhere(&[0, 1, 2, 3]));
    for at in 0..4 {
        for of in 0..4 {
            assert!(net.attendance(at, of).unwrap().0 >= 55, "{at} {of} {:?}", net.attendance(at, of));
        }
    }
}

#[test]
fn a_node_of_another_genesis_is_refused_at_the_handshake() {
    let mut net = Net::new(NET, 5);
    net.add(Some("a:1"));
    net.add(Some("b:1"));
    net.add(Some("x:1"));
    net.genesis(0);
    net.join(1, 0);
    net.genesis(2);
    net.join(2, 0);
    net.run(3);
    assert!(net.machines[0].events.contains(&Event::Dropped { reason: "other genesis" }));
    assert!(net.attendance(0, 2).is_none() && net.attendance(1, 2).is_none(), "records of another network never mix");
    assert!(net.attendance(2, 0).is_none());
    assert_eq!(net.node(2).genesis(), Some(net.id(2)));
}

#[test]
fn a_program_for_one_genesis_will_not_join_another() {
    let mut net = Net::new(NET, 5);
    net.add(Some("a:1"));
    let other = net.id(0);
    let mut pinned = other;
    pinned.0[31] ^= 1;
    net.add_with(None, |c| c.genesis = Some(pinned));
    net.genesis(0);
    net.join(1, 0);
    net.run(1);
    assert_eq!(net.node(1).status().refused, Some(JoinFailure::Genesis));
    assert!(net.attendance(0, 1).is_none());
}
