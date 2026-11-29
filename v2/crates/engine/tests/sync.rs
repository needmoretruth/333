//! A sync hands the runtime a few frames of records at a time, however many
//! records it owes, so a node's memory while joining does not grow with the
//! identities it takes in.

#![allow(clippy::unwrap_used, clippy::expect_used, clippy::indexing_slicing, clippy::print_stdout, missing_docs)]

mod sim;

use n333_crypto::{Seed, hash};
use n333_engine::{Journal, Local};
use sim::Net;

/// Epoch length of the simulated network, seconds.
const NET: u32 = 64;

/// Identities machine 0 holds besides its own: more than two Items frames' worth.
const EXTRA: u64 = 100;

#[test]
fn a_join_takes_records_a_window_at_a_time() {
    let mut net = Net::new(NET, 5);
    net.add(Some("a:1"));
    for k in 0..EXTRA {
        let seed = hash(b"sync.extra", &k.to_be_bytes());
        let (local, upper) = Local::create(Seed::from_bytes(seed), net.epoch(), 5).unwrap();
        let node = net.node_mut(0);
        node.journal_mut().put(&Local::upper_key(&local.id, 0), &upper);
        node.add_local(local);
    }
    net.genesis(0);
    net.run(1);
    let all = EXTRA as usize + 2;

    // a's runtime stops writing (b reads slowly): a must not read every record it
    // owes b into frames anyway.
    let b = net.add(Some("b:1"));
    net.machines[0].unwritten = true;
    net.join(b, 0);
    net.run(1);
    let held = net.node(b).status().watched;
    let most = net.machines[0].most_unflushed;
    println!("SYNC while a's writes wait: b holds {held} of {all}, a handed over at most {most} Items frames on one connection");
    // One connection owes more than two frames (48 records each); before, all of
    // them were read and handed over at once.
    assert_eq!(most, 2, "a reads two Items frames ahead of the wire, no more");

    // Once the bytes are written, the rest follows.
    net.written(0);
    net.run(2);
    let held = net.node(b).status().watched;
    println!("SYNC after a writes again: b holds {held} of {all}");
    assert_eq!(held, all, "b takes every record once a writes again");
}
