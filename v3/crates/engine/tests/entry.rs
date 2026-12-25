//! The attack tests of entering and staying on the network: an eclipse with one
//! honest path left, a captured DHT region, a poisoned entry source and a hostile
//! meeting point. Each fails when its defence is taken out (see the report of the
//! unit that added them).

#![allow(clippy::unwrap_used, clippy::expect_used, clippy::indexing_slicing, missing_docs)]

mod sim;

use core::net::{IpAddr, Ipv4Addr, SocketAddr};
use n333_crypto::domain;
use n333_dht::{distance, r_of, route_id};
use n333_engine::{Event, Source};
use n333_msg::{Address, bound, seal};
use n333_wire::{Identity, Kind, encode};
use sim::{Net, fake_sign};

const NET: u32 = 64;

fn at(b: u8, c: u8, d: u8) -> String {
    format!("10.{b}.{c}.{d}:3333")
}

fn sock(s: &str) -> SocketAddr {
    s.parse().unwrap()
}

/// Machine `g` makes the genesis, the others join through it, and one epoch runs.
fn joined(net: &mut Net, g: usize, others: &[usize]) {
    net.genesis(g);
    for &i in others {
        net.join(i, g);
    }
    net.run(1);
}

/// A release knows the genesis before it joins: the invitation is dialled all the
/// same, and an inviter that is away does not keep the node from its other sources.
#[test]
fn an_invitation_works_in_a_program_that_knows_the_genesis() {
    let mut net = Net::new(NET, 5);
    let (g, a) = (net.add(Some(&at(1, 0, 1))), net.add(Some(&at(2, 0, 1))));
    joined(&mut net, g, &[a]);
    let genesis = net.id(g);
    let v = net.add_with(Some(&at(3, 0, 1)), |c| c.genesis = Some(genesis));
    net.join(v, a);
    net.run(1);
    assert!(net.machines[v].dialled.iter().any(|d| *d == at(2, 0, 1)), "it dialled whoever invited it");
    assert!(!net.node(v).joining() && net.node(v).knows_others(), "and joined through it");

    let w = net.add_with(Some(&at(4, 0, 1)), |c| c.genesis = Some(genesis));
    net.blocked.insert((w, a));
    net.join(w, a);
    net.node_mut(w).add_seeds(&[sock(&at(1, 0, 1))]);
    net.run(2);
    assert!(net.node(w).knows_others(), "its inviter away, it enters by a seed");
    assert!(!net.node(w).joining(), "and stops asking for the inviter");
}

#[test]
fn an_eclipse_with_one_honest_path_left_misses_no_leaf() {
    // V is behind a router, pins eight hiding nodes as its only neighbours, takes no
    // holders, and cannot reach two of the three honest nodes.
    let mut net = Net::new(NET, 5);
    let (g, a, b) = (net.add(Some(&at(1, 0, 1))), net.add(Some(&at(2, 0, 1))), net.add(Some(&at(3, 0, 1))));
    let hostile: Vec<usize> = (0..8)
        .map(|k| {
            let i = net.add(Some(&at(66, k, 1)));
            net.machines[i].hides = true;
            i
        })
        .collect();
    let pinned: Vec<Identity> = hostile.iter().map(|&i| net.id(i)).collect();
    let v = net.add_with(None, |c| {
        c.pinned = pinned;
        c.holders = 0;
    });
    net.blocked.insert((v, g));
    net.blocked.insert((v, b));
    let mut others = vec![a, b];
    others.extend(&hostile);
    joined(&mut net, g, &others);
    net.join(v, a);
    net.run(3);
    assert!(
        net.node(v).neighbours().iter().all(|n| net
            .machines
            .iter()
            .position(|m| m.engine.as_ref().is_some_and(|e| e.locals()[0].id == *n))
            .is_some_and(|i| net.machines[i].hides))
    );
    let before: Vec<(u32, u32)> = [g, a, b].iter().map(|&of| net.attendance(v, of).unwrap()).collect();
    net.run(10);
    for (k, &of) in [g, a, b].iter().enumerate() {
        let (present, absent) = net.attendance(v, of).unwrap();
        assert_eq!(present - before[k].0, 10, "V counts {of} present in every epoch");
        assert_eq!(absent, 0, "V counts {of} absent");
    }
}

/// Address `10.66.x.y` whose routing id (with `r`) is nearest `target`, for a /24
/// not in `used`.
fn nearest_address(target: &[u8; 32], r: u8, used: &[u8]) -> (u8, u8) {
    let mut best = ([0xff; 32], 0, 0);
    for x in (0..64u8).filter(|x| !used.contains(x)) {
        for y in 1..255u8 {
            let d = distance(&route_id(IpAddr::V4(Ipv4Addr::new(10, 66, x, y)), r), target);
            if d < best.0 {
                best = (d, x, y);
            }
        }
    }
    (best.1, best.2)
}

#[test]
fn a_captured_region_hides_no_record_one_honest_path_reaches() {
    // Twelve hiding nodes take the twelve routing ids nearest T (one /16, a /24
    // each) and answer every lookup with each other and no record. Six honest
    // nodes in six other /16s hold T's record.
    let mut net = Net::new(NET, 5);
    let t = net.stranger(7);
    let honest: Vec<usize> = (1..=6).map(|b| net.add(Some(&at(b, 0, 1)))).collect();
    let mut used = Vec::new();
    for _ in 0..12 {
        let r = r_of(&net.next_identity());
        let (x, y) = nearest_address(&t.id.0, r, &used);
        used.push(x);
        let i = net.add(Some(&at(66, x, y)));
        net.machines[i].hides = true;
    }
    let v = net.add(None);
    let others: Vec<usize> = (1..net.machines.len()).collect();
    joined(&mut net, honest[0], &others);
    net.run(2);
    let record = net.address_record(&t, net.id(honest[0]), None);
    for &h in &honest {
        assert!(net.node_mut(h).take_record(Kind::Address.number(), record.clone()));
    }
    assert!(net.node(v).watch().find(&t.id).is_none());
    net.node_mut(v).find(t.id);
    net.pump();
    assert!(net.node(v).watch().find(&t.id).is_some(), "the record came over the honest paths");
    assert!(net.machines[v].events.iter().any(|e| matches!(e, Event::Looked { walk: false, .. })));
}

/// A network of three honest nodes, the genesis first, run two epochs.
fn three(net: &mut Net) -> (usize, usize, usize) {
    let (g, a, b) = (net.add(Some(&at(1, 0, 1))), net.add(Some(&at(2, 0, 1))), net.add(Some(&at(3, 0, 1))));
    joined(net, g, &[a, b]);
    net.run(1);
    (g, a, b)
}

#[test]
fn a_poisoned_source_gets_no_more_than_its_share_of_first_contacts() {
    let mut net = Net::new(NET, 5);
    let (g, a, b) = three(&mut net);
    let genesis = net.id(g);
    let v = net.add_with(None, |c| c.genesis = Some(genesis));
    // A meeting point offers a hundred fresh identities at addresses that lead
    // nowhere; a contact file and a beacon offer one honest node each.
    for k in 0..100u64 {
        let addr = at(66, (k / 200) as u8, (k % 200) as u8 + 1);
        let record = net.address_record(&net.stranger(1000 + k), genesis, Some(addr));
        assert!(net.node_mut(v).offer_record(Source::Meet, &record));
    }
    net.node_mut(v).offer(Source::File, sock(&at(2, 0, 1)), None);
    let b_id = net.id(b);
    net.node_mut(v).offer(Source::Nearby, sock(&at(3, 0, 1)), Some(b_id));
    net.run(3);
    let poisoned = net.machines[v].dialled.iter().filter(|d| d.starts_with("10.66.")).count();
    assert!(poisoned <= n333_dht::PER_SOURCE, "the meeting point got {poisoned} of the first contacts");
    let reached = net.node(v).status().first_contacts;
    assert!(reached.contains(&(Source::File, 1)) && reached.contains(&(Source::Nearby, 1)), "{reached:?}");
    for of in [g, a, b] {
        assert!(net.attendance(v, of).is_some_and(|(p, _)| p >= 1), "V is on the network and counts {of}");
        assert!(net.attendance(of, v).is_some_and(|(p, _)| p >= 1), "{of} counts V present");
    }
}

#[test]
fn a_hostile_meeting_point_cannot_forge_a_contact() {
    let mut net = Net::new(NET, 5);
    let (g, a, _) = three(&mut net);
    let h = net.add(Some(&at(9, 0, 9)));
    net.join(h, g);
    net.run(1);
    let genesis = net.id(g);
    let v = net.add_with(None, |c| c.genesis = Some(genesis));
    // A's own record with H's address written in; A's identity under H's key; and
    // a record of another network.
    let real = net.node(a).own_address_record().unwrap();
    let mut forged = real.clone();
    let from = real.windows(13).position(|w| w == at(2, 0, 1).as_bytes()).unwrap();
    forged[from..from + 13].copy_from_slice(at(9, 0, 9).as_bytes());
    let h_local = net.stranger(5);
    let a_inception = net.node(a).locals()[0].inception;
    let body = Address {
        rule: 1,
        epoch: net.epoch(),
        inception: a_inception.to_bytes().to_vec(),
        addr: Some(at(9, 0, 9)),
        key: None,
        only: false,
        offers: Vec::new(),
    };
    let wrong_key = encode(&seal(&body, |bytes| (1, fake_sign(&h_local.inception.key, &bound(domain::REC_ADDR, &genesis), bytes))));
    let other_network = net.address_record(&h_local, net.id(a), Some(at(9, 0, 9)));
    for (what, record) in [("forged address", &forged), ("wrong key", &wrong_key), ("other network", &other_network)] {
        assert!(!net.node_mut(v).offer_record(Source::Meet, record), "{what} refused");
    }
    net.run(1);
    assert!(net.machines[v].dialled.is_empty(), "nothing to dial: {:?}", net.machines[v].dialled);
    // A beacon that names A's identity at H's address: H must show A's identity.
    let a_id = net.id(a);
    net.node_mut(v).offer(Source::Nearby, sock(&at(9, 0, 9)), Some(a_id));
    net.run(1);
    assert!(net.node(v).status().first_contacts.is_empty(), "H was not taken as a first contact");
    assert!(net.machines[v].events.iter().any(|e| matches!(e, Event::Dropped { reason } if reason.contains("offered"))));
    // H's Hello did not hold the sources back: the next honest candidate is dialled
    // within the next round, not two epochs later.
    net.node_mut(v).offer(Source::File, sock(&at(2, 0, 1)), None);
    net.step(u64::from(NET / 8) + 1);
    assert_eq!(net.node(v).status().first_contacts, vec![(Source::File, 1)]);
}

#[test]
fn an_invited_newcomer_also_takes_a_first_contact_from_another_source() {
    // V is invited by A and also has a contact file naming B: on its first entry
    // it reaches B through the file too, so A is not its only view.
    let mut net = Net::new(NET, 5);
    let (_, a, _) = three(&mut net);
    let v = net.add(None);
    net.node_mut(v).offer(Source::File, sock(&at(3, 0, 1)), None);
    net.join(v, a);
    net.step(u64::from(NET / 8) + 1);
    net.step(u64::from(NET / 8) + 1);
    assert_eq!(net.node(v).status().first_contacts, vec![(Source::File, 1)]);
    assert!(!net.node(v).needs_entry(), "one other source is enough");
}

#[test]
fn a_dht_walk_from_one_seed_finds_first_contacts() {
    let mut net = Net::new(NET, 5);
    let (g, a, b) = three(&mut net);
    let genesis = net.id(g);
    let v = net.add_with(None, |c| c.genesis = Some(genesis));
    net.node_mut(v).add_seeds(&[sock(&at(2, 0, 1))]);
    net.step(u64::from(NET / 8) + 1);
    net.step(u64::from(NET / 8) + 1);
    let reached = net.node(v).status().first_contacts;
    assert!(reached.first().is_some_and(|(s, n)| *s == Source::Dht && *n >= 1), "{reached:?}");
    net.run(2);
    for of in [g, a, b] {
        assert!(net.attendance(of, v).is_some_and(|(p, _)| p >= 1), "{of} counts V present");
    }
}
