//! Each path that decides who owns an identity, walked with one hash family
//! broken (spec/stable.md 12.6): the forger makes what the break lets it make
//! and sends it first, to a node that runs through it and to one first
//! started after the switch; the owner's records win on both.

use super::{address, crossing, document, own_address, recovery, renamed};
use crate::sim::Net;
use n333_crypto::bridge::{Roots, sign_all};
use n333_crypto::broken::{break_family, is_broken};
use n333_crypto::{BRIDGE_FAMILIES, Family, Suite, domain};
use n333_engine::{Move, Switch, crossing_record};
use n333_msg::{Crossing, bound, proofs, seal_proofs};
use n333_wire::{Identity, Kind, encode};

const NET: u32 = 64;

/// The network of [`Net::mixed`] with `broken` broken from the start (so
/// every digest it makes is one the forger can match).
fn broken_network(broken: Family) -> (Net, Identity) {
    break_family(broken);
    assert!(is_broken(broken));
    let net = Net::mixed(NET);
    let genesis = net.node(0).genesis().unwrap();
    (net, genesis)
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

/// Every machine runs a build that names a switch `ahead` epochs on.
fn switch_in(net: &mut Net, ahead: u64) -> Switch {
    let switch = Switch { epoch: net.epoch() + ahead, suite: Suite::Two };
    for i in 0..4 {
        net.switch_build(i, switch);
    }
    switch
}

/// The forger crosses the genesis (machine 0, moved from version 1) and a
/// document of version 2 (machine 2) to names of its own on the eve of the
/// switch, before their owners do; then a node started after the switch gets
/// the forgeries first. Neither takes them; both count the owners under the
/// names their own crossings made.
pub fn crossing_scene(broken: Family) {
    let (mut net, genesis) = broken_network(broken);
    let switch = switch_in(&mut net, 3);
    run_to_eve(&mut net, switch);
    let old = [net.id(0), net.id(2)];
    let forged: Vec<Vec<u8>> = [0, 2]
        .iter()
        .map(|&v| {
            let doc = net.node(v).locals()[0].inception;
            let bridges = net.node(1).pledges(&doc).unwrap().bridges;
            crossing(&doc, &bridges, Suite::Two, switch.epoch, &genesis).0
        })
        .collect();
    for f in &forged {
        assert!(!takes(&mut net, 1, Kind::Crossing, f.clone()), "a running node takes no forged crossing");
    }
    net.run(4);
    let ids = [net.id(0), net.id(2)];
    for ((v, id), was) in [0, 2].iter().zip(ids).zip(old) {
        assert_eq!(net.node(*v).locals()[0].suite(), Suite::Two, "the owner crossed");
        assert_eq!(net.node(1).ancestor(&id), Some(was), "the running node moved {was:?} to the owner's new name");
        assert!(net.counts_now(1, id), "the running node counts the owner of {id:?} under its new name");
    }
    let late = net.late("n:1", Some(switch), 3);
    for f in &forged {
        assert!(!takes(&mut net, late, Kind::Crossing, f.clone()), "a late node takes no forged crossing");
    }
    net.run(4);
    for id in ids {
        assert!(net.counts_now(late, id), "the late node counts the owner of {id:?}");
    }
}

/// The forger recovers and retires an identity (machine 2) to keys of its own
/// before the switch, and after it both under the old name and the new one;
/// the owner (machine 3's) recovers in both. Running and late nodes keep the
/// owners' keys and generations.
pub fn recovery_scene(broken: Family) {
    let (mut net, genesis) = broken_network(broken);
    let switch = switch_in(&mut net, 6);
    let victim = net.node(2).locals()[0].inception;
    let pledged = net.node(1).pledges(&victim).unwrap().recovery;
    let forge = |net: &Net, doc, generation: u8| recovery(doc, &pledged, generation, net.node(1).suite_at(net.epoch()), net.epoch(), &genesis);
    let mut forged = vec![forge(&net, &victim, 1), forge(&net, &victim, 0)];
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
    let crossed = net.node(2).locals()[0].inception;
    for doc in [&victim, &crossed] {
        forged.extend([forge(&net, doc, 1), forge(&net, doc, 2), forge(&net, doc, 0)]);
    }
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
    let late = net.late("n:1", Some(switch), 1);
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

/// A name of version 2 or 3 is half SHA-3, half BLAKE2s: a break of one
/// matches its half (shown), never the whole; a break of SHA-2 matches names
/// of version 1 (shown), the network's first name among them.
pub fn name_scene(broken: Family) {
    let (net, genesis) = broken_network(broken);
    let half = match broken {
        Family::Sha3 => Some(0..16),
        Family::Blake2s => Some(16..32),
        Family::Sha2 => None,
    };
    for victim in [net.id(2), net.id(1)] {
        if let Some(h) = half.clone() {
            let matched = document(2, net.epoch(), |id| id.0[h.clone()] == victim.0[h.clone()]).expect("the broken half is matched");
            assert_ne!(matched.id, victim, "the other half differs");
        }
        assert!(document(2, net.epoch(), |id| *id == victim).is_none(), "no document of version 2 under {victim:?}");
    }
    if broken == Family::Sha2 {
        assert!(document(1, net.epoch(), |id| *id == genesis).is_some(), "a document of version 1 under the network's name");
    }
}

/// The network's name is a constant, the first name of its genesis. A
/// document under it (a SHA-2 break makes one) gains nothing: after the
/// switch nothing it signs is taken by a running or a late node, its
/// crossings move nothing, and the genesis goes on under its own new name.
/// A record in a scheme its key is not of says nothing before the switch
/// either.
pub fn network_name_scene(broken: Family) {
    let (mut net, genesis) = broken_network(broken);
    let switch = switch_in(&mut net, 3);
    let fake = document(1, net.epoch(), |id| *id == genesis);
    assert_eq!(fake.is_some(), broken == Family::Sha2, "only a SHA-2 break makes a document under the network's name");
    for doc in [net.node(0).locals()[0].inception, net.node(2).locals()[0].inception] {
        let other = address(&doc, net.epoch(), &genesis, 2);
        assert!(!takes(&mut net, 1, Kind::Address, other), "a record in scheme 2 under a key of scheme 1 is refused");
    }
    while net.epoch() < switch.epoch + 1 {
        net.run(1);
    }
    net.run(2);
    let late = net.late("n:1", Some(switch), 1);
    if let Some(f) = &fake {
        let at = net.epoch();
        let moved = |e| crossing_record(f, &Move { suite: Suite::Two, epoch: e, generation: 0, network: &genesis, rule: 1, nonce: None }).unwrap().0;
        for w in [1, late] {
            assert!(!takes(&mut net, w, Kind::Address, own_address(f, at, &genesis)), "its own address, signed in the retired scheme");
            for e in [switch.epoch - 1, switch.epoch, at] {
                assert!(!takes(&mut net, w, Kind::Crossing, moved(e)), "a crossing of it in epoch {e}");
            }
        }
        let now = document(1, at, |id| *id == genesis).unwrap();
        assert!(!takes(&mut net, late, Kind::Address, own_address(&now, at, &genesis)), "one made after the switch");
    }
    assert_ne!(net.id(0), genesis, "the genesis went on under a name of its own");
    net.run(4);
    let g = net.id(0);
    assert!(net.counts_now(1, g) && net.counts_now(late, g), "the genesis is counted under its new name");
    assert!((0..net.machines.len()).all(|w| net.node(w).genesis() == Some(genesis)), "every node keeps the network's name");
}

/// After the window the old suite's family is broken (SHA-2, from the start
/// here) and the forger holds the old bridges' secrets themselves (stronger
/// than any break of their families): it signs a crossing of an old name to a
/// document of its own and that document's records. A node first started
/// then is not misled: it takes no crossing of a name it never watched, and
/// the forger's document is one more name, with no ancestor and counted from
/// its own attendance only. A running node keeps the crossing it took.
pub fn after_the_fall_scene() {
    let (mut net, genesis) = broken_network(Family::Sha2);
    let switch = switch_in(&mut net, 3);
    let old = net.node(2).locals()[0].inception;
    while net.epoch() < switch.epoch + 3 {
        net.run(1);
    }
    let owner = net.id(2);
    assert_eq!(net.node(1).ancestor(&owner), Some(old.identity()));
    let roots = Roots::from_secret(&net.machines[2].seed);
    let fake = renamed(&old, Suite::Two, switch.epoch);
    let body = Crossing { rule: 1, inception: old.to_bytes().to_vec(), epoch: switch.epoch, to: fake.inception.to_bytes().to_vec() };
    let mut all = proofs(sign_all(&roots, &BRIDGE_FAMILIES, 0, &bound(domain::REC_CROSS, &genesis), &body.claim()).unwrap());
    let key = crate::sim::fake_sign(fake.public(), &bound(domain::REC_CROSS_KEY, &genesis), &encode(&body));
    all.push(n333_msg::Proof { scheme: 2, public: fake.public().0.to_vec(), signature: key });
    let forged = encode(&seal_proofs(&body, &all));
    let late = net.late("n:1", Some(switch), 3);
    let at = net.epoch();
    for w in [1, late] {
        assert!(!takes(&mut net, w, Kind::Crossing, forged.clone()), "machine {w} takes no crossing after its window");
        assert!(!takes(&mut net, w, Kind::Address, address(&old, at, &genesis, 1)), "nor the old name's records");
    }
    // Its own address, signed with its own key, is checked like any other.
    takes(&mut net, late, Kind::Address, own_address(&fake, at, &genesis));
    net.run(2);
    assert!(net.node(late).status().identities.iter().any(|s| s.id == fake.id), "the forger's document is a name of its own");
    assert_ne!(fake.id, owner);
    assert_eq!(net.node(late).ancestor(&fake.id), None, "with no ancestor");
    assert_eq!(net.node(late).ancestor(&owner), None, "the late node knows new names only");
    assert!(!net.counts_now(late, fake.id), "it attended nothing");
    assert!(net.counts_now(late, owner) && net.counts_now(1, owner), "the owner is counted as before");
    assert_eq!(net.node(1).ancestor(&owner), Some(old.identity()), "the running node keeps the crossing it took");
}

/// The control: with every bridge family broken the one assumption fails, and
/// the same forgeries the scenes above show refused are taken. What refuses
/// them there is the family that stands, nothing else.
pub fn control_scene() {
    break_family(Family::Sha3);
    let (mut net, genesis) = broken_network(Family::Blake2s);
    let victim = net.node(2).locals()[0].inception;
    let pledged = net.node(1).pledges(&victim).unwrap();
    let forged = recovery(&victim, &pledged.recovery, 1, Suite::One, net.epoch(), &genesis);
    assert!(takes(&mut net, 1, Kind::Recovery, forged), "a forged recovery is taken when both bridge families fall");
    let other = net.node(3).locals()[0].inception;
    let switch = switch_in(&mut net, 3);
    run_to_eve(&mut net, switch);
    let bridges = net.node(1).pledges(&other).unwrap().bridges;
    let (forged, _) = crossing(&other, &bridges, Suite::Two, switch.epoch, &genesis);
    assert!(takes(&mut net, 1, Kind::Crossing, forged), "a forged crossing is taken when both bridge families fall");
}
