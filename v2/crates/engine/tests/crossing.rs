//! Leaving SHA-2 without stopping the network (spec/stable.md 12): a genesis
//! of document version 1 the program pins and identities of version 2, the
//! builds that name the switch come one machine at a time, and on the switch
//! day every identity crosses with all its bridges to a suite nothing
//! committed to in advance (SHA-3 chains, SLH-DSA-SHAKE) and stays a believer
//! under its name. A recovery before the switch and one after it move an
//! identity on, and a node first started after the switch takes the whole
//! history.

#![allow(clippy::unwrap_used, clippy::expect_used, clippy::indexing_slicing, missing_docs)]

mod sim;

use n333_crypto::{Seed, Suite};
use n333_engine::{Event, Local, Pin, Switch, crossing_record};
use n333_wire::Kind;
use sim::Net;

const NET: u32 = 64;

pub fn network() -> (Net, Pin) {
    Net::pinned(NET)
}

/// Whether every machine that is up counts every one of `ids` now.
fn all_count(net: &Net, ids: &[n333_wire::Identity]) -> bool {
    (0..net.machines.len()).filter(|m| net.machines[*m].up).all(|w| ids.iter().all(|id| net.counts_now(w, *id)))
}

#[test]
fn every_identity_crosses_at_the_switch_and_stays_a_believer() {
    let (mut net, pin) = network();
    let ids: Vec<_> = (0..4).map(|i| net.id(i)).collect();
    assert_eq!(net.node(0).locals()[0].inception.version(), 1);
    assert_eq!(net.node(1).locals()[0].inception.version(), 2);
    assert!(all_count(&net, &ids), "all counted before");
    // Machine 3 recovers before the switch: it crosses with the bridges its
    // recovery named.
    let first = net.machines[3].seed;
    let (record, local) = net.turn_record(3, first, false);
    let (local, marks) = local.unwrap();
    net.rotate(3, record, local, marks);
    net.run(2);
    assert!(all_count(&net, &ids), "all counted after a recovery");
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
    net.restart(3);
    net.run(2);
    assert_eq!(net.node(1).locals()[0].suite(), Suite::Two);
    assert_eq!(net.node(3).locals()[0].suite(), Suite::Two);
    assert!(all_count(&net, &ids), "all counted after a restart on the new suite");
    // A recovery after the switch moves machine 2 to generation 1 in suite 2.
    let first = net.machines[2].seed;
    let (record, local) = net.turn_record(2, first, false);
    let (local, marks) = local.unwrap();
    assert_eq!(local.suite(), Suite::Two);
    net.rotate(2, record, local, marks);
    net.run(3);
    assert!(all_count(&net, &ids), "all counted after a recovery on the new suite");
    // A node first started after all of it takes the history from the others
    // and counts every identity.
    let late = net.late("n:1", pin, Some(switch), 1);
    net.run(4);
    assert!(ids.iter().all(|id| net.counts_now(late, *id)), "the late node counts everyone");
    assert_eq!(net.node(late).generation(&ids[3]), 1);
    assert_eq!(net.node(late).generation(&ids[2]), 1);
    // An identity made after the switch is made in its suite, signs and runs
    // its chain there from its first epoch, and is counted.
    let made = net.machines.len();
    let newcomer = net.late("n:2", pin, Some(switch), 1);
    assert_eq!(newcomer, made);
    assert_eq!(net.node(newcomer).locals()[0].suite(), Suite::Two, "made in the suite of its epoch");
    net.run(5);
    let id = net.id(newcomer);
    assert!((0..net.machines.len()).all(|w| net.counts_now(w, id)), "everyone counts an identity made after the switch");
    net.restart(newcomer);
    net.run(2);
    assert_eq!(net.node(newcomer).locals()[0].suite(), Suite::Two, "it opens in its suite again");
    assert!(net.counts_now(1, id));
}

#[test]
fn a_crossing_fits_the_switch_and_moves_once() {
    let (mut net, _) = network();
    let genesis = net.node(0).genesis().unwrap();
    let switch = Switch { epoch: net.epoch() + 2, suite: Suite::Two };
    for i in 0..4 {
        net.switch_build(i, switch);
    }
    while net.epoch() < switch.epoch {
        net.run(1);
    }
    let v2 = &net.node(3).locals()[0];
    let roots = v2.roots().unwrap().clone();
    let old = Local::open(Seed::from_bytes(net.machines[3].seed), v2.inception).unwrap().with_roots(roots);
    let (to_one, ..) = crossing_record(&old, Suite::One, switch.epoch, &genesis, 1).unwrap();
    assert!(!net.node_mut(0).take_record(Kind::Crossing.number(), to_one), "to another suite than the switch's");
    let (late, ..) = crossing_record(&old, Suite::Two, switch.epoch + 1, &genesis, 1).unwrap();
    assert!(!net.node_mut(0).take_record(Kind::Crossing.number(), late), "in another epoch than the switch's");
    net.run(2);
    let (again, ..) = crossing_record(&old, Suite::Two, switch.epoch, &genesis, 1).unwrap();
    assert!(!net.node_mut(0).take_record(Kind::Crossing.number(), again), "a second crossing of a crossed identity");
    assert_eq!(net.node(0).status().identities.iter().find(|s| s.id == old.id).map(|s| s.now), Some(true));
}

/// A rotation signed by one key (kind 108, before 0.12) moves no identity.
#[test]
fn a_rotation_by_one_key_is_refused() {
    let (mut net, _) = network();
    assert!(!net.node_mut(1).take_record(Kind::Rotation.number(), vec![0; 40]));
}

/// The vectors of `kind` in spec/vectors/bridge.txt, as `key: value` maps.
fn vectors(kind: &str) -> Vec<std::collections::BTreeMap<String, String>> {
    let path = concat!(env!("CARGO_MANIFEST_DIR"), "/../../spec/vectors/bridge.txt");
    let text = std::fs::read_to_string(path).unwrap();
    let head = format!("kind: {kind}\n");
    let blocks = text.split("\n\n").filter(|b| b.contains(&head));
    blocks.map(|b| b.lines().filter_map(|l| l.split_once(": ")).map(|(k, v)| (k.to_string(), v.to_string())).collect()).collect()
}

fn unhex(s: &str) -> Vec<u8> {
    (0..s.len()).step_by(2).map(|i| u8::from_str_radix(&s[i..i + 2], 16).unwrap()).collect()
}

/// What a node makes when it crosses (the document, the new key and the
/// record) is what the spec's vectors say, bit for bit.
#[test]
fn the_engine_crosses_as_the_spec_vectors_say() {
    let vectors = vectors("crossing");
    assert_eq!(vectors.len(), 1);
    for v in vectors {
        let seed = Seed::from_bytes(unhex(&v["seed"]).try_into().unwrap());
        let (local, _) = Local::create(seed, v["created"].parse().unwrap(), v["height"].parse().unwrap()).unwrap();
        assert_eq!(local.inception.to_bytes().to_vec(), unhex(&v["document"]));
        let suite = Suite::from_number(v["suite"].parse().unwrap()).unwrap();
        let genesis = n333_wire::Identity(unhex(&v["genesis"]).try_into().unwrap());
        let (record, next, _) = crossing_record(&local, suite, v["epoch"].parse().unwrap(), &genesis, 1).unwrap();
        assert_eq!(next.public().0.to_vec(), unhex(&v["next_key"]));
        assert_eq!(n333_crypto::hash(b"", &record).to_vec(), unhex(&v["record_sha256"]));
    }
}

/// What `333-nano rotate` and `retire` make from a backup is what the spec's
/// vectors say, bit for bit.
#[test]
fn the_engine_recovers_as_the_spec_vectors_say() {
    let vectors = vectors("recovery");
    assert_eq!(vectors.len(), 3);
    for v in vectors {
        let bytes: [u8; 32] = unhex(&v["seed"]).try_into().unwrap();
        let (local, _) = Local::create(Seed::from_bytes(bytes), v["created"].parse().unwrap(), v["height"].parse().unwrap()).unwrap();
        let suite = Suite::from_number(v["suite"].parse().unwrap()).unwrap();
        let genesis = n333_wire::Identity(unhex(&v["genesis"]).try_into().unwrap());
        let k: u8 = v["generation"].parse().unwrap();
        let recovery = local.inception.recovery.unwrap();
        let order = n333_engine::Order {
            inception: &local.inception,
            recovery: &recovery,
            generation: (k > 0).then_some(k),
            suite,
            epoch: v["epoch"].parse().unwrap(),
            genesis: &genesis,
            rule: 1,
        };
        let (record, _) = n333_engine::recovery_record(&n333_crypto::Backup::from_bytes(bytes), &order).unwrap();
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
