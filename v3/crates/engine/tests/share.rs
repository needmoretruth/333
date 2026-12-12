//! The shares of serving (spec/archive.md): established identities against a
//! flood of fresh ones through one address, and snapshot files a part at a time.

#![allow(clippy::unwrap_used, clippy::expect_used, clippy::indexing_slicing, missing_docs)]

mod sim;

use n333_crypto::domain;
use n333_engine::{Command, ConnId, ESTABLISHED, FRESH_NODE, MIN_CHARGE, SERVE_NODE, SERVE_SOURCE};
use n333_msg::{
    Hello, Observed, PART_BYTES, Part, Prove, REFUSED_NO_FILE, REFUSED_OFF, REFUSED_PEER, REFUSED_SOURCE, Recent, SERVED, Take, VERSION, bound, prove_body,
};
use n333_wire::{CAP_SNAPSHOT, Caps, Frame, Identity, Kind};
use sim::{Net, Node, SNAPSHOT_FILE, fake_sign, snapshot_file};

/// Behind an onion service every asker comes from here.
const LOOPBACK: u64 = 0;

fn network() -> Net {
    let mut net = Net::new(64, 6);
    net.add(Some("a:1"));
    net.add(Some("b:1"));
    net.add(Some("c:1"));
    net.genesis(0);
    net.join(1, 0);
    net.join(2, 0);
    // Long enough that a counted b present in more than ESTABLISHED epochs.
    net.run(u64::from(ESTABLISHED) + 10);
    net
}

fn frames(node: &mut Node, conn: ConnId, kind: Kind) -> Vec<Frame> {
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
    out.retain(|f| f.kind == kind.number());
    out
}

/// Connects to a from `source` as `identity`, proves with `signature` when
/// given, and sends `then`; the frames of `kind` a sent back.
fn exchange(net: &mut Net, source: u64, identity: Identity, signature: Option<Vec<u8>>, then: &[Frame], kind: Kind) -> Vec<Frame> {
    let (n, genesis, epoch) = (net.net, Some(net.id(0)), net.epoch());
    let node = net.node_mut(0);
    let conn = node.accept_from(source);
    node.received(conn, &Frame::of(Kind::Hello.number(), &Hello { net: n, genesis, version: VERSION, caps: Caps::ours(0), identity: Some(identity), epoch }));
    if let Some(signature) = signature {
        node.received(conn, &Frame::of(Kind::Prove.number(), &Prove { epoch, scheme: 1, signature }));
    }
    for f in then {
        node.received(conn, f);
    }
    let out = frames(node, conn, kind);
    node.closed(conn);
    out
}

fn recent(net: &mut Net, source: u64, identity: Identity, signature: Option<Vec<u8>>) -> Observed {
    let ask = Frame::of(Kind::Recent.number(), &Recent { after: None, most: 100, documents: true });
    exchange(net, source, identity, signature, &[ask], Kind::Observed)[0].read().unwrap()
}

/// b's proof to a for this epoch.
fn proof_of_b(net: &Net) -> Vec<u8> {
    let key = net.node(1).locals()[0].inception.key;
    fake_sign(&key, &bound(domain::SERVE_PROVE, &net.id(0)), &prove_body(&net.id(0), net.epoch()))
}

fn fresh(k: u32) -> Identity {
    let mut id = [0xEE; 32];
    id[..4].copy_from_slice(&k.to_be_bytes());
    Identity(id)
}

#[test]
fn a_fresh_flood_through_one_address_does_not_stop_an_established_archive() {
    let mut net = network();
    // Fresh identities through the onion service: they share its address.
    let mut flood = 0;
    let mut k = 0;
    while recent(&mut net, LOOPBACK, fresh(k), None).refused == SERVED {
        flood += 1;
        k += 1;
    }
    assert!(flood > 0 && flood as u64 * MIN_CHARGE <= SERVE_SOURCE, "{flood} answers through one address");
    assert_eq!(recent(&mut net, LOOPBACK, fresh(k), None).refused, REFUSED_SOURCE);
    // Fresh identities from many addresses: together at most the fresh share.
    for s in 0..SERVE_NODE / MIN_CHARGE {
        k += 1;
        recent(&mut net, 5000 + s, fresh(k), None);
    }
    let fresh_bytes = net.node(0).served().bytes;
    assert!(fresh_bytes <= FRESH_NODE + 64 * 1024, "fresh identities took {fresh_bytes}");
    assert_eq!(recent(&mut net, 9999, fresh(k + 1), None).refused, REFUSED_SOURCE);
    // b, which a long counted present, proves itself through the same address
    // and is served in the same epoch; claiming b without its key gets nothing.
    let b = net.id(1);
    assert_eq!(recent(&mut net, LOOPBACK, b, Some(vec![7; 32])).refused, REFUSED_SOURCE);
    assert_eq!(recent(&mut net, LOOPBACK, b, None).refused, REFUSED_SOURCE, "a claim alone is not established");
    let proof = proof_of_b(&net);
    let served = recent(&mut net, LOOPBACK, b, Some(proof));
    assert_eq!(served.refused, SERVED);
    assert!(served.seen.len() >= 3);
    // The node as a whole never passes its share.
    assert!(net.node(0).served().bytes <= SERVE_NODE + 64 * 1024);
}

fn take(net: &mut Net, source: u64, identity: Identity, name: &str, offset: u64) -> Part {
    let t = Frame::of(Kind::Take.number(), &Take { name: name.into(), offset });
    exchange(net, source, identity, None, &[t], Kind::Part)[0].read().unwrap()
}

#[test]
fn a_published_snapshot_is_offered_and_served_a_part_at_a_time_within_the_shares() {
    let mut net = network();
    assert_eq!(take(&mut net, 7, fresh(1), "f", 0).refused, REFUSED_OFF, "nothing published");
    net.node_mut(0).set_snapshot(Some(40));
    net.run(3);
    let offered = net.node(1).servers(CAP_SNAPSHOT);
    let a = offered.iter().find(|(id, _, _)| *id == net.id(0)).expect("b lists a as offering a snapshot");
    assert!(a.2 >= 40, "it covers {} epochs", a.2);
    // One file, taken whole a part at a time.
    let mut got = Vec::new();
    while got.len() < SNAPSHOT_FILE {
        let p = take(&mut net, 7, fresh(1), "f", got.len() as u64);
        assert_eq!((p.refused, p.total), (SERVED, SNAPSHOT_FILE as u64));
        assert!(!p.bytes.is_empty() && p.bytes.len() <= PART_BYTES as usize);
        got.extend(p.bytes);
    }
    assert_eq!(got, snapshot_file());
    assert_eq!(take(&mut net, 7, fresh(1), "../f", 0).refused, REFUSED_NO_FILE);
    // One identity stops at its own share; the next epoch it goes on.
    let mut parts = 0;
    while take(&mut net, 8, fresh(2), "f", 0).refused == SERVED {
        parts += 1;
    }
    assert!((15..=18).contains(&parts), "{parts} parts in an epoch");
    assert_eq!(take(&mut net, 8, fresh(2), "f", 0).refused, REFUSED_PEER);
    net.run(1);
    assert_eq!(take(&mut net, 8, fresh(2), "f", 0).refused, SERVED);
}
