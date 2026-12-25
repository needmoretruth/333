//! Leaving SHA-2 without stopping the network (spec/stable.md 12): a genesis
//! of document version 1 moves itself to a document with bridges under a new
//! name, the builds that name the switch come one machine at a time, and on
//! the switch day every identity crosses with all its bridges to a suite
//! nothing committed to in advance (SHA-3 chains, SLH-DSA-SHAKE) under a new
//! name made in that suite's families. Every running node moves what it held
//! of the old name to the new one, so each stays a believer. A recovery
//! before the switch and one after it move an identity on, and a node first
//! started after the switch knows only the new names.

#![allow(clippy::unwrap_used, clippy::expect_used, clippy::indexing_slicing, missing_docs)]

mod sim;

use n333_crypto::{Seed, Suite};
use n333_engine::{Event, Local, Move, Switch, crossing_record};
use n333_wire::{Identity, Kind};
use sim::Net;

const NET: u32 = 64;

pub fn network() -> Net {
    Net::mixed(NET)
}

/// Whether every machine that is up counts every one of `ids` now.
fn all_count(net: &Net, ids: &[Identity]) -> bool {
    (0..net.machines.len()).filter(|m| net.machines[*m].up).all(|w| ids.iter().all(|id| net.counts_now(w, *id)))
}

/// Whether machine `w` still lists `id`.
fn lists(net: &Net, w: usize, id: Identity) -> bool {
    net.node(w).status().identities.iter().any(|s| s.id == id)
}

/// The build that names `switch` reaches the machines one by one; the
/// genesis moves its document of version 1 to one with bridges as soon as it
/// runs it, and every node takes the move, machine 3 only epochs later (down
/// meanwhile, as a build that knows no moves is to them). The network keeps
/// counting. Returns the names before the switch.
fn roll_out(net: &mut Net, switch: Switch) -> Vec<Identity> {
    let ids: Vec<_> = (0..4).map(|i| net.id(i)).collect();
    assert!(all_count(net, &ids), "all counted before");
    net.down(3);
    for i in 0..3 {
        net.switch_build(i, switch);
        net.run(1);
        let now: Vec<_> = (0..3).map(|i| net.id(i)).collect();
        assert!(all_count(net, &now), "all counted while machine {i} took the new build");
    }
    net.run(1);
    net.switch_build(3, switch);
    net.run(2);
    let now: Vec<_> = (0..4).map(|i| net.id(i)).collect();
    assert!(all_count(net, &now), "all counted once machine 3 took the new build late");
    let g = net.node(0).locals()[0].inception;
    assert_eq!((g.version(), g.suite()), (3, Some(Suite::One)));
    assert_eq!(g.ancestor(), Some(ids[0]));
    for w in 0..4 {
        assert_eq!(net.node(w).genesis(), Some(ids[0]), "the network's name stays the first name");
        assert_eq!(net.node(w).ancestor(&g.identity()), Some(ids[0]), "machine {w} moved the genesis");
        assert!(!lists(net, w, ids[0]), "machine {w} let the old name go");
    }
    // The old name's last address records, still going around, do not bring it back.
    let old = Local::open(Seed::from_bytes(net.machines[0].seed), net.machines[0].first.unwrap()).unwrap();
    let record = net.address_now(&old, ids[0]);
    net.node_mut(1).take_record(Kind::Address.number(), record);
    net.run(1);
    assert!(!lists(net, 1, ids[0]), "a let-go name stays gone");
    (0..4).map(|i| net.id(i)).collect()
}

/// Every machine went on under a new name in suite 2 that names its old one,
/// and every machine moved every crossing.
fn all_crossed(net: &Net, ids: &[Identity]) {
    for (i, old) in ids.iter().enumerate() {
        let l = &net.node(i).locals()[0];
        assert_eq!(l.suite(), Suite::Two, "machine {i} runs suite 2");
        assert_ne!(l.id, *old, "machine {i} goes on under a new name");
        assert_eq!(l.inception.ancestor(), Some(*old));
        let to = l.id;
        assert!(net.machines[i].events.iter().any(|e| matches!(e, Event::Crossed { identity, to: t, suite: 2 } if identity == old && *t == to)));
        for w in 0..4 {
            assert_eq!(net.node(w).ancestor(&to), Some(*old), "machine {w} took machine {i}'s crossing");
            assert!(!lists(net, w, *old), "machine {w} let machine {i}'s old name go");
        }
    }
}

#[test]
fn every_identity_crosses_at_the_switch_under_a_new_name_and_stays_a_believer() {
    let mut net = network();
    let switch = Switch { epoch: net.epoch() + 10, suite: Suite::Two };
    let ids = roll_out(&mut net, switch);
    let first_name = net.node(0).ancestor(&ids[0]).expect("the genesis moved from its first name");
    // Machine 3 recovers before the switch: it crosses with the bridges its
    // recovery named, at the generation it moved to.
    let first = net.machines[3].seed;
    let (record, local) = net.turn_record(3, first, false);
    let (local, marks) = local.unwrap();
    net.rotate(3, record, local, marks);
    net.run(2);
    assert!(all_count(&net, &ids), "all counted after a recovery");
    while net.epoch() + 1 < switch.epoch {
        net.run(1);
    }
    let before: Vec<_> = (0..4).map(|of| net.attendance((of + 1) % 4, of).unwrap().0).collect();
    net.run(5);
    let crossed: Vec<_> = (0..4).map(|i| net.id(i)).collect();
    all_crossed(&net, &ids);
    for (i, (old, new)) in ids.iter().zip(&crossed).enumerate() {
        assert_eq!(net.node(i).ancestor(new), Some(*old), "machine {i} keeps its own crossing for dials to its old name");
    }
    assert_eq!(net.node(0).ancestor(&ids[0]), Some(first_name), "the genesis's machine keeps its move too, for dials to its first name");
    assert_eq!(net.node(3).generation(&crossed[3]), 1, "the crossed document keeps the generation");
    assert!(all_count(&net, &crossed), "all counted after the switch");
    for (of, then) in before.iter().enumerate() {
        let after = net.attendance((of + 1) % 4, of).unwrap().0;
        assert!(after >= then + 3, "{of} kept being counted across the switch: {then} then {after}");
    }
    // A restart opens the identity under its new name again.
    net.restart(1);
    net.restart(3);
    net.run(2);
    assert_eq!((net.node(1).locals()[0].suite(), net.id(1)), (Suite::Two, crossed[1]));
    assert_eq!((net.node(3).locals()[0].suite(), net.id(3)), (Suite::Two, crossed[3]));
    assert!(all_count(&net, &crossed), "all counted after a restart on the new suite");
    assert_eq!(other_names(&net), [0; 4], "every dial met the name it dialled, through the moves and the crossings");
    after_the_switch(&mut net, switch, &ids, &crossed);
}

/// The connections each of the first four machines dropped because the node
/// it dialled showed another name than the one dialled.
fn other_names(net: &Net) -> Vec<usize> {
    let other = |e: &&Event| matches!(e, Event::Dropped { reason } if reason.contains("new name") || reason.contains("not the identity"));
    (0..4).map(|i| net.machines[i].events.iter().filter(other).count()).collect()
}

/// A recovery after the switch, a node first started after it, and an
/// identity made after it.
fn after_the_switch(net: &mut Net, switch: Switch, ids: &[Identity], crossed: &[Identity]) {
    // A recovery after the switch moves machine 2 to generation 1 in suite 2.
    let first = net.machines[2].seed;
    let (record, local) = net.turn_record(2, first, false);
    let (local, marks) = local.unwrap();
    assert_eq!(local.suite(), Suite::Two);
    net.rotate(2, record, local, marks);
    net.run(3);
    assert!(all_count(net, crossed), "all counted after a recovery on the new suite");
    net.restart(2);
    net.run(2);
    assert_eq!(net.id(2), crossed[2], "the recovered identity reopens under its new name");
    // A node first started after all of it knows the new names only and
    // counts every identity.
    let late = net.late("n:1", Some(switch), 1);
    net.run(4);
    assert!(crossed.iter().all(|id| net.counts_now(late, *id)), "the late node counts everyone");
    assert!(crossed.iter().all(|id| net.node(late).ancestor(id).is_none()), "it holds no old name");
    assert!(ids.iter().all(|id| !lists(net, late, *id)));
    assert_eq!(net.node(late).generation(&crossed[3]), 1);
    assert_eq!(net.node(late).generation(&crossed[2]), 1);
    // An identity made after the switch is made in its suite, signs and runs
    // its chain there from its first epoch, and is counted.
    let made = net.machines.len();
    let newcomer = net.late("n:2", Some(switch), 1);
    assert_eq!(newcomer, made);
    let doc = net.node(newcomer).locals()[0].inception;
    assert_eq!((doc.version(), doc.suite(), doc.ancestor()), (3, Some(Suite::Two), None), "made in the suite of its epoch");
    net.run(5);
    let id = net.id(newcomer);
    assert!((0..net.machines.len()).all(|w| net.counts_now(w, id)), "everyone counts an identity made after the switch");
    net.restart(newcomer);
    net.run(2);
    assert_eq!(net.node(newcomer).locals()[0].suite(), Suite::Two, "it opens in its suite again");
    assert!(net.counts_now(1, id));
}

#[test]
fn a_crossing_fits_the_switch_and_its_window_and_moves_once() {
    let mut net = network();
    let genesis = net.node(0).genesis().unwrap();
    let switch = Switch { epoch: net.epoch() + 2, suite: Suite::Two };
    for i in 0..4 {
        net.switch_build(i, switch);
    }
    let v2 = &net.node(3).locals()[0];
    let roots = v2.roots().unwrap().clone();
    let old = Local::open(Seed::from_bytes(net.machines[3].seed), v2.inception).unwrap().with_roots(roots);
    while net.epoch() + 1 < switch.epoch {
        net.run(1);
    }
    let to = |suite, epoch| Move { suite, epoch, generation: 0, network: &genesis, rule: 1, nonce: None };
    let (to_one, ..) = crossing_record(&old, &to(Suite::One, switch.epoch)).unwrap();
    assert!(!net.node_mut(0).take_record(Kind::Crossing.number(), to_one), "to another suite than the switch's");
    let (late, ..) = crossing_record(&old, &to(Suite::Two, switch.epoch + 1)).unwrap();
    assert!(!net.node_mut(0).take_record(Kind::Crossing.number(), late), "in another epoch than the switch's");
    let (wrong, ..) = crossing_record(&old, &Move { generation: 1, ..to(Suite::Two, switch.epoch) }).unwrap();
    assert!(!net.node_mut(0).take_record(Kind::Crossing.number(), wrong), "at another key generation");
    net.run(2);
    let (again, next, _) = crossing_record(&old, &to(Suite::Two, switch.epoch)).unwrap();
    assert!(!net.node_mut(0).take_record(Kind::Crossing.number(), again.clone()), "a second crossing of a crossed identity");
    assert_eq!(net.node(0).status().identities.iter().find(|s| s.id == next.id).map(|s| s.now), Some(true));
    // After its window a node that did not take it holds the old name only:
    // the crossing moves nothing there any more.
    net.run(2);
    let late = net.late("n:1", Some(switch), 1);
    assert!(!net.node_mut(late).take_record(Kind::Crossing.number(), again), "out of its window");
}

/// A rotation signed by one key (kind 108, before 0.12) moves no identity.
#[test]
fn a_rotation_by_one_key_is_refused() {
    let mut net = network();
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
        let to = Move { suite, epoch: v["epoch"].parse().unwrap(), generation: 0, network: &genesis, rule: 1, nonce: None };
        let (record, next, _) = crossing_record(&local, &to).unwrap();
        assert_eq!(next.public().0.to_vec(), unhex(&v["next_key"]));
        assert_eq!(next.inception.to_bytes().to_vec(), unhex(&v["new_document"]));
        assert_eq!(next.id.0.to_vec(), unhex(&v["new_identity"]));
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

/// What `333-nano move` makes of a found nonce is what the spec's vectors say,
/// bit for bit.
#[test]
fn the_engine_renames_as_the_spec_vectors_say() {
    let vectors = vectors("rename");
    assert_eq!(vectors.len(), 1);
    for v in vectors {
        let bytes: [u8; 32] = unhex(&v["seed"]).try_into().unwrap();
        let (local, _) = Local::create(Seed::from_bytes(bytes), v["created"].parse().unwrap(), v["height"].parse().unwrap()).unwrap();
        let (next, _) = local.unnamed_rename(v["epoch"].parse().unwrap(), 0, v["node"].parse().unwrap()).unwrap().named(None).unwrap();
        assert_eq!(next.inception.to_bytes().to_vec(), unhex(&v["new_document"]));
        let to = n333_engine::Rename { old: &local.inception, network: &n333_wire::Identity(unhex(&v["genesis"]).try_into().unwrap()), rule: 1 };
        let record = n333_engine::rename_record(&n333_crypto::Backup::from_bytes(bytes), &to, &next.inception).unwrap();
        assert_eq!(record.len().to_string(), v["record_len"]);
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

/// A new document's chain is another than the old one's: the first values of
/// that one are known to everybody, so with the same chain anybody could pray for
/// the new name.
#[test]
fn a_document_that_keeps_its_key_begins_another_chain() {
    let old = Local::create_v1(Seed::from_bytes([7; 32]), 3, 8).expect("an identity of version 1").0;
    let next = old.upgraded(5, None).expect("its next document").0;
    assert_eq!(old.inception.key, next.inception.key, "the key goes over");
    assert_ne!(old.inception.anchor, next.inception.anchor);
    // Made again on every machine that holds the seed, the same one.
    assert_eq!(old.upgraded(5, None).map(|(l, _)| l.id), Some(next.id));
}
