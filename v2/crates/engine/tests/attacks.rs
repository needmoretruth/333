//! The attack tests of design 5.3 in simulation: what dishonest nodes cannot do to
//! an honest node's counts.

#![allow(clippy::unwrap_used, clippy::expect_used, clippy::indexing_slicing, missing_docs)]

mod sim;

use n333_crypto::domain;
use n333_engine::Event;
use n333_msg::{Address, bound, seal};
use n333_wire::{Kind, encode};
use sim::{Net, fake_sign};

const NET: u32 = 64;

fn joined(mut net: Net) -> Net {
    net.genesis(0);
    for i in 1..net.machines.len() {
        net.join(i, 0);
    }
    net.run(1);
    net
}

#[test]
fn a_one_honest_connection_suffices_among_hiders() {
    // Honest: 0 and 2 take connections, 1 is behind a router and cannot reach 2.
    // Six more take connections and hide every leaf but their own.
    let mut net = Net::new(NET, 5);
    net.add(Some("h0:1"));
    net.add(None);
    net.add(Some("h2:1"));
    for k in 0..6 {
        let i = net.add(Some(&format!("x{k}:1")));
        net.machines[i].hides = true;
    }
    net.blocked.insert((1, 2));
    let mut net = joined(net);
    net.run(40);
    for (at, of) in [(1, 0), (1, 2), (0, 1), (2, 1), (0, 2), (2, 0)] {
        let (present, absent) = net.attendance(at, of).unwrap();
        assert!(present >= 38, "{at} counts {of}: {present}");
        assert_eq!(absent, 0, "{at} counts {of} absent");
    }
}

/// The honest (present, absent) matrix of machines 0 to 2 after 30 epochs, with
/// `sybils` record-only identities given to machine 0 first.
fn honest_counts(sybils: u64) -> Vec<Option<(u32, u32)>> {
    let mut net = Net::new(NET, 5);
    net.add(Some("a:1"));
    net.add(Some("b:1"));
    net.add(None);
    let mut net = joined(net);
    let genesis = net.id(0);
    for r in net.sybils(sybils, genesis) {
        assert!(net.node_mut(0).take_record(Kind::Address.number(), r));
    }
    net.run(30);
    assert_eq!(net.node(1).watch().len() as u64, 3 + sybils, "the records spread");
    (0..3).flat_map(|at| (0..3).map(move |of| (at, of))).map(|(at, of)| net.attendance(at, of)).collect()
}

#[test]
fn a_hundred_times_more_sybils_change_no_honest_count() {
    let plain = honest_counts(0);
    assert!(plain.iter().all(|c| c.is_some_and(|(p, a)| p >= 28 && a == 0)), "{plain:?}");
    assert_eq!(honest_counts(300), plain);
}

#[test]
fn mixed_rule_numbers_make_nobody_absent() {
    let mut net = Net::new(NET, 5);
    net.add(Some("a:1"));
    net.add(Some("b:1"));
    net.add(None);
    net.add_with(Some("r2:1"), |c| c.rule = 2);
    let mut net = joined(net);
    net.run(30);
    assert!(net.absent_anywhere(&[0, 1, 2, 3]).is_empty(), "{:?}", net.absent_anywhere(&[0, 1, 2, 3]));
    for at in 0..3 {
        assert!(net.attendance(at, 3).is_none(), "a record of an unknown rule is excluded, not counted against anyone");
    }
    for of in 0..3 {
        assert!(net.attendance(3, of).unwrap().0 >= 28, "the rule-2 node still counts the others");
    }
}

#[test]
fn two_addresses_for_one_epoch_are_a_proof_anyone_checks() {
    let mut net = Net::new(NET, 5);
    net.add(Some("a:1"));
    net.add(Some("b:1"));
    net.add(Some("c:1"));
    let mut net = joined(net);
    net.run(2);
    let genesis = net.id(0);
    let inc = net.node(2).locals()[0].inception;
    let epoch = net.epoch() + 1;
    let sign = |addr: &str| {
        let a = Address { rule: 1, epoch, inception: inc.to_bytes().to_vec(), addr: Some(addr.into()), key: None, only: false, offers: Vec::new() };
        encode(&seal(&a, |b| (1, fake_sign(&inc.key, &bound(domain::REC_ADDR, &genesis), b))))
    };
    assert!(net.node_mut(0).take_record(Kind::Address.number(), sign("c:1")));
    assert!(!net.node_mut(0).take_record(Kind::Address.number(), sign("c:2")), "first seen wins");
    net.run(2);
    for at in 0..3 {
        assert!(net.node(at).status().identities.iter().any(|m| m.id == inc.identity() && m.duplicity), "machine {at} holds the proof");
    }
    assert!(net.machines[1].events.iter().any(|e| matches!(e, Event::Equivocation { .. })));
}
