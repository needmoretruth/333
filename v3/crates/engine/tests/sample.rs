//! A node that hears of more identities than it watches (spec/sample.md): it
//! keeps the K whose record keys lie nearest its centre (and the few the
//! neighbour choice keeps past K), every fresh record nearer than its reach that
//! it took is held, and the honest counts stay.

#![allow(clippy::unwrap_used, clippy::expect_used, clippy::indexing_slicing, missing_docs)]

mod sim;

use n333_msg::item_id;
use n333_wire::Kind;
use sim::Net;

const NET: u32 = 64;
const K: usize = 8;

#[test]
fn beyond_k_the_nearest_records_stay_and_honest_counts_hold() {
    let mut net = Net::new(NET, 5);
    for listen in [Some("a:1"), Some("b:1"), None] {
        net.add_with(listen, |c| c.watch = K);
    }
    net.genesis(0);
    net.join(1, 0);
    net.join(2, 0);
    net.run(1);
    let records = net.sybils(30, net.id(0));
    let keys: Vec<u64> = records.iter().map(|r| item_id(Kind::Address.number(), r)).collect();
    for r in records {
        net.node_mut(0).take_record(Kind::Address.number(), r);
    }
    net.run(12);
    let w = net.node(0).watch();
    let (centre, reach) = (w.centre(), w.reach());
    assert!(reach < u64::MAX, "30 records for a table of 8: somebody was left out");
    // Past K stay its own identity and the neighbour choice's kept (at most
    // `policy::KEEP`): they change no estimate (below).
    assert!(w.len() <= K + 1 + n333_engine::policy::KEEP, "K plus its own identity and the kept: {}", w.len());
    let held: Vec<u64> = w.iter().map(|e| e.key).collect();
    for key in &keys {
        if key ^ centre < reach {
            assert!(held.contains(key), "a record nearer than the reach is held");
        }
    }
    let s = net.node(0).status();
    assert!(!s.estimate.exact);
    // The reach is set by the K entries that count against K; the node's own
    // identity and the kept, beyond K, are in the sample whenever their record's
    // key falls inside the reach (which key that is depends on the record's bytes).
    assert!(s.estimate.held as usize <= K + 1 + n333_engine::policy::KEEP, "the sample rests on K, its own and the kept: {}", s.estimate.held);
    for (at, of) in [(1, 0), (2, 0), (0, 1), (2, 1), (0, 2), (1, 2)] {
        if let Some((present, absent)) = net.attendance(at, of) {
            assert_eq!(absent, 0, "{at} counts {of} absent");
            assert!(present >= 10, "{at} counts {of}: {present}");
        }
    }
}
