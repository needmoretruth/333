//! A node's logs keep what it still serves and checks (spec/stable.md 9): an
//! address re-signed again and again is held once, the logs stop growing, and a
//! node that joins late, before or after a restart, still gets every newest
//! record from it.

#![allow(clippy::print_stdout, clippy::print_stderr, reason = "a tool of this repository, not a program people run")]
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::indexing_slicing, missing_docs)]

mod sim;

use n333_engine::{Journal, Log};
use n333_wire::Kind;
use sim::Net;

const NET: u32 = 64;
const STRANGERS: u64 = 20;
const ROUNDS: usize = 12;

/// Whether node `at` holds `of`'s address record of `epoch`.
fn holds(net: &Net, at: usize, of: &n333_engine::Local, epoch: u64) -> bool {
    net.node(at).watch().find(&of.id).is_some_and(|(_, e)| u64::from(e.stated) == epoch)
}

#[test]
fn re_signed_addresses_are_let_go_and_late_nodes_get_the_newest() {
    let mut net = Net::new(NET, 5);
    for a in ["a:1", "b:1"] {
        net.add(Some(a));
    }
    net.genesis(0);
    net.join(1, 0);
    net.run(3);
    let genesis = net.id(0);
    let strangers: Vec<_> = (0..STRANGERS).map(|k| net.stranger(k)).collect();
    let (mut sizes, mut taken) = (Vec::new(), 0usize);
    for _ in 0..ROUNDS {
        // Every stranger re-signs its address each epoch.
        for s in &strangers {
            let record = net.address_record(s, genesis, None);
            taken += record.len();
            assert!(net.node_mut(0).take_record(Kind::Address.number(), record));
        }
        net.run(1);
        sizes.push(net.node_mut(0).journal_mut().log_bytes(Log::Address));
    }
    let last = net.epoch() - 1;
    eprintln!("address log of node 0 by epoch: {sizes:?}; addresses taken {taken} bytes");
    assert!(sizes.windows(2).all(|w| w[1] <= w[0]), "the log stays flat: {sizes:?}");
    let watched = net.node(0).watch().iter().count();
    assert_eq!(net.node_mut(0).journal_mut().positions(Log::Address).len(), watched, "one address per watched identity");
    assert_eq!(net.node_mut(0).journal_mut().positions(Log::Inception).len(), watched, "one document per watched identity");
    assert!(sizes[ROUNDS - 1] * 4 < taken, "most of what was taken is let go");

    let late = net.add(Some("n:1"));
    net.join(late, 0);
    net.run(3);
    assert!(strangers.iter().all(|s| holds(&net, late, s, last)), "a late node gets every newest address");

    // Reopened, the compacted journal reads the same, and serves as before.
    net.restart(0);
    net.run(1);
    assert!(strangers.iter().all(|s| holds(&net, 0, s, last)), "node 0 after its restart");
    let later = net.add(Some("m:1"));
    net.join(later, 0);
    net.run(3);
    assert!(strangers.iter().all(|s| holds(&net, later, s, last)), "a node joining after the restart");
}
