use super::*;

/// The four kinds of node there are, as the hours see them.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Node {
    /// No `--tor`, and a socket strangers can open.
    PlainReachable,
    /// No `--tor`, behind a router nobody opened.
    PlainUnreachable,
    /// `--tor` and a socket: gives out its onion address once it is up.
    TorAndSocket,
    /// `--tor --no-direct`: hiding.
    TorOnly,
}

use Node::{PlainReachable, PlainUnreachable, TorAndSocket, TorOnly};

const EVERY: [Node; 4] = [PlainReachable, PlainUnreachable, TorAndSocket, TorOnly];

/// How each kind stands when its round begins. Tor is not up yet in any of them, which
/// is the case that decides whether a plain node starts it.
const fn standing(node: Node) -> Standing {
    let (roads, published) = match node {
        PlainReachable => (Roads::Plain, Some(Kind::Plain)),
        PlainUnreachable => (Roads::Plain, None),
        TorAndSocket => (Roads::Whichever, Some(Kind::Unseen)),
        TorOnly => (Roads::OnlyUnseen, Some(Kind::Unseen)),
    };
    Standing {
        roads,
        tor_up: false,
        published,
        // Its knock on its own door came back to nobody: that is what unreachable is.
        shut: matches!(node, PlainUnreachable),
    }
}

/// A plain node in its first round, before the knock on its own door has come back.
const fn starting_up() -> Standing {
    Standing {
        roads: Roads::Plain,
        tor_up: false,
        published: None,
        shut: false,
    }
}

/// What happens between a verifier and a prover in one epoch: the road the verifier
/// dials on, and the road the prover comes on. An address nobody gives out is an
/// address nobody can use, so a side with none is reached by neither.
fn between(verifier: Standing, prover: Standing) -> (Option<Road>, Option<Road>) {
    let asks = prover.published.and_then(|known| verifier.road_to(known));
    let comes = verifier
        .published
        .and_then(|known| prover.presenting_to(known));
    (asks, comes)
}

const DIRECT: Option<Road> = Some(Road::Direct);
const TOR: Option<Road> = Some(Road::ThroughTor);

#[test]
fn every_pair_of_kinds_has_the_road_this_table_says_and_no_other() {
    // (verifier, prover) → (verifier dials, prover comes)
    let table = [
        ((PlainReachable, PlainReachable), (DIRECT, None)),
        ((PlainReachable, PlainUnreachable), (None, DIRECT)),
        ((PlainReachable, TorAndSocket), (None, DIRECT)),
        ((PlainReachable, TorOnly), (None, TOR)),
        ((PlainUnreachable, PlainReachable), (DIRECT, None)),
        ((PlainUnreachable, PlainUnreachable), (None, None)),
        ((PlainUnreachable, TorAndSocket), (TOR, None)),
        ((PlainUnreachable, TorOnly), (TOR, None)),
        ((TorAndSocket, PlainReachable), (DIRECT, None)),
        ((TorAndSocket, PlainUnreachable), (None, TOR)),
        ((TorAndSocket, TorAndSocket), (TOR, None)),
        ((TorAndSocket, TorOnly), (TOR, None)),
        ((TorOnly, PlainReachable), (TOR, None)),
        ((TorOnly, PlainUnreachable), (None, TOR)),
        ((TorOnly, TorAndSocket), (TOR, None)),
        ((TorOnly, TorOnly), (TOR, None)),
    ];
    assert_eq!(table.len(), EVERY.len() * EVERY.len());
    for ((verifier, prover), wanted) in table {
        assert_eq!(
            between(standing(verifier), standing(prover)),
            wanted,
            "{verifier:?} asking {prover:?}"
        );
    }
}

#[test]
fn every_pair_has_a_road_except_two_nodes_nobody_can_dial() {
    for verifier in EVERY {
        for prover in EVERY {
            let (asks, comes) = between(standing(verifier), standing(prover));
            // Neither answers anything a stranger can open, and neither gives out an
            // address: no design without a relay connects these two.
            let neither = verifier == PlainUnreachable && prover == PlainUnreachable;
            assert_eq!(
                asks.is_some() || comes.is_some(),
                !neither,
                "{verifier:?} asking {prover:?}"
            );
        }
    }
}

#[test]
fn a_plain_node_strangers_can_dial_never_needs_tor_in_either_role() {
    for other in EVERY {
        let (asks, _) = between(standing(PlainReachable), standing(other));
        assert_ne!(asks, TOR, "asking {other:?}");
        let (_, comes) = between(standing(other), standing(PlainReachable));
        assert_ne!(comes, TOR, "asked by {other:?}");
    }
}

#[test]
fn a_plain_node_nobody_can_dial_uses_tor_only_for_a_peer_known_by_an_onion() {
    for other in EVERY {
        let only_onion = standing(other).published == Some(Kind::Unseen);
        let (asks, _) = between(standing(PlainUnreachable), standing(other));
        let (_, comes) = between(standing(other), standing(PlainUnreachable));
        for road in [asks, comes] {
            if road == TOR {
                assert!(only_onion, "{other:?}");
            }
        }
    }
}

#[test]
fn a_hiding_node_never_opens_a_socket_of_its_own() {
    let hiding = standing(TorOnly);
    assert_eq!(hiding.road_to(Kind::Plain), TOR);
    assert_eq!(hiding.road_to(Kind::Unseen), TOR);
    for other in EVERY {
        let (asks, _) = between(hiding, standing(other));
        let (_, comes) = between(standing(other), hiding);
        assert_ne!(asks, DIRECT, "asking {other:?}");
        assert_ne!(comes, DIRECT, "asked by {other:?}");
    }
}

#[test]
fn a_hiding_verifier_reaches_a_node_it_knows_only_by_its_socket() {
    // Epochs 89884 to 89886: the node with Tor and a socket had not yet given out its
    // onion address, the hiding verifier knew only the socket, refused it, and the
    // prover, being reachable, never came.
    let early = Standing {
        published: Some(Kind::Plain),
        ..standing(TorAndSocket)
    };
    assert_eq!(between(standing(TorOnly), early), (TOR, None));
    assert_eq!(between(standing(PlainReachable), early), (DIRECT, None));
}

#[test]
fn a_plain_node_that_does_not_know_yet_whether_it_can_be_reached_keeps_tor_off() {
    // 0.10.1 on the founder node: its first round ran before its knock came back, it
    // took that for being unreachable, and started Tor for the onions in its directory.
    let first = starting_up();
    assert_eq!(first.road_to(Kind::Unseen), None);
    assert_eq!(first.road_to(Kind::Plain), DIRECT);
    for other in EVERY {
        let known = standing(other).published;
        assert_ne!(
            known.and_then(|kind| first.road_to(kind)),
            TOR,
            "asking {other:?}"
        );
        assert_ne!(
            known.and_then(|kind| first.presenting_to(kind)),
            TOR,
            "asked by {other:?}"
        );
    }
}

#[test]
fn a_plain_node_that_already_runs_tor_reaches_onions_itself() {
    // Somebody typed `ping` with an onion address into it, or turned `--tor` on from
    // the screen: the client is paid for, and one more circuit costs nothing.
    let running = Standing {
        tor_up: true,
        ..standing(PlainReachable)
    };
    assert_eq!(running.road_to(Kind::Unseen), TOR);
    assert_eq!(standing(PlainReachable).road_to(Kind::Unseen), None);
}
