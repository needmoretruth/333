//! A hash family proven to collide moves the network with no release
//! (spec/stable.md 12.4): every node names the same switch, crosses at it and
//! goes on, and a node first started after it knows only the new names. SHA-2
//! is broken for the whole binary, so a collision of its plain digest takes a
//! thousand tries.

#![cfg(debug_assertions)]
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::indexing_slicing, missing_docs)]

mod sim;

use n333_crypto::broken::break_family;
use n333_crypto::{Family, Suite};
use n333_engine::{Event, LEAD, Switch};
use n333_msg::Collision;
use n333_wire::{Identity, Kind, encode};
use sim::Net;
use std::collections::BTreeMap;

const NET: u32 = 64;

/// Two inputs the broken SHA-2 gives one digest, by a birthday search.
fn collision() -> (Vec<u8>, Vec<u8>) {
    let mut seen = BTreeMap::new();
    (0u32..1 << 22)
        .find_map(|n| {
            let input = n.to_be_bytes().to_vec();
            seen.insert(Family::Sha2.digest(&input), input.clone()).map(|other| (other, input))
        })
        .expect("a collision of 20 bits within four million tries")
}

/// Whether machine `w` lists `id` at all.
fn lists(net: &Net, w: usize, id: Identity) -> bool {
    net.node(w).status().identities.iter().any(|s| s.id == id)
}

#[test]
fn a_collision_moves_every_node_at_one_epoch_and_a_false_one_moves_none() {
    break_family(Family::Sha2);
    let mut net = Net::mixed(NET);
    let first: Vec<Identity> = (0..4).map(|i| net.id(i)).collect();
    let fake = Collision { family: Family::Sha2.number(), epoch: net.epoch(), first: b"one".to_vec(), second: b"two".to_vec() };
    assert!(!net.node_mut(1).take_record(Kind::Collision.number(), encode(&fake)), "two inputs of two digests prove nothing");
    assert!(!net.node_mut(1).raise_collision(Family::Sha2, b"one", b"one"), "one input twice proves nothing");
    net.run(1);
    assert!((0..4).all(|w| net.node(w).switch().is_none()), "a false proof names no switch");

    let (a, b) = collision();
    let raised = net.epoch();
    assert!(net.node_mut(2).raise_collision(Family::Sha2, &a, &b));
    net.step(5);
    let want = Switch { epoch: raised + LEAD, suite: Suite::Two };
    for w in 0..4 {
        assert_eq!(net.node(w).switch(), Some(want), "machine {w} names the switch the proof's epoch names");
    }
    net.restart(3);
    assert_eq!(net.node(3).switch(), Some(want), "a restarted machine keeps the proof");
    while net.epoch() < want.epoch + 2 {
        net.run(1);
    }
    let now: Vec<Identity> = (0..4).map(|i| net.id(i)).collect();
    for i in 0..4 {
        assert_eq!(net.node(i).locals()[0].suite(), Suite::Two, "machine {i} runs suite 2");
        assert_ne!(now[i], first[i], "machine {i} goes on under a new name");
        for w in 0..4 {
            assert!(net.counts_now(w, now[i]), "machine {w} recognises machine {i} under its new name");
            assert!(!lists(&net, w, first[i]), "machine {w} let machine {i}'s first name go");
        }
    }
    let moved = net.node(0).ancestor(&now[0]).expect("the genesis crossed");
    assert_eq!(net.node(0).ancestor(&moved), Some(first[0]), "the genesis moved its document of version 1 first, then crossed");
    // It works apart, as the node's program does: its crossing is made off the loop.
    let late = net.add_with(Some("e:1"), |c| c.apart = true);
    net.join(late, 1);
    assert_eq!(net.node(late).locals()[0].suite(), Suite::One, "a build that names no switch makes its identity in suite 1");
    let made = net.id(late);
    net.run(3);
    assert_eq!(net.node(late).switch(), Some(want), "a machine first started now hears of the proof");
    for (i, id) in now.iter().enumerate() {
        assert!(net.counts_now(late, *id), "the late machine recognises machine {i}'s new name");
        assert!(!lists(&net, late, first[i]), "the late machine knows nothing of machine {i}'s first name");
    }
    let own = net.id(late);
    let said = net.machines[late].events.iter().any(|e| matches!(e, Event::Crossed { identity, to, .. } if *identity == made && *to == own));
    assert!(said, "the late machine's log says its identity crossed, though it never watched the first name");
    assert_eq!(net.node(late).locals()[0].suite(), Suite::Two, "the late machine's own identity runs suite 2");
    assert!((0..4).all(|w| net.counts_now(w, own)), "the late machine is recognised");
}
