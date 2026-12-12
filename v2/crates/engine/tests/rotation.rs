//! A leaked seed in simulation: a thief runs a copy of the owner's seed, the
//! owner rotates with the recovery key and then retires the identity
//! (spec/stable.md 7.5).

#![allow(clippy::unwrap_used, clippy::expect_used, clippy::indexing_slicing, missing_docs)]

mod sim;

use n333_crypto::{SecretKey, Seed, domain};
use n333_engine::{Journal, Log};
use n333_msg::{Address, Rotation, bound, open_signed, seal};
use n333_wire::{Identity, Kind, encode};
use sim::{Net, fake_sign};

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

/// Node `w`'s logs after the retirement: the retirement outranks the rotation,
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
fn a_rotation_shuts_the_thief_out_and_a_retirement_ends_the_identity() {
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
        assert_eq!(rotated(&net, w, id), Some(epoch), "{w} took the rotation");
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
    assert!(net.node_mut(3).take_record(Kind::Rotation.number(), retire));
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

#[test]
fn the_seed_alone_cannot_rotate_a_backed_identity_away() {
    let (mut net, _) = network();
    // The seed's own generation-0 key is not the key the document commits to.
    let inc = net.node(3).locals()[0].inception;
    let thief_key = SecretKey::derive(&Seed::from_bytes(net.machines[3].seed), 0).public();
    let body = Rotation { rule: 1, inception: inc.to_bytes().to_vec(), epoch: net.epoch(), recovery: thief_key.0.to_vec(), to: None };
    let dom = bound(domain::REC_ROTATE, &net.node(0).genesis().unwrap());
    let forged = encode(&seal(&body, |b| (1, fake_sign(&thief_key, &dom, b))));
    assert!(!net.node_mut(1).take_record(Kind::Rotation.number(), forged));
    assert_eq!(net.node(1).status().retired, 0);
}

/// The `rotation` vectors of spec/vectors/v1.txt, as `key: value` maps.
fn rotation_vectors() -> Vec<std::collections::BTreeMap<String, String>> {
    let path = concat!(env!("CARGO_MANIFEST_DIR"), "/../../spec/vectors/v1.txt");
    let text = std::fs::read_to_string(path).unwrap();
    let blocks = text.split("\n\n").filter(|b| b.contains("kind: rotation\n"));
    blocks.map(|b| b.lines().filter_map(|l| l.split_once(": ")).map(|(k, v)| (k.to_string(), v.to_string())).collect()).collect()
}

fn unhex32(s: &str) -> [u8; 32] {
    let v: Vec<u8> = (0..s.len()).step_by(2).map(|i| u8::from_str_radix(&s[i..i + 2], 16).unwrap()).collect();
    v.try_into().unwrap()
}

/// What `333-nano` makes from a backup (the document and the record of
/// `rotate` and `retire`) is what the spec's vectors say, bit for bit.
#[test]
fn the_engine_makes_the_records_of_the_spec_vectors() {
    let vectors = rotation_vectors();
    assert_eq!(vectors.len(), 2);
    for v in vectors {
        let backup = n333_crypto::Backup::from_bytes(unhex32(&v["backup"]));
        let (created, epoch): (u64, u64) = (v["created"].parse().unwrap(), v["epoch"].parse().unwrap());
        let (local, _) = n333_engine::Local::create_from_v1(&backup, created, v["height"].parse().unwrap()).unwrap();
        assert_eq!(local.id.0, unhex32(&v["identity"]));
        let to = (v["retire"] == "0").then(|| backup.seed(epoch));
        let genesis = Identity(unhex32(&v["genesis"]));
        let (record, _) = n333_engine::rotation_record(&backup.recovery(), &local.inception, epoch, &genesis, 1, to).unwrap();
        assert_eq!(n333_crypto::hash(b"", &record), unhex32(&v["record_sha256"]));
    }
}
