//! One node can run several identities at one address (a family on one machine,
//! a node that keeps a few identities): a node that dials any of them there gets
//! an answer as that identity, not "the node is not the identity it states".

#![allow(clippy::unwrap_used, clippy::expect_used, clippy::indexing_slicing, clippy::print_stdout, missing_docs)]

mod sim;

use n333_crypto::{Seed, hash};
use n333_engine::{Event, Journal, Local};
use sim::Net;

/// Epoch length of the simulated network, seconds.
const NET: u32 = 64;

/// Identities machine 0 runs besides its own.
const EXTRA: u64 = 20;

/// How often machine `i` dropped a node for showing another identity.
fn wrong_identity(net: &Net, i: usize) -> usize {
    let wrong = |e: &&Event| matches!(e, Event::Dropped { reason } if reason.contains("not the identity"));
    net.machines[i].events.iter().filter(wrong).count()
}

#[test]
fn every_identity_at_a_shared_address_answers() {
    let mut net = Net::new(NET, 5);
    net.add(Some("a:1"));
    for k in 0..EXTRA {
        let seed = hash(b"hosts.extra", &k.to_be_bytes());
        let (local, marks) = Local::create(Seed::from_bytes(seed), net.epoch(), 5).unwrap();
        let node = net.node_mut(0);
        node.journal_mut().put(&Local::chain_key(&local.id, 0), &marks);
        node.add_local(local);
    }
    net.genesis(0);
    for l in ["b:1", "c:1"] {
        let i = net.add(Some(l));
        net.join(i, 0);
    }
    net.run(6);
    let dials = net.machines[1].dialled.iter().filter(|a| *a == "a:1").count();
    let wrong: Vec<usize> = (0..3).map(|i| wrong_identity(&net, i)).collect();
    let reachable = net.node(1).status().identities.iter().filter(|m| !m.local && m.reachable).count();
    println!("HOSTS b dialled a's address {dials} times; dropped for another identity: {wrong:?}; b finds {reachable} identities reachable");
    assert!(dials > 3, "b dials identities at a's address: {dials}");
    assert_eq!(wrong, [0, 0, 0], "no node is dropped for showing another identity it runs");
}
