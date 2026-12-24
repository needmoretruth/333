//! A node whose checkpoints are gone or broken makes its chain again from its
//! seed (spec/stable.md 9): the same bytes, so the same values, in every kind of
//! chain a node runs; it goes on praying in the same epoch; and a seed that
//! does not make the chain the network knows reveals nothing.

#![allow(clippy::unwrap_used, clippy::expect_used, clippy::indexing_slicing, missing_docs)]

mod sim;

use n333_crypto::{Backup, Seed, Suite};
use n333_engine::{Event, Journal, Local};
use n333_wire::Identity;
use sim::Net;

const NET: u32 = 64;

/// Whether machine `at` counted `id` in `epoch`.
fn counted(net: &Net, at: usize, id: &Identity, epoch: u64) -> bool {
    let w = net.node(at).watch();
    w.find(id).is_some_and(|(_, e)| e.present.get(w.base(), epoch))
}

#[test]
fn a_chain_made_again_is_the_same_bytes_in_every_kind_of_chain() {
    let (backup, epoch) = (Backup::from_bytes([7; 32]), 28_125_000);
    let same = |what: &str, l: &Local, batch: u32, marks: &[u8]| {
        let (anchor, again) = l.build_batch(batch).unwrap();
        assert_eq!(again.to_bytes(), marks, "{what}");
        for index in [0, 1, 30, 31] {
            let e = l.inception.batch_start(batch) + index;
            let v = l.value(e, &again.to_bytes()).unwrap();
            assert_eq!(l.inception.tweak(batch).walk(v, u32::try_from(index).unwrap() + 1, 0), anchor, "{what}: value {index} reaches the anchor");
        }
    };
    for suite in [Suite::One, Suite::Two] {
        let (l, marks) = Local::create_from(&backup, epoch, 5, suite).unwrap();
        assert_eq!(l.build_batch(0).unwrap().0, l.inception.anchor);
        same("from a backup", &l, 0, &marks);
        let (n, marks) = Local::create_node(l.seed().clone(), l.inception.recovery.unwrap(), epoch, 5, 3, backup.bridge_roots(), suite).unwrap();
        same("a further node", &n, 0, &marks);
        let reopened = Local::open(Seed::from_bytes(*n.seed().as_bytes()), n.inception).unwrap();
        same("a further node, started again", &reopened, 0, &marks);
    }
    let (v1, marks) = Local::create_v1_from(&backup, epoch, 5).unwrap();
    same("version 1", &v1, 0, &marks);
    let (moved, marks) = Local::moved(&backup, &v1.inception, Suite::One, epoch, None).unwrap();
    same("moved by its backup", &moved, 0, &marks);
    let (l, _) = Local::create_from(&backup, epoch, 5, Suite::One).unwrap();
    let (next, marks) = l.cross(Suite::Two, epoch + 40, 0, None).unwrap();
    same("crossed", &next, 0, &marks);
    same("crossed, started again", &l.reopen(next.inception).unwrap(), 0, &marks);
}

/// Three machines, the last with `apart`, chains of 16 epochs; the marks of machine
/// 2's running batch are handed to `harm`, and it starts again. What machine 0
/// then counts, and the marks it had and has.
fn harmed(apart: bool, harm: impl Fn(&mut n333_engine::MemJournal, &str)) {
    let mut net = Net::new(NET, 4);
    net.add(Some("a:1"));
    net.add(Some("b:1"));
    net.add_with(None, |c| c.apart = apart);
    net.genesis(0);
    net.join(1, 0);
    net.join(2, 0);
    let id = net.id(2);
    // The prayers of it machine 0 has on record.
    let record = |net: &Net| {
        let w = net.node(0).watch();
        u64::from(w.present(w.find(&id).unwrap().1))
    };
    // In the first batch, then past its end, where the anchor is a batch record's.
    for epochs in [3, 16] {
        net.run(epochs);
        let e = net.epoch();
        let batch = net.node(2).locals()[0].inception.leaf_at(e + 1).unwrap().batch;
        assert_eq!(batch, u32::from(epochs == 16));
        let key = Local::chain_key(&id, batch);
        let marks = net.node(2).journal().get(&key).unwrap();
        let seen = record(&net);
        net.down(2);
        harm(net.node_mut(2).journal_mut(), &key);
        assert_ne!(net.node(2).journal().get(&key).as_ref(), Some(&marks));
        net.restart(2);
        net.run(2);
        assert_eq!(net.node(2).journal().get(&key), Some(marks), "the same bytes");
        assert!(net.machines[2].events.iter().any(|ev| matches!(ev, Event::Chain { made: true, .. })));
        for epoch in e..net.epoch() {
            assert!(counted(&net, 0, &id, epoch) && counted(&net, 1, &id, epoch), "epoch {epoch}: no prayer missed");
        }
        assert_eq!(record(&net), seen + (net.epoch() - e), "its record goes on");
    }
}

#[test]
fn a_node_whose_checkpoints_are_gone_goes_on_praying() {
    for apart in [false, true] {
        harmed(apart, |j, key| j.remove(key));
    }
}

#[test]
fn a_node_whose_checkpoints_are_broken_goes_on_praying() {
    harmed(true, |j, key| j.put(key, b"torn"));
    // Whole in length and wrong inside.
    harmed(true, |j, key| {
        let mut b = j.get(key).unwrap();
        b.iter_mut().skip(1).for_each(|x| *x ^= 0x55);
        j.put(key, &b);
    });
}

#[test]
fn a_seed_that_does_not_make_the_chain_reveals_nothing() {
    let mut net = Net::new(NET, 5);
    net.add(Some("a:1"));
    net.genesis(0);
    // A document of the seed's key that commits to somebody else's chain.
    let seed = Seed::from_bytes([9; 32]);
    let (honest, _) = Local::create(Seed::from_bytes([9; 32]), net.epoch(), 5).unwrap();
    let other = Local::create(Seed::from_bytes([8; 32]), net.epoch(), 5).unwrap().0.inception.anchor;
    let doc = (0..).map(|nonce| n333_wire::Inception { anchor: other, nonce, ..honest.inception }).find(|d| d.identity().threes() >= 3).unwrap();
    net.add(Some("b:1"));
    let local = Local::open(seed, doc).unwrap();
    let id = local.id;
    net.node_mut(1).add_local(local);
    net.join(1, 0);
    net.run(3);
    let e = net.epoch() - 1;
    assert!(counted(&net, 1, &net.id(1), e), "the machine's own name prays");
    assert!(!counted(&net, 1, &id, e) && !counted(&net, 0, &id, e));
    assert!(net.node(1).journal().get(&Local::chain_key(&id, 0)).is_none());
}
