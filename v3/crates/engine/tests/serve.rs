//! Serving recent records (spec/archive.md): pages, refusals, and the shares of
//! an identity, a network address and the node in one epoch.

#![allow(clippy::unwrap_used, clippy::expect_used, clippy::indexing_slicing, missing_docs)]

mod sim;

use n333_engine::{Command, ConnId, FRESH_NODE, MIN_CHARGE, SERVE_NODE, SERVE_PEER, SERVE_SOURCE};
use n333_msg::{Hello, Observed, REFUSED_NO_IDENTITY, REFUSED_NODE, REFUSED_OFF, REFUSED_PEER, REFUSED_SOURCE, Recent, SERVED, VERSION, epochs_of};
use n333_wire::{Caps, Frame, Identity, Kind};
use sim::{Net, Node};

const NET: u32 = 64;

fn network(serve: bool) -> Net {
    let mut net = Net::new(NET, 6);
    net.add_with(Some("a:1"), |c| c.serve = serve);
    net.add(Some("b:1"));
    net.add(Some("c:1"));
    net.genesis(0);
    net.join(1, 0);
    net.join(2, 0);
    net.run(12);
    net
}

/// The frames `node` sent on `conn` since the last drain.
fn sent(node: &mut Node, conn: ConnId) -> Vec<Frame> {
    let mut out = Vec::new();
    for c in node.drain() {
        if let Command::Send { conn: k, bytes, .. } = c
            && k == conn
        {
            let mut rest = &bytes[..];
            while rest.len() >= 4 {
                let n = u32::from_be_bytes(rest[..4].try_into().unwrap()) as usize;
                out.push(Frame::from_bytes(rest[4..4 + n].to_vec()).unwrap());
                rest = &rest[4 + n..];
            }
        }
    }
    out
}

/// An asker from network address `source` that shows `identity`: its Hello,
/// then one Recent; the answer.
fn ask(net: &mut Net, source: u64, identity: Option<Identity>, documents: bool) -> Observed {
    let (n, genesis, epoch) = (net.net, Some(net.id(0)), net.epoch());
    let node = net.node_mut(0);
    let conn = node.accept_from(source);
    let hello = Hello { net: n, genesis, version: VERSION, caps: Caps::ours(0), identity, epoch };
    node.received(conn, &Frame::of(Kind::Hello.number(), &hello));
    node.received(conn, &Frame::of(Kind::Recent.number(), &Recent { after: None, most: 100, documents }));
    let answer = sent(node, conn).into_iter().find(|f| f.kind == Kind::Observed.number()).expect("an Observed");
    node.closed(conn);
    answer.read().unwrap()
}

#[test]
fn a_node_serves_what_it_observed_and_says_so_in_its_record() {
    let mut net = network(true);
    let o = ask(&mut net, 7, Some(Identity([5; 32])), false);
    assert_eq!(o.refused, SERVED);
    assert_eq!(o.seen.len(), 3);
    assert!(!o.more);
    let b = o.seen.iter().find(|s| s.identity == net.id(1)).unwrap();
    let present = epochs_of(&b.present, o.closed).unwrap();
    assert!(present.len() >= 8, "b counted present: {present:?}");
    assert!(b.value.is_some() && b.document.is_none());
    let with = ask(&mut net, 7, Some(Identity([5; 32])), true);
    assert!(with.seen.iter().all(|s| s.document.as_ref().is_some_and(|d| n333_wire::Inception::from_bytes(d).is_some())));
    // Its address record offers the capability with the epochs it holds, and
    // the other nodes list it as a server.
    let servers = net.node(1).servers(n333_wire::CAP_RECENT);
    let a = servers.iter().find(|(id, _, _)| *id == net.id(0)).expect("b lists a as a server");
    assert_eq!(a.1, "a:1");
    assert!((1..=333).contains(&a.2), "the epochs it holds: {}", a.2);
    assert!(servers.iter().all(|(id, _, _)| *id != net.id(1)), "never itself");
}

#[test]
fn a_node_that_does_not_serve_refuses_and_offers_nothing() {
    let mut net = network(false);
    assert_eq!(ask(&mut net, 7, Some(Identity([5; 32])), false).refused, REFUSED_OFF);
    assert!(net.node(1).servers(n333_wire::CAP_RECENT).iter().all(|(id, _, _)| *id != net.id(0)));
    assert_eq!(ask(&mut network(true), 7, None, false).refused, REFUSED_NO_IDENTITY, "an asker must show an identity");
}

#[test]
fn a_flood_of_fresh_identities_stays_within_the_shares_and_an_honest_asker_is_served() {
    let mut net = network(true);
    let mut flood_bytes = 0u64;
    let mut refused = Vec::new();
    for k in 0..(SERVE_NODE / MIN_CHARGE) as u32 + 50 {
        let mut fresh = [0u8; 32];
        fresh[..4].copy_from_slice(&k.to_be_bytes());
        let o = ask(&mut net, 99, Some(Identity(fresh)), true);
        if o.refused == SERVED {
            flood_bytes += MIN_CHARGE.max(n333_wire::encode(&o).len() as u64);
        } else {
            refused.push(o.refused);
        }
    }
    assert!(flood_bytes <= SERVE_SOURCE + 64 * 1024, "one address took {flood_bytes}");
    assert!(refused.iter().all(|r| *r == REFUSED_SOURCE));
    let honest = ask(&mut net, 5, Some(Identity([1; 32])), true);
    assert_eq!(honest.refused, SERVED, "an asker elsewhere is served in the same epoch");
    // One identity alone stops at its own share.
    let mut peer = 0;
    while ask(&mut net, 6, Some(Identity([2; 32])), false).refused == SERVED {
        peer += 1;
    }
    assert_eq!(peer, SERVE_PEER / MIN_CHARGE);
    assert_eq!(ask(&mut net, 6, Some(Identity([2; 32])), false).refused, REFUSED_PEER);
    // Fresh identities from many addresses together stop at the fresh share,
    // half the node's (the rest is for established ones: tests/share.rs).
    let mut last = SERVED;
    for k in 0..SERVE_NODE / MIN_CHARGE {
        let mut id = [3u8; 32];
        id[..8].copy_from_slice(&k.to_be_bytes());
        last = ask(&mut net, 1000 + k, Some(Identity(id)), false).refused;
        if last != SERVED {
            break;
        }
    }
    assert_eq!(last, REFUSED_SOURCE);
    assert!(net.node(0).served().bytes <= FRESH_NODE + 64 * 1024);
    assert_ne!(last, REFUSED_NODE, "the fresh share ends before the node's");
    // The next epoch the shares start again.
    net.run(1);
    assert_eq!(ask(&mut net, 99, Some(Identity([4; 32])), false).refused, SERVED);
    assert!(net.node(0).served().bytes_before > 0);
}
