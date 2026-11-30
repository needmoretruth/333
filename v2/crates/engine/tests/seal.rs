//! Sealing as the engine sees it (spec/stable.md 5.1): a node states its static key
//! only next to an address others can dial, every dial asks for the key the
//! dialled identity's record names, and a node in "sealed only" mode never dials a
//! node that does not seal, yet still counts it through the nodes that do.

#![allow(clippy::unwrap_used, clippy::expect_used, clippy::indexing_slicing, missing_docs)]

mod sim;

use n333_engine::{Journal, Log, Seal};
use n333_msg::{Address, open_signed};
use sim::Net;

const NET: u32 = 64;

/// The address record machine `at` holds of machine `of`.
fn record(net: &Net, at: usize, of: usize) -> Option<Address> {
    let (_, m) = net.node(at).watch().find(&net.id(of))?;
    let bytes = net.node(at).journal().read(Log::Address, m.address_at)?;
    open_signed::<Address>(&bytes).ok().map(|o| o.body)
}

fn key(b: u8) -> Option<[u8; 32]> {
    Some([b; 32])
}

/// A node nobody can dial publishes no address and no key: the only thing it
/// shows about where it runs is the connections it opens itself.
#[test]
fn a_node_that_takes_no_connections_states_no_address_and_no_key() {
    let mut net = Net::new(NET, 5);
    let a = net.add_with(Some("a:1"), |c| c.key = key(1));
    net.genesis(a);
    let b = net.add_with(None, |c| c.key = key(2));
    net.join(b, a);
    net.run(3);
    let held = record(&net, a, b).expect("a holds b's record");
    assert_eq!((held.addr, held.key), (None, None), "b states neither");
    let own = record(&net, b, b).unwrap();
    assert_eq!((own.addr, own.key), (None, None));
    assert!(net.node(b).own_address_record().is_none(), "nothing for a meeting point either");
    let of_a = record(&net, b, a).unwrap();
    assert_eq!((of_a.addr.as_deref(), of_a.key), (Some("a:1"), key(1)), "a dialable node names its key");
    assert_eq!(net.machines[b].plain + net.machines[a].plain, 0, "sealed throughout");
}

/// The first dial (an invitation) knows no key; every later dial asks for the
/// key the record names, or plain for a node whose record names none.
#[test]
fn dials_ask_for_the_key_the_record_names() {
    let mut net = Net::new(NET, 5);
    let a = net.add_with(Some("a:1"), |c| c.key = key(1));
    net.genesis(a);
    let p = net.add(Some("p:1"));
    net.join(p, a);
    let b = net.add_with(Some("b:1"), |c| c.key = key(2));
    net.join(b, a);
    net.run(4);
    let seals = &net.machines[b].seals;
    assert_eq!(seals[0], ("a:1".into(), Seal::Unknown), "the invitation names no key");
    assert!(seals.iter().skip(1).filter(|(to, _)| to == "a:1").all(|(_, s)| *s == Seal::Key([1; 32])));
    assert!(seals.iter().filter(|(to, _)| to == "p:1").all(|(_, s)| *s == Seal::Plain));
    assert!(seals.iter().any(|(to, _)| to == "p:1"), "b dials p in plain");
    assert!(net.absent_anywhere(&[a, p, b]).is_empty(), "{:?}", net.absent_anywhere(&[a, p, b]));
}

/// A node in "sealed only" mode next to plain ones: it opens no plain connection,
/// never dials them, and counts them all the same.
#[test]
fn a_sealed_only_node_never_talks_plain_and_still_counts_the_plain_ones() {
    let mut net = Net::new(NET, 5);
    let a = net.add_with(Some("a:1"), |c| c.key = key(1));
    net.genesis(a);
    let plain: Vec<usize> = (0..2).map(|k| net.add(Some(&format!("p{k}:1")))).collect();
    let only: Vec<usize> = (0..2).map(|k| net.add_with(Some(&format!("o{k}:1")), |c| (c.key, c.plain) = (key(10 + k), false))).collect();
    for &m in plain.iter().chain(&only) {
        net.join(m, a);
    }
    net.run(6);
    for &o in &only {
        assert_eq!(net.machines[o].plain, 0, "only-node {o} opened or took a plain connection");
        assert!(net.machines[o].seals.iter().all(|(_, s)| *s != Seal::Plain), "no plain dial asked");
        assert!(!net.machines[o].dialled.iter().any(|d| d.starts_with('p')), "plain nodes are never dialled");
    }
    let all: Vec<usize> = [a].into_iter().chain(plain.iter().copied()).chain(only.iter().copied()).collect();
    for at in &all {
        for of in &all {
            assert!(net.attendance(*at, *of).is_some_and(|(present, _)| present > 0), "{at} does not count {of}");
        }
    }
    let late: Vec<_> = net.absent_anywhere(&all).into_iter().filter(|(_, _, n)| *n > 1).collect();
    assert!(late.is_empty(), "{late:?}");
}
