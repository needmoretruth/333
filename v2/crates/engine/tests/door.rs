//! A node behind a router that opened no port states its door (spec/entry.md
//! section 11): others then hold a dialable address for it and dial it through
//! the door, and the door node does not take its own address for the other's. A node
//! still asking its router signs no address record until it knows.

#![allow(clippy::unwrap_used, clippy::expect_used, clippy::indexing_slicing, clippy::print_stdout, missing_docs)]

mod sim;

use sim::Net;

const NET: u32 = 64;

/// Whether machine `at` holds a dialable address for machine `of`.
fn dialable(net: &Net, at: usize, of: usize) -> bool {
    let id = net.id(of);
    net.node(at).status().identities.iter().any(|m| m.id == id && m.reachable)
}

#[test]
fn a_node_behind_a_door_is_dialled_through_it() {
    let mut net = Net::new(NET, 5);
    let a = net.add(Some("a:1"));
    net.genesis(a);
    let c = net.add(Some("c:1"));
    net.join(c, a);
    let b = net.add(None);
    net.join(b, a);
    net.run(2);
    assert!(!dialable(&net, c, b), "no address before a door");
    net.node_mut(b).set_door(Some("a:1".into()));
    // A new address reaches the record at the next epoch (one record an epoch).
    net.run(3);
    assert!(dialable(&net, c, b), "the door makes b dialable");
    assert!(!dialable(&net, a, b), "the door node itself does not dial its door client");
    let id = net.id(b);
    let through: Vec<usize> = (0..3).filter(|&m| net.machines[m].through.contains(&id)).collect();
    println!("DOOR dialled through by {through:?}");
    assert!(!through.is_empty(), "someone dialled b through its door");
    assert!(net.machines[b].through.is_empty(), "b dials nobody through a door");
    // The door closes: from the next record on b states nothing again.
    net.node_mut(b).set_door(None);
    net.run(2);
    assert!(!dialable(&net, c, b), "no door, no address");
}

#[test]
fn a_node_asking_its_router_signs_no_record_until_it_knows() {
    let mut net = Net::new(NET, 5);
    let a = net.add(Some("a:1"));
    net.genesis(a);
    let b = net.add(Some("b:1"));
    net.node_mut(b).hold_address(true);
    net.join(b, a);
    net.step(u64::from(NET / 4));
    assert!(net.node(b).own_address_record().is_none(), "held while the router has not answered");
    net.node_mut(b).hold_address(false);
    net.step(1);
    assert!(net.node(b).own_address_record().is_some(), "signed once it knows");
}

/// A node behind a router that enters in the middle of an epoch signs its first
/// record only once its door is open, after the network's file came: its leaf
/// goes out then, not at the next epoch.
#[test]
fn a_node_entering_mid_epoch_behind_a_door_has_its_leaf_taken_soon() {
    const LONG: u32 = 320;
    let mut net = Net::new(LONG, 5);
    let a = net.add(Some("a:1"));
    net.genesis(a);
    let c = net.add(Some("c:1"));
    net.join(c, a);
    net.run(2);
    // Into the middle of an epoch.
    while net.now % u64::from(LONG) < u64::from(LONG) / 2 {
        net.step(5);
    }
    let b = net.add(None);
    net.node_mut(b).hold_address(true);
    net.join(b, a);
    for _ in 0..30 {
        net.step(1);
    }
    assert!(net.node(b).own_address_record().is_none(), "held while the door opens");
    // It chose its neighbours meanwhile, and their pushes went out with no record.
    assert!(!net.node(b).status().neighbours.is_empty(), "neighbours chosen while held");
    net.node_mut(b).set_door(Some("a:1".into()));
    net.node_mut(b).hold_address(false);
    let mut waited = 0;
    while net.node(b).status().took_leaf == 0 && waited < 60 {
        net.step(1);
        waited += 1;
    }
    println!("LEAF taken after {waited} s");
    assert!(net.node(b).status().took_leaf > 0, "a node took b's leaf within a minute");
    // Not only by a pull of a node that happened to hear of it: b pushed its leaf
    // in the epoch it entered (on the live network nobody else had heard of it).
    let entered = net.epoch();
    net.step(u64::from(LONG));
    let pushed = net.machines[b].events.iter().find_map(|e| match e {
        n333_engine::Event::Connections { epoch, push, .. } if *epoch == entered => Some(*push),
        _ => None,
    });
    println!("PUSHES in the epoch it entered: {pushed:?}");
    assert!(pushed.is_some_and(|p| p > 0), "b pushed its leaf in the epoch it entered");
}
