//! What a node reads from its journal in a quiet epoch: records are read when
//! they are sent, not to find out what the node already knows about them.

#![allow(clippy::unwrap_used, clippy::expect_used, clippy::indexing_slicing, clippy::print_stdout, missing_docs)]

mod sim;

use n333_crypto::{Seed, hash};
use n333_engine::{Journal, Local};
use sim::Net;

/// Epoch length of the simulated network, seconds.
const NET: u32 = 64;

/// Identities machine 1 holds besides its own.
const EXTRA: u64 = 50;

#[test]
fn a_quiet_epoch_reads_little() {
    let mut net = Net::new(NET, 5);
    for l in [Some("a:1"), Some("b:1"), Some("c:1"), None] {
        net.add(l);
    }
    for k in 0..EXTRA {
        let seed = hash(b"reads.extra", &k.to_be_bytes());
        let (local, upper) = Local::create(Seed::from_bytes(seed), net.epoch(), 5).unwrap();
        let node = net.node_mut(1);
        node.journal_mut().put(&Local::upper_key(&local.id, 0), &upper);
        node.add_local(local);
    }
    let net = &mut super_joined(net);
    net.run(4);
    let before: Vec<(u64, u64, u64)> = (0..4).map(|i| net.node(i).journal()).map(|j| (j.reads().0, j.reads().1, j.address_reads())).collect();
    net.run(2);
    let mut worst = 0;
    for (i, b) in before.iter().enumerate() {
        let (n, bytes) = net.node(i).journal().reads();
        let per = ((n - b.0) / 2, (bytes - b.1) / 2);
        let addresses = (net.node(i).journal().address_reads() - b.2) / 2;
        println!("READS machine {i}: {} records, {} bytes, {addresses} address records per epoch", per.0, per.1);
        worst = worst.max(addresses);
    }
    let watched = net.node(0).status().watched;
    assert!(watched > EXTRA as usize, "every identity is known: {watched}");
    // Before address records were kept in memory, every tick read each local
    // identity's record and every reconciliation read every record held.
    assert!(worst <= 2, "a quiet epoch reads at most a record it pushes: {worst}");
}

/// Machine 0 makes the genesis, the others join through it.
fn super_joined(mut net: Net) -> Net {
    net.genesis(0);
    for i in 1..net.machines.len() {
        net.join(i, 0);
    }
    net.run(1);
    net
}
