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
    let kinds_before: Vec<[(u64, u64); 6]> = (0..4).map(|i| net.node(i).journal().reads_by_kind()).collect();
    net.run(2);
    let mut worst = 0;
    let mut worst_leaves = 0;
    for (i, b) in before.iter().enumerate() {
        let (n, bytes) = net.node(i).journal().reads();
        let per = ((n - b.0) / 2, (bytes - b.1) / 2);
        let addresses = (net.node(i).journal().address_reads() - b.2) / 2;
        let kinds = net.node(i).journal().reads_by_kind();
        let by: Vec<String> = ["inception", "address", "batch", "equivocation", "leaves", "values"]
            .iter()
            .zip(kinds.iter().zip(&kinds_before[i]))
            .map(|(name, (a, z))| format!("{name} {}/{} B", (a.0 - z.0) / 2, (a.1 - z.1) / 2))
            .collect();
        println!("READS machine {i}: {} records, {} bytes, {addresses} address records per epoch; {}", per.0, per.1, by.join(", "));
        worst = worst.max(addresses);
        if i != 1 {
            worst_leaves = worst_leaves.max((kinds[4].0 - kinds_before[i][4].0) / 2);
        }
    }
    let watched = net.node(0).status().watched;
    assert!(watched > EXTRA as usize, "every identity is known: {watched}");
    // Before address records were kept in memory, every tick read each local
    // identity's record and every reconciliation read every record held.
    assert!(worst <= 2, "a quiet epoch reads at most a record it pushes: {worst}");
    // A node that runs no other identity reads a leaf to send it or to resume a
    // path, not to learn whether it holds one (in memory) or to check a copy it
    // already counted: before that, 750 to 1,060 leaf reads an epoch here.
    assert!(worst_leaves <= 4 * watched as u64, "leaf reads an epoch: {worst_leaves} for {watched} identities");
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
