//! One identity, many nodes (spec/stable.md 4.2): nodes of one identity, two
//! in one process and one in another, are three believers to every observer,
//! known as one identity's; contacts are chosen among identities; the official
//! counts (section 8) match what ran; one backup moves every node.

#![allow(clippy::unwrap_used, clippy::expect_used, clippy::indexing_slicing, clippy::print_stdout, missing_docs)]

mod sim;

use n333_crypto::bridge::Roots;
use n333_crypto::{Backup, Seed, Suite, hash};
use n333_engine::{Config, Engine, Journal, Local, MemJournal, Order, recovery_with};
use n333_wire::{Identity, Kind};
use sim::{Fake, Net};

const NET: u32 = 64;

/// Makes node `n` of machine `of`'s identity: its local half, with its first
/// chain stored in machine `into`'s journal.
fn node_of(net: &mut Net, of: usize, into: usize, n: u32) -> Local {
    let (seed, recovery) = (net.machines[of].seed, net.node(of).locals()[0].inception.recovery.unwrap());
    let roots = Roots::from_secret(&hash(b"nodes.roots", &n.to_be_bytes()));
    let (local, marks) = Local::create_node(Seed::from_bytes(seed), recovery, net.epoch(), net.height, n, roots, Suite::One).unwrap();
    net.node_mut(into).journal_mut().put(&Local::chain_key(&local.id, 0), &marks);
    local
}

/// Machine `i` runs only `local` (a node of another machine's identity), as
/// `333-nano --node FILE join` sets one up.
fn run_only(net: &mut Net, i: usize, local: Local, seed: [u8; 32]) {
    let cfg: Config = net.machines[i].cfg.clone();
    let mut engine = Engine::new(cfg, MemJournal::default(), Fake { n: i as u64 * 1_000_000 + 7 }, net.now);
    let marks = net.node(i).journal().get(&Local::chain_key(&local.id, 0)).unwrap();
    engine.journal_mut().put(&Local::chain_key(&local.id, 0), &marks);
    engine.add_local(local);
    net.machines[i].engine = Some(engine);
    net.machines[i].seed = seed;
}

#[test]
fn three_nodes_of_one_identity_are_three_believers() {
    let mut net = Net::new(NET, 5);
    for l in ["a:1", "b:1", "c:1", "p:1", "q:1"] {
        net.add(Some(l));
    }
    let (p, q) = (3, 4);
    // p runs its identity's first node and a second; q runs a third, alone.
    let second = node_of(&mut net, p, p, 1);
    let third = node_of(&mut net, p, q, 0x9e37_79b9);
    let seed = net.machines[p].seed;
    run_only(&mut net, q, third, seed);
    let second_id = second.id;
    net.node_mut(p).add_local(second);
    let nodes: Vec<Identity> = [net.id(p), second_id, net.id(q)].into();
    assert_eq!(nodes.iter().map(|id| id.0).collect::<std::collections::BTreeSet<_>>().len(), 3, "three documents");
    net.genesis(0);
    for i in 1..5 {
        net.join(i, 0);
    }
    net.run(10);
    // What each of p's two nodes holds of its own is told, and it is little.
    let held = net.node(p).held();
    assert_eq!(held.iter().map(|h| h.id).collect::<Vec<_>>(), [nodes[0], nodes[1]]);
    for h in &held {
        let marks = net.node(p).journal().get(&Local::chain_key(&h.id, 0)).unwrap().len() as u64;
        assert!(marks > 0 && h.disk > marks, "its chain, and its document, address and leaves: {h:?}");
        assert!(h.memory > 500 && h.memory < 64 * 1024, "{h:?}");
    }
    for at in 0..3 {
        let s = net.node(at).status();
        assert!(s.identities.iter().all(|m| m.last.is_some_and(|e| e + 1 >= s.epoch)), "observer {at} says when it last saw each");
        let mine: Vec<_> = s.identities.iter().filter(|m| nodes.contains(&m.id)).collect();
        assert_eq!(mine.len(), 3, "observer {at} watches all three nodes");
        assert!(mine.iter().all(|m| m.standing && m.absent == 0 && m.present >= 8), "observer {at}: {mine:?}");
        assert!(mine.iter().all(|m| m.owner == mine[0].owner), "observer {at} knows them as one identity's");
        let others = s.identities.iter().filter(|m| !nodes.contains(&m.id));
        assert!(others.clone().all(|m| m.owner != mine[0].owner), "and nobody else as that identity's");
        // The official counts: exact here (everybody is watched), six nodes.
        assert!(s.counts.exact);
        assert_eq!(s.counts.believers, 6, "observer {at}: a, b, c and the identity's three nodes");
        // Contacts are chosen among identities: one of the three at most.
        let chosen = s.neighbours.iter().filter(|n| nodes.contains(n)).count();
        assert!(chosen <= 1, "observer {at} chose {chosen} nodes of one identity as neighbours");
        println!("NODES observer {at}: believers {} praying {} neighbours {}", s.counts.believers, s.counts.present, s.neighbours.len());
    }
    net.step(u64::from(NET) / 2);
    let s = net.node(1).status();
    assert_eq!(s.counts.present, 6, "half an epoch in, every node's leaf of this epoch came: six praying");
}

#[test]
fn an_observer_that_pins_an_identity_keeps_all_its_nodes() {
    let mut net = Net::new(NET, 5);
    net.add(Some("a:1"));
    let p = net.add(Some("p:1"));
    let pinned = net.id(p);
    let o = net.add_with(Some("o:1"), |c| {
        c.watch = 1;
        c.pinned = vec![pinned];
    });
    let second = node_of(&mut net, p, p, 5);
    let second_id = second.id;
    net.node_mut(p).add_local(second);
    net.genesis(0);
    net.join(p, 0);
    net.join(o, 0);
    net.run(8);
    let s = net.node(o).status();
    let watched: Vec<Identity> = s.identities.iter().map(|m| m.id).collect();
    assert!(watched.contains(&pinned) && watched.contains(&second_id), "K = 1, yet both nodes of the pinned identity are watched: {watched:?}");
    let second_status = s.identities.iter().find(|m| m.id == second_id).unwrap();
    assert!(second_status.standing, "{second_status:?}");
    assert!(s.neighbours.contains(&pinned) && s.neighbours.contains(&second_id), "both are pinned neighbours: {:?}", s.neighbours);
}

/// One backup moves every node of the identity: each document gets its
/// record (the recovery bridges sign one claim for all of them), each node its
/// new chain from the one new seed, and observers keep counting all of them,
/// still as one identity's.
#[test]
fn one_backup_moves_every_node() {
    let mut net = Net::new(NET, 5);
    for l in ["a:1", "b:1", "p:1"] {
        net.add(Some(l));
    }
    let p = 2;
    let second = node_of(&mut net, p, p, 3);
    let docs = [net.node(p).locals()[0].inception, second.inception];
    net.node_mut(p).add_local(second);
    net.genesis(0);
    net.join(1, 0);
    net.join(p, 0);
    net.run(4);
    let owner_before = net.node(1).status().identities.iter().find(|m| m.id == docs[0].identity()).unwrap().owner;
    let backup = Backup::from_bytes(net.machines[p].seed);
    let (epoch, genesis) = (net.epoch(), net.node(p).genesis().unwrap());
    let mut turned = Vec::new();
    for inc in docs {
        let recovery = inc.recovery.unwrap();
        let order =
            Order { inception: &inc, recovery: &recovery, generation: Some(1), suite: Suite::One, epoch, genesis: &genesis, rule: n333_rules::BASE_RULE };
        let (record, local) = recovery_with(&backup, &order, &mut |k, d, b| Some((k.scheme().number(), sim::fake_sign(&k.public(), d, b)))).unwrap();
        let (l, marks) = local.unwrap();
        turned.push((record, l, marks));
    }
    // What `333-nano rotate` does: the node stops, takes the records, runs the new seed.
    net.down(p);
    let mut journal = net.machines[p].engine.take().unwrap().into_journal();
    let cfg: Config = net.machines[p].cfg.clone();
    for (_, l, marks) in &turned {
        journal.put(&Local::chain_key(&l.id, l.inception.leaf_at(epoch).unwrap().batch), marks);
    }
    let mut engine = Engine::new(cfg, journal, Fake { n: 77 }, net.now);
    for (record, l, _) in turned {
        assert!(engine.take_record(Kind::Recovery.number(), record));
        engine.add_local(l);
    }
    net.machines[p].engine = Some(engine);
    net.machines[p].up = true;
    net.run(4);
    let s = net.node(1).status();
    let after: Vec<_> = s.identities.iter().filter(|m| docs.iter().any(|d| d.identity() == m.id)).collect();
    assert_eq!(after.len(), 2);
    assert!(after.iter().all(|m| m.rotated == Some(epoch) && m.now && m.owner == after[0].owner), "{after:?}");
    assert_ne!(after[0].owner, owner_before, "the identity signs with its new key now");
}

fn unhex(s: &str) -> Vec<u8> {
    (0..s.len()).step_by(2).map(|i| u8::from_str_radix(&s[i..i + 2], 16).unwrap()).collect()
}

fn unhex32(s: &str) -> [u8; 32] {
    unhex(s).try_into().unwrap()
}

/// The engine makes the nodes the spec's vectors (spec/vectors/nodes.txt,
/// computed from the spec's words) say, and their chains after a recovery.
#[test]
fn the_engine_makes_the_nodes_of_the_spec_vectors() {
    let path = concat!(env!("CARGO_MANIFEST_DIR"), "/../../spec/vectors/nodes.txt");
    let text = std::fs::read_to_string(path).unwrap();
    let blocks = text.split("\n\n").filter(|b| b.contains("kind: node\n"));
    let vectors: Vec<std::collections::BTreeMap<&str, &str>> = blocks.map(|b| b.lines().filter_map(|l| l.split_once(": ")).collect()).collect();
    let mut checked = 0;
    for v in vectors.iter().filter(|v| v["node"] != "0") {
        let (created, epoch): (u64, u64) = (v["created"].parse().unwrap(), v["epoch"].parse().unwrap());
        let recovery = unhex(v["recovery"]);
        let recovery = [recovery[..32].try_into().unwrap(), recovery[32..].try_into().unwrap()];
        let roots = || Roots::from_bytes(&unhex(v["roots"])).unwrap();
        let (local, _) = Local::create_node(
            Seed::from_bytes(unhex32(v["seed"])),
            recovery,
            created,
            v["height"].parse().unwrap(),
            v["node"].parse().unwrap(),
            roots(),
            Suite::One,
        )
        .unwrap();
        assert_eq!(local.inception.anchor, unhex32(v["anchor"]));
        assert_eq!(local.inception.nonce.to_string(), v["nonce"]);
        assert_eq!(local.id.0, unhex32(v["identity"]));
        assert_eq!(local.node().to_string(), v["node_read"]);
        let (_, anchor, _) = Local::recovered(Seed::from_bytes(unhex32(v["new_seed"])), roots(), local.inception, Suite::One, epoch).unwrap();
        assert_eq!(anchor, unhex32(v["rotated_anchor"]));
        checked += 1;
    }
    assert_eq!(checked, 2);
}

/// A name of this node's own is in its status from the start, before the
/// network has its record: the window shows the mark of a name it has just
/// found while it still connects (spec/stable.md 10).
#[test]
fn its_own_name_is_listed_before_it_joins() {
    let mut net = Net::new(NET, 5);
    let i = net.add(None);
    net.step(5);
    let id = net.id(i);
    let s = net.node(i).status();
    let own: Vec<(Identity, bool, u32)> = s.identities.iter().filter(|m| m.id == id).map(|m| (m.id, m.local, m.present)).collect();
    assert_eq!(own, [(id, true, 0)], "its own name, not yet seen by anyone");
    assert_eq!(s.watched, 0, "it watches no one yet: the line is its own, not the sample's");
}
