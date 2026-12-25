//! Moving to a new name in simulation (spec/stable.md 12.9): the backup signs
//! "from now on I am this name", everybody who watched the old one goes on with
//! the new one and what they saw of it, a build before such moves runs on
//! beside them, and a copy of the folder moves nothing.

#![allow(clippy::unwrap_used, clippy::expect_used, clippy::indexing_slicing, clippy::too_many_lines, missing_docs)]

mod sim;

use n333_crypto::{Backup, Suite, domain};
use n333_engine::{IdentityStatus, Rename, Sought, rename_with};
use n333_msg::{Crossing, Proof, bound, open_signed, proofs, proofs_of, seal_proofs};
use n333_wire::{Identity, Kind, encode};
use sim::{Net, fake_sign};

const NET: u32 = 64;
const KIND: u16 = Kind::Crossing.number();
/// Machine 3 moves; machine 4 runs a build before moves; 5 looks on.
const MOVER: usize = 3;
const OLD: usize = 4;

/// Six machines joined and counted, and the backup of machine 3's identity
/// (its seed stands for it, `Local::create`).
fn network() -> (Net, Backup) {
    let mut net = Net::new(NET, 5);
    for a in ["a:1", "b:1", "c:1", "m:1"] {
        net.add(Some(a));
    }
    net.add_with(Some("old:1"), |c| c.renames = false);
    net.add(Some("e:1"));
    net.genesis(0);
    for i in 1..6 {
        net.join(i, 0);
    }
    net.run(6);
    let backup = Backup::from_bytes(net.machines[MOVER].seed);
    (net, backup)
}

/// What machine `w` shows of `id`.
fn seen(net: &Net, w: usize, id: Identity) -> Option<IdentityStatus> {
    net.node(w).status().identities.into_iter().find(|s| s.id == id)
}

#[test]
fn everybody_goes_on_with_the_new_name_and_an_older_build_runs_on_beside_them() {
    let (mut net, backup) = network();
    let old = net.id(MOVER);
    let before = seen(&net, 0, old).unwrap();
    let (record, next, marks) = net.rename_record(MOVER, &backup, 0x9000_0001);
    let new = next.id;
    net.rename(MOVER, record, next, &marks);
    net.run(3);
    for w in [0, 1, 2, MOVER, 5] {
        let now = seen(&net, w, new).expect("the new name is watched");
        assert_eq!(now.was, vec![old], "{w} shows what it was called");
        assert!(now.now && now.present > before.present, "{w} counts on from what it saw: {} after {}", now.present, before.present);
        assert!(now.seen_for >= before.seen_for + 2, "{w} saw it since before the move");
        assert!(seen(&net, w, old).is_none(), "{w} still lists the old name");
        assert_eq!(net.node(w).name_now(&old), Some(new));
    }
    // The older build takes no such record, is sent none, and counts the new
    // name as one that just came.
    let there = seen(&net, OLD, new).expect("the older build meets the new name");
    assert!(there.now && there.was.is_empty());
    assert!(net.node(OLD).name_now(&old).is_none());
    assert!((0..6).all(|w| w == MOVER || net.node(w).status().active >= 6), "nobody lost anybody");

    // It all holds over a restart of any of them.
    for w in [0, MOVER] {
        net.restart(w);
        net.run(2);
        assert_eq!(seen(&net, w, new).unwrap().was, vec![old], "{w} after a restart");
        assert_eq!(net.node(w).name_now(&old), Some(new));
    }
    // The older build is updated: it learns whose name that is now.
    net.machines[OLD].cfg.renames = true;
    net.restart(OLD);
    net.run(3);
    assert_eq!(seen(&net, OLD, new).unwrap().was, vec![old]);
    assert!(seen(&net, OLD, old).is_none(), "and the old name is folded into it");
    // And so does a machine that comes only now and never saw the old name.
    let late = net.add(Some("late:1"));
    net.join(late, 0);
    net.run(3);
    assert_eq!(seen(&net, late, new).unwrap().was, vec![old]);
    assert_eq!(net.node(late).name_now(&old), Some(new));
}

#[test]
fn a_name_moves_again_and_after_a_change_of_its_key() {
    let (mut net, backup) = network();
    let first = net.id(MOVER);
    let (record, next, marks) = net.rename_record(MOVER, &backup, 0x9000_0001);
    let second = next.id;
    net.rename(MOVER, record, next, &marks);
    net.run(2);
    // The backup changes its key, as `333-nano rotate` does.
    let (record, moved) = net.turn_record(MOVER, *backup.as_bytes(), false);
    let (local, marks) = moved.unwrap();
    net.rotate(MOVER, record, local, marks);
    net.run(2);
    assert_eq!(net.node(0).generation(&second), 1);
    let (record, next, marks) = net.rename_record(MOVER, &backup, 0x9000_0002);
    let third = next.id;
    assert_eq!(next.inception.generation(), 1);
    net.rename(MOVER, record, next, &marks);
    net.run(3);
    for w in [0, 1, 2, MOVER, 5] {
        assert_eq!(seen(&net, w, third).unwrap().was, vec![second, first], "{w}");
        assert_eq!(net.node(w).name_now(&first), Some(third));
        net.restart(w);
        assert_eq!(net.node(w).name_now(&first), Some(third), "{w} after a restart");
    }
    // The backup alone finds the name it goes by now.
    let found = net.node(0).sought(&Sought::of(&backup));
    assert_eq!(found.iter().map(|(d, g)| (d.identity(), *g)).collect::<Vec<_>>(), vec![(third, 1)]);
}

#[test]
fn two_moves_of_one_name_end_at_the_same_one_everywhere() {
    let (mut net, backup) = network();
    let old = net.id(MOVER);
    let (one, a, _) = net.rename_record(MOVER, &backup, 0x9000_0001);
    let (two, b, _) = net.rename_record(MOVER, &backup, 0x9000_0002);
    for (w, order) in [(0, [&one, &two]), (1, [&two, &one])] {
        for r in order {
            net.node_mut(w).take_record(KIND, r.clone());
        }
    }
    let at = net.node(0).name_now(&old).unwrap();
    assert!(at == a.id || at == b.id);
    assert_eq!(net.node(1).name_now(&old), Some(at));
    net.restart(0);
    assert_eq!(net.node(0).name_now(&old), Some(at));
}

#[test]
fn nothing_but_the_backup_moves_a_name() {
    let (mut net, backup) = network();
    let old = net.id(MOVER);
    let genesis = net.node(0).genesis().unwrap();
    let local = &net.node(MOVER).locals()[0];
    let doc = local.inception;
    let (record, next, _) = net.rename_record(MOVER, &backup, 0x9000_0001);
    // Another backup's bridges are not the ones the document names.
    let other = Backup::from_bytes([9; 32]);
    let to = Rename { old: &doc, network: &genesis, rule: 1 };
    let mut fake = |k: &n333_crypto::SecretKey, d: &[u8], b: &[u8]| Some((k.scheme().number(), fake_sign(&k.public(), d, b)));
    assert!(rename_with(&other, &to, &next.inception, &mut fake).is_none());
    let body = open_signed::<Crossing>(&record).unwrap();
    let all = proofs_of(&body.signed).unwrap();
    let sealed = |all: &[Proof], b: &Crossing| encode(&seal_proofs(b, all));
    let by = |key: &n333_crypto::SecretKey, b: &Crossing| Proof {
        scheme: key.scheme().number(),
        public: key.public().0.to_vec(),
        signature: fake_sign(&key.public(), &bound(domain::REC_RENAME, &genesis), &encode(b)),
    };
    // A thief who saw one move holds the bridges' signatures of the key, and
    // not the key: his own in its place, the node's, or a signature of another
    // record do not check.
    let c = &body.body;
    let mut others = c.clone();
    others.to = local.unnamed_rename(c.epoch, 0, 0x9000_0003).unwrap().named(None).unwrap().0.inception.to_bytes().to_vec();
    let thief = other.renamer();
    let forged = [
        sealed(&[all[0].clone(), all[1].clone(), by(&thief, c)], c),
        sealed(&[all[0].clone(), all[1].clone(), by(local.key(), c)], c),
        sealed(&all, &others),
        // One family's bridge is not enough, whichever it is.
        sealed(&[all[0].clone(), all[2].clone()], c),
        sealed(&[all[1].clone(), all[2].clone()], c),
        // The node's own bridges, which a copy of the folder holds.
        {
            let made = n333_crypto::bridge::sign_all(
                local.roots().unwrap(),
                &n333_crypto::BRIDGE_FAMILIES,
                0,
                &bound(domain::REC_RENAME_KEY, &genesis),
                &thief.public().0,
            );
            let mut p = proofs(made.unwrap());
            p.push(by(&thief, c));
            sealed(&p, c)
        },
    ];
    // Signed by the backup, and still refused: another key, the old chain,
    // bridges that are not the identity's, a day to come.
    let mut wrong = Vec::new();
    let mut doc_with = |change: &dyn Fn(&mut n333_wire::Inception)| {
        let mut d = next.inception;
        change(&mut d);
        d.nonce = d.search(d.nonce, 1, 1 << 24, |id| id.prefix() == n333_wire::Prefix::Faithful).unwrap();
        wrong.push(rename_with(&backup, &to, &d, &mut fake).unwrap());
    };
    doc_with(&|d| d.key = thief.public());
    doc_with(&|d| d.anchor = doc.anchor);
    doc_with(&|d| d.bridges = Some([[1; 32]; 2]));
    doc_with(&|d| d.recovery = Some([[1; 32]; 2]));
    doc_with(&|d| d.created += 9);
    doc_with(&|d| d.after.as_mut().unwrap().ancestor = [0; 32]);
    assert!(local.unnamed_rename(c.epoch, 0, local.node()).is_none(), "the old chain's number makes no new name");
    assert_eq!(local.suite(), Suite::One);
    for (i, r) in forged.into_iter().chain(wrong).enumerate() {
        assert!(!net.node_mut(0).take_record(KIND, r), "forgery {i} was taken");
        assert_eq!(net.node(0).name_now(&old), None, "forgery {i}");
    }
    assert!(net.node_mut(0).take_record(KIND, record.clone()), "the backup's own is taken");
    assert!(!net.node_mut(OLD).take_record(KIND, record), "a build before moves refuses it");
    // A retired identity goes nowhere.
    let (retire, _) = net.turn_record(MOVER, *backup.as_bytes(), true);
    let (late, ..) = net.rename_record(MOVER, &backup, 0x9000_0004);
    assert!(net.node_mut(1).take_record(Kind::Recovery.number(), retire));
    assert!(!net.node_mut(1).take_record(KIND, late));
}

#[test]
fn a_node_behind_a_router_tells_the_others_of_its_move() {
    let mut net = Net::new(NET, 5);
    for a in [Some("a:1"), None, Some("c:1"), Some("d:1")] {
        net.add(a);
    }
    net.genesis(0);
    for i in 1..4 {
        net.join(i, 0);
    }
    net.run(6);
    let (old, backup) = (net.id(1), Backup::from_bytes(net.machines[1].seed));
    let (record, next, marks) = net.rename_record(1, &backup, 0x9000_0001);
    let new = next.id;
    net.rename(1, record, next, &marks);
    net.run(3);
    for w in 0..4 {
        assert_eq!(seen(&net, w, new).expect("the new name is watched").was, vec![old], "{w}");
        assert!(seen(&net, w, old).is_none(), "{w} still lists the old name");
    }
}
