//! A hash family proven fallen moves the network with no release
//! (spec/stable.md 12.4): by a collision or a signature under a canary key,
//! every node names the same switch, crosses at it and goes on, and a node
//! first started after it knows only the new names. A proof named in an
//! epoch it cannot have been raised in counts from when it came. SHA-2 is
//! broken for the whole binary (the test forger), so a collision of its plain
//! digest takes a thousand tries and its forger signs under any key.

#![cfg(debug_assertions)]
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::indexing_slicing, missing_docs)]

mod sim;

use n333_crypto::broken::{FORGED, break_family};
use n333_crypto::{Family, Suite};
use n333_engine::{Event, LEAD, Switch};
use n333_msg::{Collision, Forgery};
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
    assert!(!net.node_mut(1).raise_collision(Family::Sha2, b"one", b"one", None), "one input twice proves nothing");
    net.run(1);
    assert!((0..4).all(|w| net.node(w).switch().is_none()), "a false proof names no switch");

    let (a, b) = collision();
    let raised = net.epoch();
    assert!(net.node_mut(2).raise_collision(Family::Sha2, &a, &b, None));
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

/// The switch every machine of `net` names, when they agree.
fn agreed(net: &Net) -> Option<Switch> {
    let named = net.node(0).switch();
    (0..4).all(|w| net.node(w).switch() == named).then_some(named).flatten()
}

#[test]
fn a_signature_under_a_canary_key_moves_every_node_and_a_false_one_none() {
    break_family(Family::Sha2);
    let mut net = Net::mixed(NET);
    let sha2 = n333_crypto::Scheme::SlhDsaSha2_256s.number();
    let shake = n333_crypto::Scheme::SlhDsaShake256s.number();
    assert!(!net.node_mut(1).raise_forgery(shake, b"333", FORGED, None), "the forger of SHA-2 signs nothing under SHAKE's canary");
    assert!(!net.node_mut(1).raise_forgery(sha2, b"333", b"not a signature", None), "a signature that does not verify proves nothing");
    let long = Forgery { scheme: sha2, epoch: net.epoch(), message: vec![3; 8193], signature: FORGED.to_vec() };
    assert!(!net.node_mut(1).take_record(Kind::Forgery.number(), encode(&long)), "a message past the limit proves nothing");
    net.run(1);
    assert!((0..4).all(|w| net.node(w).switch().is_none()), "a false forgery names no switch");

    let raised = net.epoch();
    assert!(net.node_mut(1).raise_forgery(sha2, b"anything at all", FORGED, None));
    net.step(5);
    assert_eq!(agreed(&net), Some(Switch { epoch: raised + LEAD, suite: Suite::Two }), "every machine names the switch the forgery's epoch names");
}

#[test]
fn a_proof_named_in_a_past_or_future_epoch_counts_from_when_it_came() {
    break_family(Family::Sha2);
    let mut net = Net::mixed(NET);
    net.run(2);
    let now = net.epoch();
    let sha2 = n333_crypto::Scheme::SlhDsaSha2_256s.number();
    assert!(net.node_mut(0).raise_forgery(sha2, b"333", FORGED, Some(now + 1000)));
    net.step(5);
    let want = Some(Switch { epoch: now + LEAD, suite: Suite::Two });
    assert_eq!(agreed(&net), want, "a proof named far ahead counts from the epoch it came in, not from where it puts off the switch");

    net.run(1);
    let (a, b) = collision();
    assert!(net.node_mut(2).raise_collision(Family::Sha2, &a, &b, Some(1)));
    net.step(5);
    assert_eq!(agreed(&net), want, "a proof named long ago does not bring the switch to the present");
    let kept = net.machines[2].events.iter().any(|e| matches!(e, Event::Fallen { raised: 1, epoch, .. } if *epoch == now + 1));
    assert!(kept, "machine 2 keeps the collision as raised when it came");
    assert!(net.epoch() + 2 < now + LEAD, "the switch is still ahead: crossings are made in time");
}
