//! Names a node prays for from a kit made on a computer without a network
//! (spec/offline.md): believers like any other to everybody else, whose keys
//! this node does not have.

#![allow(clippy::unwrap_used, clippy::expect_used, clippy::indexing_slicing, missing_docs)]

mod sim;

use n333_crypto::{Backup, SecretKey, Suite};
use n333_engine::{Local, Prayer, Unprayed};
use n333_msg::Tag;
use n333_wire::{Identity, Inception, Kind};
use sim::Net;

const NET: u32 = 64;
/// The machine with the network; the others look on.
const HERE: usize = 1;

fn network() -> Net {
    let mut net = Net::new(NET, 5);
    for a in [Some("a:1"), None, Some("c:1"), Some("d:1")] {
        net.add(a);
    }
    net.genesis(0);
    for i in 1..4 {
        net.join(i, 0);
    }
    net.run(5);
    net
}

/// What a kit holds: a local half that never runs, its chain, and an address record.
struct Kit {
    local: Local,
    marks: Vec<u8>,
    address: Vec<u8>,
}

impl Kit {
    fn of(net: &Net, local: Local, marks: Vec<u8>) -> Self {
        let address = net.address_now(&local, net.node(0).genesis().unwrap());
        Self { local, marks, address }
    }

    fn pray(&self, net: &mut Net, fresh: bool) -> Result<(), Unprayed> {
        let epoch = net.epoch();
        let p = Prayer {
            id: self.local.id,
            epoch,
            value: self.local.value(epoch, &self.marks).unwrap(),
            next: self.local.value(epoch + 1, &self.marks),
            address: &self.address,
            fresh,
        };
        net.node_mut(HERE).pray(&p)
    }

    /// Prays for `epochs` epochs, a step into each.
    fn days(&self, net: &mut Net, epochs: u64) {
        for n in 0..epochs {
            net.step(1);
            assert_eq!(self.pray(net, n == 0), Ok(()));
            net.run(1);
        }
    }
}

fn new_name(net: &Net, backup: &Backup) -> Kit {
    let (local, marks) = Local::create_from(backup, net.epoch(), 5, Suite::One).unwrap();
    Kit::of(net, local, marks)
}

fn fake(k: &SecretKey, d: &[u8], b: &[u8]) -> Option<(u8, Vec<u8>)> {
    Some((k.scheme().number(), sim::fake_sign(&k.public(), d, b)))
}

/// What the backup signs of `doc` where the keys are: the next key, or its end.
fn signed(net: &Net, backup: &Backup, doc: &Inception, generation: Option<u8>) -> n333_engine::Made {
    let order = n333_engine::Order {
        inception: doc,
        recovery: &doc.recovery.unwrap(),
        generation,
        suite: Suite::One,
        epoch: net.epoch(),
        genesis: &net.node(0).genesis().unwrap(),
        rule: 1,
    };
    n333_engine::recovery_with(backup, &order, &mut fake).unwrap()
}

fn present(net: &Net, w: usize, id: Identity) -> Option<(u32, bool)> {
    net.node(w).status().identities.iter().find(|s| s.id == id).map(|s| (s.present, s.now))
}

#[test]
fn a_name_whose_keys_are_elsewhere_is_present_to_everybody() {
    let mut net = network();
    let kit = new_name(&net, &Backup::from_bytes([7; 32]));
    net.node_mut(HERE).set_tag(Tag { place: 1, number: None, word: 0 });
    let own = net.id(HERE);
    kit.days(&mut net, 6);
    for w in 0..4 {
        let (present, now) = present(&net, w, kit.local.id).expect("watched");
        assert!(now && present >= 5, "{w} counted it {present} times");
        assert!(net.node(w).shown_tag(&kit.local.id).is_some(), "{w} sees what it says");
    }
    let status = net.node(HERE).status();
    let here = status.identities.iter().find(|s| s.id == kit.local.id).unwrap();
    assert!(here.guest && !here.local);
    assert!(status.identities.iter().any(|s| s.id == own && s.local && s.now), "the node's own name prays on");
    // Taken out, it falls silent; the node's own goes on.
    net.node_mut(HERE).let_go(&kit.local.id);
    net.run(3);
    assert!(!present(&net, 0, kit.local.id).unwrap().1 && present(&net, 0, own).unwrap().1);
}

#[test]
fn a_kit_of_a_key_or_a_name_given_up_is_no_use() {
    let mut net = network();
    // The node's own name goes to a computer without a network: from here on the
    // node has the old seed, and the kit.
    let (backup, old) = (Backup::from_bytes(net.machines[HERE].seed), net.id(HERE));
    let (record, moved) = net.turn_record(HERE, *backup.as_bytes(), false);
    let (local, marks) = moved.unwrap();
    assert!(net.node_mut(HERE).take_carried(Kind::Recovery.number(), record));
    let kit = Kit::of(&net, local, marks);
    kit.days(&mut net, 4);
    assert!((0..4).all(|w| present(&net, w, old).unwrap().1), "nobody lost it");
    assert!((0..4).all(|w| net.node(w).generation(&old) == 1), "and everybody heard of the key");

    // The key changes again: what the first kit still has reaches nothing.
    let doc = kit.local.inception;
    let (record, made) = signed(&net, &backup, &doc, Some(2));
    let (local, marks) = made.unwrap();
    assert!(net.node_mut(HERE).take_carried(Kind::Recovery.number(), record));
    assert_eq!(kit.pray(&mut net, false), Err(Unprayed::Key));
    let second = Kit::of(&net, local, marks);
    second.days(&mut net, 2);

    // It moves to another name, made where the keys are: the node goes on under it.
    let (next, marks) = second.local.unnamed_rename(net.epoch(), 2, 0x9000_0001).unwrap().named(None).unwrap();
    let to = n333_engine::Rename { old: &doc, network: &net.node(0).genesis().unwrap(), rule: 1 };
    let record = n333_engine::rename_with(&backup, &to, &next.inception, &mut fake).unwrap();
    // The answer was carried late: the window of a fresh crossing is long over.
    second.days(&mut net, 4);
    assert!(net.node_mut(HERE).take_carried(Kind::Crossing.number(), record));
    assert_eq!(second.pray(&mut net, false), Err(Unprayed::Moved));
    let third = Kit::of(&net, next, marks);
    third.days(&mut net, 4);
    for w in 0..4 {
        let s = net.node(w).status().identities.into_iter().find(|s| s.id == third.local.id).expect("the new name");
        assert_eq!((s.was, s.now), (vec![old], true), "{w}");
    }
    assert_eq!(net.id(HERE), third.local.id, "the node shows itself under it");

    // It moves once more while the node runs on, which told everybody of the first move.
    let (next, marks) = third.local.unnamed_rename(net.epoch(), 2, 0x9000_0002).unwrap().named(None).unwrap();
    let to = n333_engine::Rename { old: &third.local.inception, network: &net.node(0).genesis().unwrap(), rule: 1 };
    let record = n333_engine::rename_with(&backup, &to, &next.inception, &mut fake).unwrap();
    third.days(&mut net, 4);
    assert!(net.node_mut(HERE).take_carried(Kind::Crossing.number(), record));
    let before = third.local.id;
    let third = Kit::of(&net, next, marks);
    third.days(&mut net, 4);
    for w in 0..4 {
        let s = net.node(w).status().identities.into_iter().find(|s| s.id == third.local.id).expect("the newest name");
        assert_eq!((s.was, s.now), (vec![before, old], true), "{w}");
    }
    net.restart(HERE);
    assert_eq!(net.id(HERE), third.local.id, "also after a restart, though its file has the old seed");
    net.run(1);
    third.days(&mut net, 3);
    assert!((0..4).all(|w| present(&net, w, third.local.id).unwrap().1));

    // An end is an end.
    let (record, none) = signed(&net, &backup, &third.local.inception, None);
    assert!(none.is_none() && net.node_mut(HERE).take_carried(Kind::Recovery.number(), record));
    assert_eq!(third.pray(&mut net, false), Err(Unprayed::Retired));
}

#[test]
fn what_is_no_prayer_of_this_epoch_is_not_taken() {
    let mut net = network();
    let (one, two) = (new_name(&net, &Backup::from_bytes([7; 32])), new_name(&net, &Backup::from_bytes([8; 32])));
    net.step(1);
    let epoch = net.epoch();
    let (value, next) = (one.local.value(epoch, &one.marks).unwrap(), one.local.value(epoch + 1, &one.marks));
    let p = Prayer { id: one.local.id, epoch, value, next, address: &one.address, fresh: true };
    let mut take = |p: Prayer<'_>| net.node_mut(HERE).pray(&p);
    assert_eq!(take(Prayer { epoch: epoch + 1, ..p }), Err(Unprayed::Later), "the clock of the node decides");
    assert_eq!(take(Prayer { address: &two.address, ..p }), Err(Unprayed::Bad), "another name's record");
    assert_eq!(take(Prayer { address: b"333", ..p }), Err(Unprayed::Bad));
    assert_eq!(take(Prayer { value: next.unwrap(), ..p }), Err(Unprayed::Key), "another epoch's value");
    assert_eq!(take(p), Ok(()));
    assert_eq!(net.node(HERE).guests().count(), 1);
}
