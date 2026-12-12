//! The presence chain in a running node: a value derived from a later one counts
//! only inside the receive window (C1), and a flood of made-up values for old
//! identities costs the node no more than its budget, while an honest identity
//! it watches is still counted.

#![allow(clippy::unwrap_used, clippy::expect_used, clippy::indexing_slicing, clippy::print_stdout, missing_docs)]

mod sim;

use n333_crypto::{Seed, hash};
use n333_engine::{Journal, Local, WATCH_SMALL};
use n333_msg::{Hello, Leaf, VERSION};
use n333_wire::{Caps, Frame, Identity, Kind};
use sim::Net;
use std::time::Instant;

const NET: u32 = 64;

/// Machine `at`'s count of `id` in `epoch`.
fn counted(net: &Net, at: usize, id: &Identity, epoch: u64) -> bool {
    let w = net.node(at).watch();
    w.find(id).is_some_and(|(_, e)| e.present.get(w.base(), epoch))
}

/// A connection into machine `at` from a peer that says it is `me`.
fn connect(net: &mut Net, at: usize, me: Identity) -> u64 {
    let genesis = net.id(0);
    let epoch = net.epoch();
    let node = net.node_mut(at);
    let conn = node.accept();
    let h = Hello { net: NET, genesis: Some(genesis), version: VERSION, caps: Caps::ours(1), identity: Some(me), epoch };
    node.received(conn, &Frame::of(Kind::Hello.number(), &h));
    conn
}

fn leaf(identity: Identity, epoch: u64, value: [u8; 32]) -> Frame {
    Frame::of(Kind::Leaf.number(), &Leaf { identity, epoch, value })
}

/// Machine `i`'s own chain value of `epoch`, as only it can make it.
fn own_value(net: &mut Net, i: usize, epoch: u64) -> [u8; 32] {
    let local = &net.node(i).locals()[0];
    let (id, at) = (local.id, local.inception.leaf_at(epoch).unwrap());
    let stored = net.node_mut(i).journal_mut().get(&Local::chain_key(&id, at.batch)).unwrap();
    net.node(i).locals()[0].value(epoch, &stored).unwrap()
}

#[test]
fn a_late_value_derived_from_a_later_one_does_not_count() {
    let mut net = Net::new(NET, 8);
    net.add(Some("a:1"));
    net.add(Some("b:1"));
    net.genesis(0);
    net.join(1, 0);
    net.run(3);
    let b = net.id(1);
    net.down(1);
    net.run(2);
    let e = net.epoch();
    assert!(!counted(&net, 0, &b, e - 1) && !counted(&net, 0, &b, e - 2), "b was down");

    // b's value of e is out; anybody computes the earlier ones from it.
    let value = own_value(&mut net, 1, e);
    let inc = net.node(1).locals()[0].inception;
    let at = inc.leaf_at(e).unwrap();
    let derived = |back: u32| inc.tweak(at.batch).walk(value, at.index + 1, at.index + 1 - back);
    let relay = connect(&mut net, 0, Identity([9; 32]));
    net.node_mut(0).received(relay, &leaf(b, e - 2, derived(2)));
    net.node_mut(0).received(relay, &leaf(b, e, value));
    net.node_mut(0).received(relay, &leaf(b, e - 2, derived(2)));
    net.pump();
    assert!(counted(&net, 0, &b, e), "the value of e counts in e");
    assert!(!counted(&net, 0, &b, e - 2), "a value two epochs late counts for nothing, derived or not");
    net.node_mut(0).received(relay, &leaf(b, e - 1, derived(1)));
    assert!(counted(&net, 0, &b, e - 1), "one epoch late is inside the window: what b itself could still send");
    net.node_mut(0).received(relay, &leaf(b, e + 1, derived(0)));
    assert!(!counted(&net, 0, &b, e + 1), "a value does not count for another epoch");
    net.run(3);
    let w = net.node(0).watch();
    assert_eq!(w.mark(w.find(&b).unwrap().1, e - 2), n333_rules::Mark::Absent);
}

#[test]
fn a_flood_of_made_up_values_costs_no_more_than_the_budget() {
    const AGE: u64 = 2_000;
    const FAKES: u64 = 100;
    let mut net = Net::new(NET, 12);
    net.now -= AGE * u64::from(NET);
    net.add(Some("a:1"));
    net.add_with(Some("b:1"), |c| c.watch = WATCH_SMALL);
    net.genesis(0);
    net.join(1, 0);
    net.run(1);
    let created = net.node(0).locals()[0].inception.created;
    net.now += AGE * u64::from(NET);
    net.run(2);
    let (a, genesis) = (net.id(0), net.id(0));
    assert!(counted(&net, 1, &a, net.epoch() - 1), "b counts a after the jump");

    // Identities as old as the network, each a valid address record; their values
    // are made up, so refuting each costs its whole age.
    let fakes: Vec<Local> = (0..FAKES).map(|k| Local::create(Seed::from_bytes(hash(b"chain.fake", &k.to_be_bytes())), created, 12).unwrap().0).collect();
    for f in &fakes {
        let record = net.address_record(f, genesis, None);
        assert!(net.node_mut(1).take_record(Kind::Address.number(), record));
    }
    let (before, _) = net.node(1).long_checks();
    let e = net.epoch();
    let started = Instant::now();
    let mut sent = 0u64;
    for attacker in 0..2u8 {
        let conn = connect(&mut net, 1, Identity([attacker; 32]));
        for round in 0..30u64 {
            for f in &fakes {
                net.node_mut(1).received(conn, &leaf(f.id, e, hash(b"made up", &[round.to_be_bytes(), [attacker; 8]].concat())));
                sent += 1;
            }
        }
    }
    net.pump();
    let seconds = started.elapsed().as_secs_f64();
    let (after, deferred) = net.node(1).long_checks();
    let steps = after - before;
    println!("FLOOD frames={sent} steps={steps} deferred={deferred} seconds={seconds:.2} unbounded_steps={}", sent * (AGE + 2));
    // Each attacker gets its share (an eighth of K x 2^17 steps) and one check past
    // it (a share is spent in whole checks); the epoch's whole would stop more.
    let share = u64::try_from(WATCH_SMALL).unwrap() << 17 >> 3;
    assert!(steps <= 2 * (share + AGE + 2), "{steps}");
    assert!(deferred > 0);
    assert!(fakes.iter().all(|f| !counted(&net, 1, &f.id, e)), "no made-up value counts");
    net.run(1);
    assert!(counted(&net, 1, &a, e), "the honest identity b watches is still counted");
}
