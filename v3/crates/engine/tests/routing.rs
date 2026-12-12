//! Routing in a network larger than K (spec/sample.md 5): the DHT table holds
//! nodes met anywhere, not only watched ones; gathering along its buckets finds
//! every running identity's leaf; and an identity the user pinned outside this
//! node's sample still gets its new batch records.

#![allow(clippy::unwrap_used, clippy::expect_used, clippy::indexing_slicing, missing_docs)]

mod sim;

use sim::Net;

const NET: u32 = 64;
const K: usize = 5;
/// More than K plus the identities a node keeps past K for its neighbour
/// choice (`policy::KEEP`, 16): with fewer, a node that heard of everyone
/// keeps everyone, and whether one does depends on the names alone.
const N: usize = 24;
/// Batches of 16 epochs (the least height), so a run of 34 epochs crosses two.
const HEIGHT: u8 = 4;
/// More than K: whatever the record keys hash to, at most K pinned identities
/// lie inside the sample, so some always lie outside it.
const PINNED: usize = 8;

/// `N` machines in their own /24 each; machine 0 pins machines 1 to `PINNED`.
fn network() -> Net {
    let mut net = Net::new(NET, HEIGHT);
    let pinned: Vec<_> = (1..=PINNED).map(|i| net.identity_of(i)).collect();
    for i in 0..N {
        let listen = format!("10.0.{i}.1:3333");
        let pins = if i == 0 { pinned.clone() } else { Vec::new() };
        net.add_with(Some(&listen), |c| {
            c.watch = K;
            c.pinned = pins;
        });
    }
    net.genesis(0);
    for i in 1..N {
        net.join(i, 0);
    }
    net
}

#[test]
fn the_table_outgrows_the_watch_and_pins_outside_the_sample_keep_counting() {
    let mut net = network();
    net.run(3);
    let start = net.epoch();
    net.run(34);
    for at in 0..N {
        let s = net.node(at).status();
        assert!(!s.estimate.exact, "{at} samples");
        let watched_others = s.watched - 1;
        assert!(s.dht_nodes > watched_others, "{at}: table {} against {} watched", s.dht_nodes, watched_others);
        // An identity admitted in this very epoch is watched from the next one
        // (and may be trimmed out of the sample when it begins): not asked yet.
        let w = net.node(at).watch();
        let watched_now = |id| w.find(id).is_some_and(|(_, e)| u64::from(e.since) <= net.epoch());
        for m in s.identities.iter().filter(|m| !m.local && watched_now(&m.id)) {
            let of = (0..N).find(|i| net.id(*i) == m.id).unwrap();
            let fresh = net.attendance(at, of).unwrap();
            assert!(m.now, "{at} does not count {of} present now: {fresh:?}");
        }
    }
    let w = net.node(0).watch();
    let (centre, reach) = (w.centre(), w.reach());
    let outside: Vec<usize> = (1..=PINNED).filter(|i| w.find(&net.id(*i)).is_some_and(|(_, e)| e.key ^ centre >= reach)).collect();
    assert!(!outside.is_empty(), "the test needs a pinned identity outside the sample");
    for of in outside {
        let (present, absent) = net.attendance(0, of).unwrap();
        assert_eq!(absent, 0, "pinned {of} outside the sample counted absent ({present} present)");
        assert!(u64::from(present) >= net.epoch() - start, "pinned {of}: {present} present");
    }
}
