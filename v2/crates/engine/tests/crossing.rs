//! Leaving SHA-2 without stopping the network (spec/stable.md 12): identities
//! of both document versions get bridges, the builds that name the switch come
//! one machine at a time, and on the switch day every identity crosses to a
//! suite nothing committed to in advance (SHA-3 chains, SLH-DSA-SHAKE) and
//! stays a believer under its name.

#![allow(clippy::unwrap_used, clippy::expect_used, clippy::indexing_slicing, missing_docs)]

mod sim;

use n333_crypto::{Family, Seed, Suite};
use n333_engine::{Event, Journal, Local, Log, Switch, crossing_record};
use n333_wire::Kind;
use sim::Net;

const NET: u32 = 64;

/// Machines 0 (genesis) and 3 have documents of version 2, 1 and 2 of
/// version 1; all joined and counted.
fn network() -> Net {
    let mut net = Net::new(NET, 5);
    net.add(Some("a:1"));
    net.add_v1(Some("b:1"));
    net.add_v1(Some("c:1"));
    net.add(Some("d:1"));
    net.genesis(0);
    for i in 1..4 {
        net.join(i, 0);
    }
    net.run(4);
    net
}

/// Whether every machine counts every one of `ids` now.
fn all_count(net: &Net, ids: &[n333_wire::Identity]) -> bool {
    (0..net.machines.len()).filter(|m| net.machines[*m].up).all(|w| ids.iter().all(|id| net.counts_now(w, *id)))
}

#[test]
fn every_identity_crosses_at_the_switch_and_stays_a_believer() {
    let mut net = network();
    let ids: Vec<_> = (0..4).map(|i| net.id(i)).collect();
    assert_eq!(net.node(1).locals()[0].inception.version(), 1);
    assert_eq!(net.node(0).locals()[0].inception.version(), 2);
    assert!(all_count(&net, &ids), "all counted before");
    // The identities of version 1 stated their bridges; every node holds both.
    for w in 0..4 {
        assert_eq!(net.node_mut(w).journal_mut().positions(Log::Bridge).len(), 2, "{w} holds the two bridge records");
    }
    let switch = Switch { epoch: net.epoch() + 6, suite: Suite::Two };
    // The new build reaches the machines one by one; the network keeps counting.
    for i in 0..4 {
        net.switch_build(i, switch);
        net.run(1);
        assert!(all_count(&net, &ids), "all counted while machine {i} took the new build");
    }
    while net.epoch() < switch.epoch {
        net.run(1);
    }
    let before: Vec<_> = (0..4).map(|of| net.attendance((of + 1) % 4, of).unwrap().0).collect();
    net.run(4);
    for (i, id) in ids.iter().enumerate() {
        let l = &net.node(i).locals()[0];
        assert_eq!((l.suite(), l.id), (Suite::Two, *id), "machine {i} runs suite 2 under its name");
        assert!(net.machines[i].events.iter().any(|e| matches!(e, Event::Crossed { identity, suite: 2 } if identity == id)));
    }
    assert!(all_count(&net, &ids), "all counted after the switch");
    for (of, then) in before.iter().enumerate() {
        let after = net.attendance((of + 1) % 4, of).unwrap().0;
        assert!(after >= then + 3, "{of} kept being counted across the switch: {then} then {after}");
    }
    // A restart keeps the crossed key: the node walks its crossings again.
    net.restart(1);
    net.run(2);
    assert_eq!(net.node(1).locals()[0].suite(), Suite::Two);
    assert!(all_count(&net, &ids), "all counted after a restart on the new suite");
}

#[test]
fn only_bridges_held_before_the_switch_carry_a_crossing() {
    let mut net = network();
    let genesis = net.node(0).genesis().unwrap();
    let switch = Switch { epoch: net.epoch() + 2, suite: Suite::Two };
    for i in 0..4 {
        net.machines[i].cfg.switch = Some(switch);
        net.restart(i);
    }
    // An identity of version 1 whose address came before the switch and
    // whose bridge record comes only after it (a node that ran an old build
    // through the switch, or a forgery once SHA-2 is broken).
    let late = Local::create_v1(Seed::from_bytes([77; 32]), net.epoch(), 5).unwrap().0.with_roots(n333_crypto::bridge::Roots::from_secret(&[77; 32]));
    let address = net.address_now(&late, genesis);
    assert!(net.node_mut(1).take_record(Kind::Address.number(), address));
    while net.epoch() < switch.epoch {
        net.run(1);
    }
    let record = net.bridge_record(&late, genesis);
    assert!(!net.node_mut(1).take_record(Kind::Bridge.number(), record), "a bridge record after the switch is refused");
    let (crossing, ..) = crossing_record(&late, Family::Sha3, Suite::Two, net.epoch(), &genesis, 1).unwrap();
    assert!(!net.node_mut(1).take_record(Kind::Crossing.number(), crossing), "its crossing has no bridge to stand on");
    // A crossing to a suite other than the switch's, or by a bridge of the
    // family being left, is refused even for an identity that holds bridges.
    let v2 = &net.node(3).locals()[0];
    assert!(crossing_record(v2, Family::Sha2, Suite::Two, net.epoch(), &genesis, 1).is_none(), "no bridge in SHA-2");
    let (to_one, ..) = crossing_record(v2, Family::Blake2s, Suite::One, net.epoch(), &genesis, 1).unwrap();
    assert!(!net.node_mut(0).take_record(Kind::Crossing.number(), to_one));
}

/// The `crossing` vectors of spec/vectors/bridge.txt, as `key: value` maps.
fn crossing_vectors() -> Vec<std::collections::BTreeMap<String, String>> {
    let path = concat!(env!("CARGO_MANIFEST_DIR"), "/../../spec/vectors/bridge.txt");
    let text = std::fs::read_to_string(path).unwrap();
    let blocks = text.split("\n\n").filter(|b| b.contains("kind: crossing\n"));
    blocks.map(|b| b.lines().filter_map(|l| l.split_once(": ")).map(|(k, v)| (k.to_string(), v.to_string())).collect()).collect()
}

fn unhex(s: &str) -> Vec<u8> {
    (0..s.len()).step_by(2).map(|i| u8::from_str_radix(&s[i..i + 2], 16).unwrap()).collect()
}

/// What a node makes when it crosses (the document, the new key and the
/// record) is what the spec's vectors say, bit for bit.
#[test]
fn the_engine_crosses_as_the_spec_vectors_say() {
    let vectors = crossing_vectors();
    assert_eq!(vectors.len(), 2);
    for v in vectors {
        let seed = Seed::from_bytes(unhex(&v["seed"]).try_into().unwrap());
        let (local, _) = Local::create(seed, v["created"].parse().unwrap(), v["height"].parse().unwrap()).unwrap();
        assert_eq!(local.inception.to_bytes().to_vec(), unhex(&v["document"]));
        let family = Family::from_number(v["family"].parse().unwrap()).unwrap();
        let suite = Suite::from_number(v["suite"].parse().unwrap()).unwrap();
        let genesis = n333_wire::Identity(unhex(&v["genesis"]).try_into().unwrap());
        let (record, next, _) = crossing_record(&local, family, suite, v["epoch"].parse().unwrap(), &genesis, 1).unwrap();
        assert_eq!(next.public().0.to_vec(), unhex(&v["next_key"]));
        assert_eq!(n333_crypto::hash(b"", &record).to_vec(), unhex(&v["record_sha256"]));
    }
}

/// The machine's signing names the scheme of the key that signed: a key of
/// suite 2 signs in scheme 2 (the simulation's fake signatures cannot show
/// this; a release that labelled them scheme 1 refused its own records after
/// the switch in the lab).
#[test]
fn a_suite_two_key_signs_as_scheme_two() {
    struct Os;
    impl n333_engine::Platform for Os {
        fn random(&mut self) -> [u8; 32] {
            [4; 32]
        }
    }
    let key = n333_crypto::SecretKey::derive_in(Suite::Two, &Seed::from_bytes([8; 32]), 0);
    let (scheme, sig) = n333_engine::Platform::sign(&mut Os, &key, b"333.v2.test", b"333");
    assert_eq!(scheme, 2);
    assert_eq!(n333_crypto::verify(&key.public(), b"333.v2.test", b"333", scheme, &sig), Ok(()));
}
