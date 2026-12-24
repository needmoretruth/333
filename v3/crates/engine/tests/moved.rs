//! A node that restarts signs no record; one whose address changes
//! (spec/sample.md 2, where records) signs a where record, not a new address
//! record, so its sample key stays the same at every node; the nodes it pushes to
//! take the where record, and the others dial it at its new address.

#![allow(clippy::print_stdout, clippy::print_stderr, reason = "a tool of this repository, not a program people run")]
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::indexing_slicing, missing_docs)]

mod sim;

use n333_engine::Event;
use sim::Net;

const NET: u32 = 64;
const NODES: usize = 6;
/// The node that moves.
const MOVES: usize = 3;
const NEW: &str = "10.99.0.1:3333";

/// Records of `kind` node `i` stored so far.
fn stored(net: &Net, i: usize, kind: u16) -> usize {
    net.machines[i].events.iter().filter(|e| matches!(e, Event::Stored { kind: k } if *k == kind)).count()
}

#[test]
fn a_node_that_moves_keeps_its_sample_key_and_is_dialled_at_its_new_address() {
    let mut net = Net::new(NET, 5);
    for i in 0..NODES {
        net.add(Some(&format!("10.{}.0.1:3333", i + 1)));
    }
    net.genesis(0);
    for i in 1..NODES {
        net.join(i, 0);
    }
    net.run(3);
    let id = net.id(MOVES);
    let others: Vec<usize> = (0..NODES).filter(|i| *i != MOVES).collect();
    let key = |net: &Net, i: usize| net.node(i).watch().find(&id).map(|(_, e)| e.key);
    let keys: Vec<Option<u64>> = others.iter().map(|i| key(&net, *i)).collect();
    let before: Vec<usize> = (0..NODES).map(|i| stored(&net, i, 102)).collect();
    // A restart at the same address signs nothing (before 2026-12-05 it signed a
    // new address record: the node loaded its records before its identity).
    net.restart(MOVES);
    net.run(2);
    let restarted: usize = (0..NODES).map(|i| stored(&net, i, 102) - before[i]).sum();
    assert_eq!(restarted, 0, "a restart made no address record");
    assert_eq!(stored(&net, MOVES, 109), 0, "nor a where record");
    net.machines[MOVES].cfg.listen = Some(NEW.into());
    net.restart(MOVES);
    net.run(4);
    let addresses: usize = (0..NODES).map(|i| stored(&net, i, 102) - before[i]).sum();
    assert_eq!(addresses, 0, "the move made no address record");
    assert_eq!(stored(&net, MOVES, 109), 1, "the node signed one where record");
    let took: Vec<usize> = others.iter().copied().filter(|i| stored(&net, *i, 109) > 0).collect();
    assert!(!took.is_empty(), "the nodes it pushed to took the where record");
    for (i, k) in others.iter().zip(&keys) {
        assert!(k.is_some(), "{i} watched the node before it moved");
        assert_eq!(key(&net, *i), *k, "{i} holds the node under the same sample key");
    }
    let dialled = others.iter().filter(|i| net.machines[**i].dialled.iter().any(|a| a == NEW)).count();
    assert!(dialled > 0, "the others dial the node at its new address");
    assert_eq!(net.node(MOVES).stated_address().as_deref(), Some(NEW));
    eprintln!("MOVED {NODES} nodes: {} took the where record, {dialled} dialled the new address, 0 address records", took.len());
}
