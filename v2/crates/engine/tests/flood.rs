//! What a connection from an identity nobody knows can make a node send, and
//! how many connections a settled node opens.

#![allow(clippy::unwrap_used, clippy::expect_used, clippy::indexing_slicing, missing_docs)]

mod sim;

use n333_engine::{Command, Event, answer_source};
use n333_msg::{Ask, Find, Hello, Pull, Symbols, VERSION};
use n333_wire::{Caps, Frame, Identity, Kind};
use sim::Net;
use std::collections::BTreeMap;

const NET: u32 = 64;

/// Bytes node `at` sends, by frame kind, to one fresh identity that dials in from
/// `source`, says Hello and then `asks`, reading everything it is sent.
fn answer_to_stranger(net: &mut Net, at: usize, k: u64, source: u64, asks: &[Frame]) -> BTreeMap<u16, usize> {
    let mut id = [0xEE; 32];
    id[..8].copy_from_slice(&k.to_be_bytes());
    answer_as(net, at, Identity(id), source, asks)
}

/// Bytes node `at` sends, by frame kind, to a dialler that names `identity`.
fn answer_as(net: &mut Net, at: usize, identity: Identity, source: u64, asks: &[Frame]) -> BTreeMap<u16, usize> {
    let genesis = Some(net.id(0));
    let hello = Hello { net: NET, genesis, version: VERSION, caps: Caps::ours(1), identity: Some(identity), epoch: net.epoch() };
    let node = net.node_mut(at);
    let conn = node.accept_from(source);
    node.received(conn, &Frame::of(Kind::Hello.number(), &hello));
    for f in asks {
        node.received(conn, f);
    }
    let mut out = BTreeMap::new();
    loop {
        let mut any = false;
        for c in node.drain() {
            if let Command::Send { conn: to, bytes, .. } = c
                && to == conn
            {
                any = true;
                let mut rest = &bytes[..];
                while rest.len() >= 4 {
                    let n = u32::from_be_bytes(rest[..4].try_into().unwrap()) as usize;
                    let f = Frame::from_bytes(rest[4..4 + n].to_vec()).unwrap();
                    *out.entry(f.kind).or_default() += 4 + n;
                    rest = &rest[4 + n..];
                }
            }
        }
        if !any {
            break;
        }
        node.flushed(conn);
    }
    node.closed(conn);
    out
}

fn asks(net: &Net) -> Vec<Frame> {
    let all: Vec<_> = (0..net.machines.len()).map(|i| net.id(i).reference()).collect();
    vec![
        Frame::of(Kind::Ask.number(), &Ask { ages: true, file: true }),
        Frame::of(Kind::Pull.number(), &Pull { epoch: net.epoch(), want: all }),
        Frame::of(Kind::Symbols.number(), &Symbols { start: 0, symbols: n333_roll::symbols(&[], 0, 32) }),
    ]
}

/// In a settled network of ten, a node opens per epoch its pushes, about three
/// reconciliations (one more rides on a push), no ask beside the pushes and a
/// lookup round every fourth epoch, and nobody is counted absent. Before: every
/// push reconciled, an ask went out beside the pushes, and the lookups ran each
/// epoch.
#[test]
fn a_settled_node_opens_one_connection_per_errand_and_few_besides() {
    let mut net = Net::new(NET, 6);
    let a = net.add(Some("a:1"));
    net.genesis(a);
    for k in 0..9 {
        let m = net.add(Some(&format!("m{k}:1")));
        net.join(m, a);
    }
    net.run(4);
    for m in &mut net.machines {
        m.events.clear();
        m.sent.clear();
    }
    net.run(8);
    let (mut opened, mut epochs, mut symbols) = ([0u32; 4], 0u32, 0u64);
    for m in &net.machines {
        for e in &m.events {
            if let Event::Connections { push, reconcile, ask, find, .. } = e {
                epochs += 1;
                for (o, n) in opened.iter_mut().zip([push, reconcile, ask, find]) {
                    *o += n;
                }
            }
        }
        symbols += m.sent.get(&Kind::Symbols.number()).copied().unwrap_or(0);
    }
    let [push, reconcile, ask, find] = opened.map(|n| f64::from(n) / f64::from(epochs));
    assert!((7.5..=9.0).contains(&push), "pushes {push}");
    assert!(reconcile <= 4.0, "reconciliations {reconcile}");
    assert!(ask <= 0.2, "asks {ask}");
    assert!(find <= 2.0, "lookups {find}");
    // Every push reconciled before: some 5.8 KB of symbols a node an epoch.
    assert!(symbols / u64::from(epochs) < 3000, "symbols {} B a node an epoch", symbols / u64::from(epochs));
    assert!(net.absent_anywhere(&(0..10).collect::<Vec<_>>()).is_empty());
}

/// A node that cannot be dialled looks its own identity up: the Found it gets
/// does not carry its own records back.
#[test]
fn a_find_for_the_askers_own_identity_brings_no_records() {
    let mut net = Net::new(NET, 5);
    let a = net.add(Some("a:1"));
    net.genesis(a);
    let m = net.add(Some("m:1"));
    net.join(m, a);
    net.run(3);
    let target = net.id(m);
    let find = [Frame::of(Kind::Find.number(), &Find { target: target.0 })];
    let own = answer_as(&mut net, a, target, 0, &find);
    let other = answer_to_stranger(&mut net, a, 1, 0, &find);
    let found = |s: &BTreeMap<u16, usize>| s.get(&Kind::Found.number()).copied().unwrap_or(0);
    // The simulation signs with short stand-in signatures: the records are small here.
    assert!(found(&own) + 100 < found(&other), "a stranger gets the records, the identity itself does not: {own:?} {other:?}");
}

/// The frame kinds a node sends on request (or, a pull, of its own) that count
/// against the shares of connections that came in.
const ANSWERS: [Kind; 6] = [Kind::Items, Kind::Leaves, Kind::Ages, Kind::File, Kind::Found, Kind::Pull];

fn answered(sent: &BTreeMap<u16, usize>) -> u64 {
    ANSWERS.iter().filter_map(|k| sent.get(&k.number())).map(|n| *n as u64).sum()
}

#[test]
fn strangers_from_one_address_take_one_share_and_leave_the_rest() {
    let mut net = Net::new(NET, 5);
    // A board's watch, so the share is a few dozen answers.
    let a = net.add_with(Some("a:1"), |c| c.watch = 300);
    let share = answer_source(300);
    net.genesis(a);
    for k in 0..6 {
        let m = net.add(Some(&format!("m{k}:1")));
        net.join(m, a);
    }
    net.run(3);
    let frames = asks(&net);
    let first = answer_to_stranger(&mut net, a, 0, 7, &frames);
    let one = answered(&first);
    assert!(first.contains_key(&Kind::Items.number()), "a stranger's reconciliation is answered: {first:?}");
    assert!(!first.contains_key(&Kind::Pull.number()), "nothing is pulled from a stranger: {first:?}");
    // Fresh identities from one address until well past its share, in one epoch.
    let epoch = net.epoch();
    let rounds = share / one + 50;
    let mut total = one;
    let mut cut = 0;
    for k in 1..rounds {
        let n = answered(&answer_to_stranger(&mut net, a, k, 7, &frames));
        cut += usize::from(n < one);
        total += n;
    }
    assert_eq!(net.epoch(), epoch, "one epoch");
    assert!(total <= share, "{total} bytes answered to one address");
    // Records are charged by their stored size and a little for framing, so a
    // little less goes on the wire than the share.
    assert!(total > share / 100 * 95, "the share was used: {total}, {cut} answers cut short");
    let late = answer_to_stranger(&mut net, a, rounds, 7, &frames);
    // Only the empty Leaves frame that ends every pull's answer.
    assert!(answered(&late) <= 16, "{late:?}");
    let other = answer_to_stranger(&mut net, a, rounds + 1, 9, &frames);
    assert_eq!(answered(&other), one, "another address gets its own share");
}
