//! Records that live while their identities run (spec/sample.md 2): a network
//! older than the record life signs no records to stay counted, a newcomer to it
//! still counts everybody in the epoch it joins, and an identity that stopped
//! leaves every sample, the newcomer's too, though its old record is still
//! around.

#![allow(clippy::print_stdout, clippy::print_stderr, reason = "a tool of this repository, not a program people run")]
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::indexing_slicing, missing_docs)]

mod sim;

use n333_engine::Event;
use n333_roll::Watch;
use n333_rules::RECORD_LIFE;
use n333_wire::Identity;
use sim::Net;

const NET: u32 = 64;
const NODES: usize = 6;
/// The node that stops early.
const STOPS: usize = 5;

/// Address records `i` stored so far.
fn records(net: &Net, i: usize) -> usize {
    net.machines[i].events.iter().filter(|e| matches!(e, Event::Stored { kind: 102 })).count()
}

/// Whether node `at` watches `id` and counted it present now.
fn counts(net: &Net, at: usize, id: Identity) -> Option<bool> {
    net.node(at).status().identities.iter().find(|m| m.id == id).map(|m| m.now)
}

/// Whether `id` is in node `at`'s sample.
fn samples(net: &Net, at: usize, id: Identity) -> bool {
    net.node(at).watch().find(&id).is_some_and(|(_, e)| Watch::in_sample(e, net.epoch()))
}

/// Runs to the last step of the current epoch.
fn to_epoch_end(net: &mut Net) {
    let step = u64::from(NET / 16);
    let e = net.epoch();
    while n333_rules::epoch_at(net.now + step, NET) == e {
        net.step(step);
    }
}

#[test]
fn old_records_stay_while_their_identities_run_and_leave_when_they_stop() {
    let mut net = Net::new(NET, 5);
    for i in 0..NODES {
        net.add(Some(&format!("10.{}.0.1:3333", i + 1)));
    }
    net.genesis(0);
    for i in 1..NODES {
        net.join(i, 0);
    }
    net.run(3);
    let stopped = net.id(STOPS);
    net.down(STOPS);
    let before: Vec<usize> = (0..NODES).map(|i| records(&net, i)).collect();
    net.run(RECORD_LIFE + 10);
    // One re-signing round would store each running node's new record at every
    // running node: 25 records. What may come is the stopped identity's old
    // record, once, from a node that let it go an epoch later.
    let stored: usize = (0..STOPS).map(|i| records(&net, i) - before[i]).sum();
    assert!(stored < STOPS, "no node signed a record to stay in the samples: {stored} stored");
    for at in 0..STOPS {
        for other in 0..STOPS {
            assert_eq!(counts(&net, at, net.id(other)), Some(true), "{at} counts {other}, its record {} epochs old", net.epoch());
        }
        assert!(!samples(&net, at, stopped), "{at} let the stopped identity out of its sample after the record life");
    }
    let newcomer = net.add(Some("10.200.0.1:3333"));
    net.join(newcomer, 1);
    to_epoch_end(&mut net);
    let counted = (0..STOPS).filter(|o| counts(&net, newcomer, net.id(*o)) == Some(true)).count();
    assert_eq!(counted, STOPS, "the newcomer counts everybody in the epoch it joins");
    net.run(3);
    assert_eq!(counts(&net, newcomer, stopped), None, "the stopped identity's record does not reach the newcomer");
    eprintln!("LIVE {NODES} nodes ran {} epochs: address records stored {stored}; newcomer counted {counted} of {STOPS} in its join epoch", net.epoch());
}
