//! Each path that decides who owns an identity, walked with one hash family
//! broken (spec/stable.md 12.6): the forger makes what the break lets it make
//! and sends it first, to a node that runs through it and to one first
//! started after the switch; the owner's records win on both.

use super::{address, crossing, document, recovery};
use crate::sim::Net;
use n333_crypto::broken::{break_family, is_broken};
use n333_crypto::{Family, Suite};
use n333_engine::Switch;
use n333_wire::{Identity, Kind};

const NET: u32 = 64;

/// The network of [`Net::pinned`] with `broken` broken from the start (so
/// every digest it makes is one the forger can match).
fn broken_network(broken: Family) -> (Net, n333_engine::Pin, Identity) {
    break_family(broken);
    assert!(is_broken(broken));
    let (net, pin) = Net::pinned(NET);
    let genesis = net.node(0).genesis().unwrap();
    (net, pin, genesis)
}

/// Whether node `at` took `record` of `kind` (stored it as true).
fn takes(net: &mut Net, at: usize, kind: Kind, record: Vec<u8>) -> bool {
    net.node_mut(at).take_record(kind.number(), record)
}

/// Runs until the epoch before `switch`'s (a crossing for the switch's epoch
/// is taken from then on).
fn run_to_eve(net: &mut Net, switch: Switch) {
    while net.epoch() + 1 < switch.epoch {
        net.run(1);
    }
}

/// The forger crosses the pinned genesis (machine 0) and a document of version
/// 2 (machine 2) to keys of its own on the eve of the switch, before their
/// owners do; then a node started after the switch gets the forgeries first.
/// Neither takes them; both count the owners under their crossed keys.
pub fn crossing_scene(broken: Family) {
    let (mut net, pin, genesis) = broken_network(broken);
    let switch = Switch { epoch: net.epoch() + 3, suite: Suite::Two };
    for i in 0..4 {
        net.switch_build(i, switch);
    }
    run_to_eve(&mut net, switch);
    let forged: Vec<Vec<u8>> = [0, 2]
        .iter()
        .map(|&v| {
            let doc = net.node(v).locals()[0].inception;
            let bridges = net.node(1).pledges(&doc).unwrap().bridges;
            crossing(&doc, &bridges, Suite::Two, switch.epoch, &genesis)
        })
        .collect();
    for f in &forged {
        assert!(!takes(&mut net, 1, Kind::Crossing, f.clone()), "a running node takes no forged crossing");
    }
    net.run(4);
    let ids = [net.id(0), net.id(2)];
    for (v, id) in [0, 2].iter().zip(ids) {
        assert_eq!(net.node(*v).locals()[0].suite(), Suite::Two, "the owner crossed");
        assert!(net.counts_now(1, id), "the running node counts the owner of {id:?} on its crossed key");
    }
    let late = net.late("n:1", pin, Some(switch), 3);
    for f in &forged {
        assert!(!takes(&mut net, late, Kind::Crossing, f.clone()), "a late node takes no forged crossing");
    }
    net.run(4);
    for id in ids {
        assert!(net.counts_now(late, id), "the late node counts the owner of {id:?}");
    }
}

/// The forger recovers and retires an identity (machine 2) to keys of its own
/// before the switch and after it; the owner (machine 3's) recovers in both.
/// Running and late nodes keep the owners' keys and generations.
pub fn recovery_scene(broken: Family) {
    let (mut net, pin, genesis) = broken_network(broken);
    let switch = Switch { epoch: net.epoch() + 6, suite: Suite::Two };
    for i in 0..4 {
        net.switch_build(i, switch);
    }
    let victim = net.node(2).locals()[0].inception;
    let pledged = net.node(1).pledges(&victim).unwrap().recovery;
    let forge = |net: &Net, generation: u8| recovery(&victim, &pledged, generation, net.node(1).suite_at(net.epoch()), net.epoch(), &genesis);
    let mut forged = vec![forge(&net, 1), forge(&net, 0)];
    for f in &forged {
        assert!(!takes(&mut net, 1, Kind::Recovery, f.clone()), "before the switch a running node takes no forged recovery");
    }
    let first = net.machines[3].seed;
    let (record, local) = net.turn_record(3, first, false);
    let (local, marks) = local.unwrap();
    net.rotate(3, record, local, marks);
    net.run(2);
    assert_eq!((net.node(1).generation(&victim.identity()), net.node(1).status().retired), (0, 0));
    assert!(net.counts_now(1, victim.identity()) && net.counts_now(1, net.id(3)));
    while net.epoch() < switch.epoch + 1 {
        net.run(1);
    }
    forged.extend([forge(&net, 1), forge(&net, 2), forge(&net, 0)]);
    for f in &forged[2..] {
        assert!(!takes(&mut net, 1, Kind::Recovery, f.clone()), "after the switch a running node takes no forged recovery");
    }
    let (record, local) = net.turn_record(2, net.machines[2].seed, false);
    let (local, marks) = local.unwrap();
    net.rotate(2, record, local, marks);
    net.run(3);
    for (m, generation) in [(2, 1), (3, 1)] {
        assert_eq!(net.node(1).generation(&net.id(m)), generation);
        assert!(net.counts_now(1, net.id(m)), "the owner of machine {m}'s identity is counted after its recoveries");
    }
    let late = net.late("n:1", pin, Some(switch), 1);
    for f in &forged {
        assert!(!takes(&mut net, late, Kind::Recovery, f.clone()), "a late node takes no forged recovery");
    }
    net.run(4);
    for m in [2, 3] {
        assert_eq!(net.node(late).generation(&net.id(m)), 1, "machine {m} at the late node");
        assert!(net.counts_now(late, net.id(m)), "the late node counts machine {m}'s owner");
    }
    assert_eq!(net.node(late).status().retired, 0);
}

/// A name of version 2 is half SHA-3, half BLAKE2s: a break of one matches its
/// half (shown), never the whole; a break of SHA-2 matches names of version 1
/// (shown), which only the pinned genesis has.
pub fn name_scene(broken: Family) {
    let (net, _, _) = broken_network(broken);
    let victim = net.id(2);
    let half = match broken {
        Family::Sha3 => Some(0..16),
        Family::Blake2s => Some(16..32),
        Family::Sha2 => None,
    };
    if let Some(h) = half {
        let matched = document(2, net.epoch(), |id| id.0[h.clone()] == victim.0[h.clone()]).expect("the broken half is matched");
        assert_ne!(matched.id, victim, "the other half differs");
    }
    assert!(document(2, net.epoch(), |id| *id == victim).is_none(), "no document of version 2 under the victim's name");
    if broken == Family::Sha2 {
        assert!(document(1, net.epoch(), |id| *id == net.id(0)).is_some(), "a document of version 1 under the genesis's name");
    }
}

/// The genesis: a forged document of version 1 under its name (a SHA-2 break
/// makes one) is refused by running and late nodes, which keep the pinned
/// one; after the switch a record the forger signs in the retired scheme
/// under the genuine document is refused (before it, a SHA-2 break forges
/// one: shown).
pub fn genesis_scene(broken: Family) {
    let (mut net, pin, genesis) = broken_network(broken);
    let switch = Switch { epoch: net.epoch() + 3, suite: Suite::Two };
    for i in 0..4 {
        net.switch_build(i, switch);
    }
    let fake = document(1, net.epoch(), |id| *id == genesis);
    assert_eq!(fake.is_some(), broken == Family::Sha2, "only a SHA-2 break forges a document of version 1 under the genesis's name");
    let forged_doc = fake.map(|l| address(&l.inception, net.epoch(), &genesis, 1));
    if let Some(a) = &forged_doc {
        assert!(!takes(&mut net, 1, Kind::Address, a.clone()), "the running node keeps the pinned document");
    }
    let genuine = net.node(0).locals()[0].inception;
    // A record in a scheme its key is not of says nothing, even where that
    // scheme's family is broken: before the switch every key is of scheme 1.
    for doc in [genuine, net.node(2).locals()[0].inception] {
        let other = address(&doc, net.epoch(), &genesis, 2);
        assert!(!takes(&mut net, 1, Kind::Address, other), "a record in scheme 2 under a key of scheme 1 is refused");
    }
    let before = address(&genuine, net.epoch(), &genesis, 1);
    assert_eq!(takes(&mut net, 1, Kind::Address, before), broken == Family::Sha2, "before the switch only a SHA-2 break forges the genesis's records");
    while net.epoch() < switch.epoch + 1 {
        net.run(1);
    }
    net.run(2);
    let after = address(&genuine, net.epoch(), &genesis, 1);
    assert!(!takes(&mut net, 1, Kind::Address, after.clone()), "after the switch the retired scheme signs nothing");
    let late = net.late("n:1", pin, Some(switch), 1);
    assert!(!takes(&mut net, late, Kind::Address, after), "nor for a late node");
    if let Some(a) = forged_doc {
        assert!(!takes(&mut net, late, Kind::Address, a), "a late node keeps the pinned document");
    }
    net.run(4);
    assert!(net.counts_now(1, genesis) && net.counts_now(late, genesis), "the genesis is counted on its crossed key");
    assert_eq!(net.node(late).genesis(), Some(genesis));
}

/// The control: with every bridge family broken the one assumption fails, and
/// the same forgeries the scenes above show refused are taken. What refuses
/// them there is the family that stands, nothing else.
pub fn control_scene() {
    break_family(Family::Sha3);
    let (mut net, _, genesis) = broken_network(Family::Blake2s);
    let victim = net.node(2).locals()[0].inception;
    let pledged = net.node(1).pledges(&victim).unwrap();
    let forged = recovery(&victim, &pledged.recovery, 1, Suite::One, net.epoch(), &genesis);
    assert!(takes(&mut net, 1, Kind::Recovery, forged), "a forged recovery is taken when both bridge families fall");
    let other = net.node(3).locals()[0].inception;
    let switch = Switch { epoch: net.epoch() + 3, suite: Suite::Two };
    for i in 0..4 {
        net.switch_build(i, switch);
    }
    run_to_eve(&mut net, switch);
    let bridges = net.node(1).pledges(&other).unwrap().bridges;
    let forged = crossing(&other, &bridges, Suite::Two, switch.epoch, &genesis);
    assert!(takes(&mut net, 1, Kind::Crossing, forged), "a forged crossing is taken when both bridge families fall");
}
