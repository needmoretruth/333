//! A second document under a believer's name, as a break of SHA-2 would make
//! one (spec/stable.md 12): names are cut to 20 bits in this process, so the
//! test finds such a document by trying nonces, and every node that holds the
//! first document refuses the second, before and after the switch, while the
//! believer stays counted.

#![cfg(debug_assertions)]
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::indexing_slicing, missing_docs)]

mod sim;

use n333_crypto::{Family, Seed, Suite};
use n333_engine::{Event, Local, Switch, crossing_record};
use n333_wire::Kind;
use sim::Net;

const NET: u32 = 64;

/// The forger's own document (key and bridges its seed's), varied until it has
/// the name `name`.
fn forge(net: &Net, name: n333_wire::Identity, k: u8) -> Local {
    let seed = Seed::from_bytes([k; 32]);
    let mut doc = Local::create(seed.clone(), net.epoch(), 5).unwrap().0.inception;
    doc.nonce = doc.search(0, 1, 1 << 26, |id| *id == name).expect("a second document within 2^26 tries");
    assert_eq!(doc.identity(), name);
    Local::open(seed, doc).unwrap()
}

#[test]
fn a_second_document_under_a_held_name_is_refused() {
    n333_wire::weaken_names();
    let mut net = Net::new(NET, 5);
    for a in ["a:1", "b:1", "c:1"] {
        net.add(Some(a));
    }
    net.add_v1(Some("d:1"));
    net.genesis(0);
    for i in 1..4 {
        net.join(i, 0);
    }
    net.run(4);
    let genesis = net.node(0).genesis().unwrap();
    for victim in [1, 3] {
        let name = net.id(victim);
        assert!((0..4).all(|w| net.counts_now(w, name)));
        let forged = forge(&net, name, 200 + victim as u8);
        let address = net.address_now(&forged, genesis);
        for w in [0, 2] {
            assert!(!net.node_mut(w).take_record(Kind::Address.number(), address.clone()), "{w} refuses the second document");
        }
    }
    net.run(1);
    for (w, victim) in [(0, 1), (2, 1), (0, 3), (2, 3)] {
        let name = net.id(victim);
        assert!(net.machines[w].events.iter().any(|e| matches!(e, Event::Impostor { identity } if *identity == name)), "{w} refused it as a second document");
    }
    // After the switch the forger crosses its document with its own bridge.
    let switch = Switch { epoch: net.epoch() + 2, suite: Suite::Two };
    for i in 0..4 {
        net.switch_build(i, switch);
    }
    while net.epoch() <= switch.epoch {
        net.run(1);
    }
    let name = net.id(1);
    let forged = forge(&net, name, 211);
    let (crossing, crossed, _) = crossing_record(&forged, Family::Sha3, Suite::Two, net.epoch(), &genesis, 1).unwrap();
    let address = net.address_now(&crossed, genesis);
    assert!(!net.node_mut(0).take_record(Kind::Crossing.number(), crossing));
    assert!(!net.node_mut(0).take_record(Kind::Address.number(), address));
    net.run(2);
    assert!(net.machines[0].events.iter().any(|e| matches!(e, Event::Impostor { identity } if *identity == name)), "the refusal is in the log");
    for of in 0..4 {
        let id = net.id(of);
        assert!((0..4).all(|w| net.counts_now(w, id)), "{of} still counted everywhere");
    }
}
