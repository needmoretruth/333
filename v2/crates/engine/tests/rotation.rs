//! A leaked seed in simulation: a thief runs a copy of the owner's seed, the
//! owner moves the identity with its backup and then retires it
//! (spec/stable.md 7.5 and 12.5).

#![allow(clippy::unwrap_used, clippy::expect_used, clippy::indexing_slicing, missing_docs)]

mod sim;

use n333_crypto::{Backup, Suite};
use n333_engine::{Engine, Journal, Local, Log, MemJournal, Order, recovery_with};
use n333_msg::{Address, open_signed};
use n333_wire::{Identity, Kind};
use sim::{Fake, Net, fake_sign};

const NET: u32 = 64;

/// The watchers 0 to 2, the owner 3, all joined and counted.
fn network() -> (Net, [u8; 32]) {
    let mut net = Net::new(NET, 5);
    for a in ["a:1", "b:1", "c:1", "o:1"] {
        net.add(Some(a));
    }
    net.genesis(0);
    for i in 1..4 {
        net.join(i, 0);
    }
    net.run(4);
    let first = net.machines[3].seed;
    (net, first)
}

fn rotated(net: &Net, at: usize, id: Identity) -> Option<u64> {
    net.node(at).status().identities.iter().find(|s| s.id == id).and_then(|s| s.rotated)
}

/// Node `w`'s logs after the retirement: the retirement outranks the recovery,
/// which is let go; the retired identity's address and document go with it, its
/// sample key stays as a value.
fn keeps_what_it_uses(net: &mut Net, w: usize) {
    let watched: Vec<Identity> = net.node(w).watch().iter().map(|e| e.id).collect();
    let j = net.node_mut(w).journal_mut();
    assert_eq!(j.positions(Log::Rotation).len(), 1, "{w} keeps the retirement only");
    let owners: Vec<Identity> =
        j.positions(Log::Address).into_iter().map(|at| open_signed::<Address>(&j.read(Log::Address, at).unwrap()).unwrap().body.identity().unwrap()).collect();
    assert!(owners.iter().all(|o| watched.contains(o)) && owners.len() == watched.len(), "{w} holds one address per watched identity");
    assert_eq!(j.get("retired").map(|v| v.len()), Some(40), "{w} wrote the retired identity's sample key");
}

#[test]
fn a_recovery_shuts_the_thief_out_and_a_retirement_ends_the_identity() {
    let (mut net, first) = network();
    let id = net.id(3);
    assert!((0..3).all(|w| net.counts_now(w, id)));
    // The thief copied the owner's files and runs them; the owner's computer is off.
    let thief = net.add_copy(3, Some("t:1"));
    net.join(thief, 0);
    net.down(3);
    net.run(3);
    assert!((0..3).all(|w| net.counts_now(w, id)), "the thief's leaves keep it counted");

    let (record, local) = net.turn_record(3, first, false);
    let (local, marks) = local.unwrap();
    let epoch = net.epoch();
    net.rotate(3, record, local, marks);
    net.run(2);
    for w in 0..3 {
        assert_eq!(rotated(&net, w, id), Some(epoch), "{w} took the recovery");
        assert!(net.counts_now(w, id), "{w} counts the owner's new chain");
    }
    assert_eq!(rotated(&net, thief, id), Some(epoch), "the thief's node took it too");

    net.down(3);
    net.run(3);
    for w in 0..3 {
        assert!(!net.counts_now(w, id), "{w} still counts the thief's leaves");
    }
    net.restart(3);
    net.run(2);
    assert!((0..3).all(|w| net.counts_now(w, id)), "the owner back on its rotated seed");

    // A node that joins after the rotation hears the rotation and the address
    // in one reconciliation, in either order.
    let late = net.add(Some("n:1"));
    net.join(late, 1);
    net.run(3);
    assert_eq!(rotated(&net, late, id), Some(epoch));
    assert!(net.counts_now(late, id));

    let (retire, _) = net.turn_record(3, first, true);
    assert!(net.node_mut(3).take_record(Kind::Recovery.number(), retire));
    net.run(2);
    for w in [0, 1, 2, late, thief] {
        assert!(net.node(w).watch().find(&id).is_none(), "{w} still watches it");
        assert_eq!(net.node(w).status().retired, 1, "{w}");
    }
    net.run(1);
    for w in [0, 1, 2, late, thief] {
        keeps_what_it_uses(&mut net, w);
    }
    net.restart(1);
    net.run(1);
    assert!(net.node(1).watch().find(&id).is_none(), "retired after a restart too");
    assert_eq!(net.node_mut(1).journal_mut().positions(Log::Rotation).len(), 1);
}

/// An identity made from a backup: the node's seed (all a thief copies) makes
/// none of the recovery bridges its document commits to.
#[test]
fn the_seed_alone_cannot_move_a_backed_identity_away() {
    let (mut net, _) = network();
    let backup = Backup::from_bytes([0x5b; 32]);
    let (local, marks) = Local::create_from(&backup, net.epoch(), 5, Suite::One).unwrap();
    let i = net.add(Some("k:1"));
    let mut engine = Engine::new(net.machines[i].cfg.clone(), MemJournal::default(), Fake { n: 99 }, net.now);
    engine.journal_mut().put(&Local::chain_key(&local.id, 0), &marks);
    let (inc, seed) = (local.inception, *local.seed().as_bytes());
    engine.add_local(local);
    net.machines[i].engine = Some(engine);
    net.join(i, 0);
    net.run(3);
    let genesis = net.node(0).genesis().unwrap();
    let recovery = inc.recovery.unwrap();
    let epoch = net.epoch();
    let order = |generation| Order { inception: &inc, recovery: &recovery, generation, suite: Suite::One, epoch, genesis: &genesis, rule: 1 };
    let fake = &mut |k: &n333_crypto::SecretKey, d: &[u8], b: &[u8]| Some((k.scheme().number(), fake_sign(&k.public(), d, b)));
    assert!(recovery_with(&Backup::from_bytes(seed), &order(None), fake).is_none(), "the seed's recovery bridges are not the document's");
    // The thief signs with the bridges its seed makes, against the document's commitments.
    let theirs = n333_crypto::bridge::Roots::recovery(&seed).commitments();
    let forged = recovery_with(&Backup::from_bytes(seed), &Order { recovery: &theirs, ..order(None) }, fake).unwrap().0;
    assert!(!net.node_mut(1).take_record(Kind::Recovery.number(), forged));
    assert_eq!(net.node(1).status().retired, 0);
    // The backup retires it.
    let (record, _) = recovery_with(&backup, &order(None), fake).unwrap();
    assert!(net.node_mut(1).take_record(Kind::Recovery.number(), record));
    assert_eq!(net.node(1).status().retired, 1);
}
