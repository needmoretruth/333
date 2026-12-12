//! A lost folder in simulation (spec/stable.md 4.3): the owner's machine and
//! its files are gone, a thief may run a copy of them, and a new machine that
//! holds nothing but the backup finds the identity's documents by watching the
//! network, moves every node of it to a key the copy lacks, and runs the same
//! names again.

#![allow(clippy::unwrap_used, clippy::expect_used, clippy::indexing_slicing, missing_docs)]

mod sim;

use n333_crypto::bridge::Roots;
use n333_crypto::{Backup, Seed, Suite};
use n333_engine::{Engine, Journal, Local, MemJournal, Move, Order, Owner, Sought, crossing_with, move_with, recovery_with};
use n333_wire::{Identity, Inception, Kind};
use sim::{Fake, Machine, Net, fake_sign};

const NET: u32 = 64;

/// The watchers 0 to 2 and the owner 3 with a second node, all joined and
/// counted; the owner's seed stands for its backup (`Local::create`).
fn network() -> (Net, [u8; 32], [Identity; 2]) {
    let mut net = Net::new(NET, 5);
    for a in ["a:1", "b:1", "c:1", "o:1"] {
        net.add(Some(a));
    }
    let seed = net.machines[3].seed;
    let first = net.node(3).locals()[0].inception;
    let (second, marks) =
        Local::create_node(Seed::from_bytes(seed), first.recovery.unwrap(), net.epoch(), 5, 77, Roots::from_random([1; 32], [2; 32]), Suite::One).unwrap();
    let ids = [first.identity(), second.id];
    net.node_mut(3).journal_mut().put(&Local::chain_key(&second.id, 0), &marks);
    net.node_mut(3).add_local(second);
    net.genesis(0);
    for i in 1..4 {
        net.join(i, 0);
    }
    net.run(4);
    (net, seed, ids)
}

/// A machine that runs no identity yet: what `333-nano restore` starts.
fn add_empty(net: &mut Net, listen: &str, switch: Option<n333_engine::Switch>) -> usize {
    let i = net.machines.len();
    let mut cfg = n333_engine::Config::new(net.net, Some(listen.to_string()), net.height);
    cfg.switch = switch;
    let engine = Engine::new(cfg.clone(), MemJournal::default(), Fake { n: i as u64 * 1_000_000 }, net.now);
    net.machines.push(Machine::new(engine, cfg, [0; 32]));
    i
}

/// What the restore writes from what the empty machine `r` found: each node
/// moved to the next generation by the backup, its new chain stored, and the
/// machine started again on them.
fn restore(net: &mut Net, r: usize, backup: &Backup, found: &[(Inception, u8)]) {
    let node = net.node(r);
    let genesis = node.genesis().unwrap();
    let epoch = net.epoch();
    let generation = found.iter().map(|(_, g)| *g).max().unwrap() + 1;
    let mut moved = Vec::new();
    for (inc, _) in found {
        let order = Order {
            inception: inc,
            recovery: &inc.recovery.unwrap(),
            generation: Some(generation),
            suite: node.suite_at(epoch),
            epoch,
            genesis: &genesis,
            rule: 1,
        };
        let (record, local) = recovery_with(backup, &order, &mut |k, d, b| Some((k.scheme().number(), fake_sign(&k.public(), d, b)))).unwrap();
        moved.push((record, local.unwrap()));
    }
    net.down(r);
    let mut journal = net.machines[r].engine.take().unwrap().into_journal();
    let cfg = net.machines[r].cfg.clone();
    let mut records = Vec::new();
    let mut locals = Vec::new();
    for (record, (local, marks)) in moved {
        let batch = local.inception.leaf_at(epoch).unwrap().batch;
        journal.put(&Local::chain_key(&local.id, batch), &marks);
        records.push(record);
        locals.push(local);
    }
    let mut engine = Engine::new(cfg, journal, Fake { n: r as u64 * 1_000_000 + net.now }, net.now);
    for (record, local) in records.into_iter().zip(locals) {
        assert!(engine.take_record(Kind::Recovery.number(), record));
        engine.add_local(local);
    }
    net.machines[r].engine = Some(engine);
    net.machines[r].up = true;
}

#[test]
fn a_machine_with_only_the_backup_runs_the_lost_names_again_and_the_copy_falls_quiet() {
    let (mut net, seed, ids) = network();
    assert!(ids.iter().all(|id| (0..3).all(|w| net.counts_now(w, *id))));
    // The owner's disk is gone; whoever kept a copy of its files runs it.
    let thief = net.add_copy(3, Some("t:1"));
    net.join(thief, 0);
    net.down(3);
    net.run(2);
    assert!((0..3).all(|w| net.counts_now(w, ids[0])), "the copy keeps the first node counted");

    let backup = Backup::from_bytes(seed);
    let sought = Sought::of(&backup);
    let r = add_empty(&mut net, "r:1", None);
    net.join(r, 1);
    net.run(1);
    let found = net.node(r).sought(&sought);
    let mut names: Vec<Identity> = found.iter().map(|(d, _)| d.identity()).collect();
    names.sort();
    let mut want = ids.to_vec();
    want.sort();
    assert_eq!(names, want, "both nodes of the identity, found by what the backup committed to");
    assert!(found.iter().all(|(d, g)| sought.owner(d) == Some(Owner::Backup) && *g == 0));
    assert!(net.node(r).locals().is_empty(), "it ran no identity while it looked");

    restore(&mut net, r, &backup, &found);
    net.run(3);
    for id in ids {
        for w in 0..3 {
            assert!(net.counts_now(w, id), "{w} counts the restored node {id}");
            assert_eq!(net.node(w).generation(&id), 1, "{w} took the move");
        }
    }
    // The owner's old machine comes back from the copy of its folder: it
    // holds the old seed, hears of the move and falls quiet, as the thief's.
    net.down(r);
    net.run(3);
    for w in 0..3 {
        assert!(!net.counts_now(w, ids[0]), "{w} counts the copy's leaves");
    }
}

#[test]
fn a_restored_identity_with_two_nodes_crosses_at_the_switch_and_restores_again_after_it() {
    let (mut net, seed, ids) = network();
    net.down(3);
    let backup = Backup::from_bytes(seed);
    let r = add_empty(&mut net, "r:1", None);
    net.join(r, 1);
    net.run(1);
    let found = net.node(r).sought(&Sought::of(&backup));
    restore(&mut net, r, &backup, &found);
    net.run(2);
    let switch = n333_engine::Switch { epoch: net.epoch() + 4, suite: Suite::Two };
    for i in 0..3 {
        net.switch_build(i, switch);
    }
    switch_restored(&mut net, r, switch);
    while net.epoch() < switch.epoch + 2 {
        net.run(1);
    }
    let now: Vec<Identity> = net.node(r).locals().iter().map(|l| l.id).collect();
    assert_eq!(now.len(), 2);
    for w in 0..3 {
        let mut from: Vec<Option<Identity>> = now.iter().map(|id| net.node(w).ancestor(id)).collect();
        from.sort();
        let mut want: Vec<Option<Identity>> = ids.iter().map(|id| Some(*id)).collect();
        want.sort();
        assert_eq!(from, want, "{w} took the crossing of both restored nodes");
        for id in &now {
            assert!(net.counts_now(w, *id), "{w} counts the crossed node {id}");
        }
    }
    // Lost again after the crossing: the backup finds the new names and moves
    // them to the generation after the one they crossed at.
    net.down(r);
    let again = add_empty(&mut net, "s:1", Some(switch));
    net.join(again, 1);
    net.run(1);
    let found = net.node(again).sought(&Sought::of(&backup));
    let mut names: Vec<Identity> = found.iter().map(|(d, _)| d.identity()).collect();
    names.sort();
    let mut want = now.clone();
    want.sort();
    assert_eq!(names, want, "the crossed names, not the ones they left");
    assert!(found.iter().all(|(_, g)| *g == 1));
    restore(&mut net, again, &backup, &found);
    net.run(3);
    for id in &now {
        for w in 0..3 {
            assert!(net.counts_now(w, *id), "{w} counts {id} restored after the crossing");
            assert_eq!(net.node(w).generation(id), 2, "{w} took the second move");
        }
    }
}

/// Machine `r` restarts on a build that names `switch`, reopening the nodes
/// its restore wrote as the node reads its identity files again.
fn switch_restored(net: &mut Net, r: usize, switch: n333_engine::Switch) {
    net.down(r);
    let old = net.machines[r].engine.take().unwrap();
    let locals: Vec<Local> = old.locals().iter().map(|l| Local::open_in(l.seed().clone(), l.inception, l.suite(), l.roots().cloned())).collect();
    net.machines[r].cfg.switch = Some(switch);
    let cfg = net.machines[r].cfg.clone();
    let mut engine = Engine::new(cfg, old.into_journal(), Fake { n: r as u64 * 1_000_000 + net.now }, net.now);
    for l in locals {
        engine.add_local(l);
    }
    net.machines[r].engine = Some(engine);
    net.machines[r].up = true;
}

/// Signs as the simulation's platform does.
fn fake(k: &n333_crypto::SecretKey, d: &[u8], b: &[u8]) -> Option<(u8, Vec<u8>)> {
    Some((k.scheme().number(), fake_sign(&k.public(), d, b)))
}

/// Watchers 0 to 2 and an owner 3 whose document is of version 1, made from
/// `backup` as builds before 0.12 made it, all joined and counted.
fn v1_network(backup: &Backup) -> Net {
    let mut net = Net::new(NET, 5);
    for a in ["a:1", "b:1", "c:1"] {
        net.add(Some(a));
    }
    net.v1_machine_of(Some("o:1"), Some(backup));
    net.genesis(0);
    for i in 1..4 {
        net.join(i, 0);
    }
    net.run(4);
    net
}

/// The move of version 1 document `old` by `backup`, made on machine `at`
/// now: the record and the new local half with its checkpoints.
fn backup_move(net: &Net, at: usize, backup: &Backup, old: &Inception) -> (Vec<u8>, Local, Vec<u8>) {
    let node = net.node(at);
    let genesis = node.genesis().unwrap();
    let to = Move { suite: node.suite_at(net.epoch()), epoch: net.epoch(), generation: 1, network: &genesis, rule: 1, nonce: None };
    move_with(&backup.recovery(), backup, old, &to, &mut fake).unwrap()
}

#[test]
fn a_version_one_identity_restored_moves_to_a_new_name_and_the_copy_falls_quiet() {
    let backup = Backup::from_bytes([21; 32]);
    let mut net = v1_network(&backup);
    let v = net.node(3).locals()[0].inception;
    assert!((0..3).all(|w| net.counts_now(w, v.identity())));
    let thief = net.add_copy(3, Some("t:1"));
    net.join(thief, 0);
    net.down(3);
    net.run(2);
    assert!((0..3).all(|w| net.counts_now(w, v.identity())), "the copy keeps it counted");
    let before: Vec<u32> = (0..3).map(|w| present(&net, w, v.identity())).collect();

    let r = add_empty(&mut net, "r:1", None);
    net.join(r, 1);
    net.run(1);
    let sought = Sought::of(&backup);
    let found = net.node(r).sought(&sought);
    assert_eq!(found, vec![(v, 0)]);
    assert_eq!(sought.owner(&v), Some(Owner::VersionOne));
    let (record, next, marks) = backup_move(&net, r, &backup, &v);
    assert!(next.inception.recovery == Some(sought.bridges) && next.inception.generation() == 1);
    net.node_mut(r).journal_mut().put(&Local::chain_key(&next.id, 0), &marks);
    assert!(net.node_mut(r).take_record(Kind::Crossing.number(), record));
    let next_id = next.id;
    net.node_mut(r).add_local(next);
    let next = net.node(r).locals()[0].inception.identity();
    assert_eq!(next, next_id);
    net.run(3);
    for (w, &was) in before.iter().enumerate() {
        assert_eq!(net.node(w).ancestor(&next), Some(v.identity()), "{w} took the move");
        assert!(net.counts_now(w, next), "{w} counts the new name");
        assert_eq!(net.node(w).generation(&next), 1);
        assert!(present(&net, w, next) > was, "{w} carried the old name's epochs over");
        assert!(!net.counts_now(w, v.identity()), "{w} counts the copy");
    }
    // The copy alone: neither name counts.
    net.down(r);
    net.run(3);
    for w in 0..3 {
        assert!(!net.counts_now(w, v.identity()) && !net.counts_now(w, next), "{w} counts the copy alone");
    }
}

#[test]
fn a_move_by_the_backup_wins_over_one_by_the_copys_node_key() {
    let backup = Backup::from_bytes([22; 32]);
    let mut net = v1_network(&backup);
    let l = &net.node(3).locals()[0];
    let local = Local::open_in(l.seed().clone(), l.inception, l.suite(), l.roots().cloned());
    let genesis = net.node(3).genesis().unwrap();
    let to = Move { suite: Suite::One, epoch: net.epoch(), generation: 0, network: &genesis, rule: 1, nonce: None };
    let (forged, by_key, _) = crossing_with(&local, &to, &mut fake).unwrap();
    for w in 0..3 {
        assert!(net.node_mut(w).take_record(Kind::Crossing.number(), forged.clone()), "{w} takes a move by the node key");
    }
    net.run(1);
    assert!((0..3).all(|w| net.node(w).ancestor(&by_key.id) == Some(local.id)));
    let (record, next, _) = backup_move(&net, 0, &backup, &local.inception);
    for w in 0..3 {
        assert!(net.node_mut(w).take_record(Kind::Crossing.number(), record.clone()), "{w} takes the backup's move");
        assert_eq!(net.node(w).ancestor(&next.id), Some(local.id));
        assert_eq!(net.node(w).ancestor(&by_key.id), None, "{w} still holds the key's move");
        assert!(present(&net, w, next.id) > 0, "{w} carried what it saw over to the backup's name");
        assert!(net.node(w).status().identities.iter().all(|s| s.id != by_key.id), "{w} still watches the key's name");
        assert!(!net.node_mut(w).take_record(Kind::Crossing.number(), forged.clone()), "{w} takes the key's move again");
    }
}

/// How many epochs machine `w` counts `id` present in.
fn present(net: &Net, w: usize, id: Identity) -> u32 {
    net.node(w).status().identities.iter().find(|s| s.id == id).map_or(0, |s| s.present)
}
