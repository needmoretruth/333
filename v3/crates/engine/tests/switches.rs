//! The expert switches: a node that pushes nothing, passes on nothing and answers
//! no lookups is still recognised while its leaves arrive (spec/stable.md 8).

#![allow(clippy::print_stdout, clippy::print_stderr, reason = "a tool of this repository, not a program people run")]
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::indexing_slicing, missing_docs)]

mod sim;

use sim::Net;

/// Epoch length of the simulated networks, seconds.
const NET: u32 = 64;

/// Machine 0 makes the genesis, every other machine joins through it.
fn joined(mut net: Net) -> Net {
    net.genesis(0);
    for i in 1..net.machines.len() {
        net.join(i, 0);
    }
    net.run(1);
    for i in 1..net.machines.len() {
        assert!(!net.node(i).joining(), "machine {i}: {:?}", &net.machines[i].events);
    }
    net
}

/// Four nodes; machine 3 has every switch off.
fn quiet(listen: Option<&str>) -> Net {
    let mut net = Net::new(NET, 5);
    for l in ["a:1", "b:1", "c:1"] {
        net.add(Some(l));
    }
    net.add_with(listen, |c| (c.push, c.relay, c.lookups) = (false, false, false));
    joined(net)
}

#[test]
fn a_quiet_node_that_takes_connections_is_still_recognised() {
    let mut net = quiet(Some("d:1"));
    net.run(60);
    for at in 0..4 {
        assert_eq!(net.node(at).watch().len(), 4, "machine {at}");
        for of in 0..4 {
            let (present, absent) = net.attendance(at, of).unwrap();
            assert!(present >= 50, "machine {at} counts {of} present {present} times");
            assert_eq!(absent, 0, "machine {at} counts {of} absent");
        }
    }
    // It opened about three connections an epoch fewer than the same node with
    // pushing on (its three neighbours): the others came for its leaves. What
    // is left is reconciling and lookups of its own.
    let mut loud = Net::new(NET, 5);
    for l in ["a:1", "b:1", "c:1", "d:1"] {
        loud.add(Some(l));
    }
    let mut loud = joined(loud);
    loud.run(60);
    let (quiet_dials, loud_dials) = (net.machines[3].dialled.len(), loud.machines[3].dialled.len());
    eprintln!("dials in 60 epochs: quiet {quiet_dials}, pushing {loud_dials}");
    assert!(quiet_dials + 2 * 60 < loud_dials, "quiet {quiet_dials}, pushing {loud_dials}");
}

#[test]
fn a_quiet_node_behind_a_router_is_still_recognised() {
    let mut net = quiet(None);
    net.run(60);
    for at in 0..4 {
        for of in 0..4 {
            let (present, absent) = net.attendance(at, of).unwrap();
            assert!(present >= 50, "machine {at} counts {of} present {present} times");
            assert_eq!(absent, 0, "machine {at} counts {of} absent");
        }
    }
}
