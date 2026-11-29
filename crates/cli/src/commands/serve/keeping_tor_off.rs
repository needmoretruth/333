//! A whole vigil without `--tor`, run from the entry point `333 serve` runs, so that a
//! path added later that starts Tor or knocks inside this machine is caught here too.

use super::*;

use std::path::PathBuf;
use std::time::Duration;

use n333_core::Identity;
use n333_core::subject::DIGEST;
use n333_core::transfer::{Half, Record};
use n333_core::whereabouts::Whereabouts;

use crate::node::Keeping;
use crate::node::sources::Source;
use crate::paths::NodePaths;

/// A version 3 onion address, as Tor writes one.
const ONION: &str = "qprbghv6box5b5hx5ud7hcuzorklavqfdug3xacgnrm3c2bvjhnei3id.onion:3333";

/// A place inside somebody else's house. (This vigil answers on loopback itself, so a
/// loopback address another node said is one machine over and is knocked on.)
const INSIDE: &str = "192.168.77.7:3333";

fn common(name: &str) -> Common {
    let root: PathBuf = std::env::temp_dir().join(format!("n333-vigil-test-{name}"));
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(&root).expect("creates dir");
    Common {
        bridges: Arc::new(std::sync::Mutex::new(n333_net::bridges::Bridges::none())),
        paths: NodePaths::at(root),
        timeout: Duration::from_secs(10),
        keeping: Keeping::TheWindow,
        trust_directory_permissions: true,
    }
}

/// Both halves of `founder` handing the file to `holder`.
fn admitted(founder: &Identity, holder: &Identity, epoch: Epoch) -> Vec<Vec<u8>> {
    vec![
        Record::new(founder, holder.public_key(), epoch, DIGEST)
            .seal(Half::Gave, founder)
            .expect("seals"),
        Record::new(holder, founder.public_key(), epoch, DIGEST)
            .seal(Half::Received, holder)
            .expect("seals"),
    ]
}

/// A member of a network where everybody else is known by an onion address, but for
/// one who said a place inside its own machine.
async fn a_member_among_onions(common: &Common) {
    let home = common.paths.root();
    let (node, _) = Node::open(&common.mistrust(), home, Keeping::TheWindow).expect("opens");
    let founder = Identity::from_seed(&[1; 32]);
    let others: Vec<Identity> = (2..7_u8)
        .map(|seed| Identity::from_seed(&[seed; 32]))
        .collect();
    let joined = Epoch(Epoch::now().0.saturating_sub(2));
    let mut halves = admitted(&founder, node.identity(), joined);
    for other in &others {
        halves.extend(admitted(&founder, other, joined));
    }
    assert_eq!(node.admit(&halves).await.expect("admits"), 6);
    let now = Epoch::now();
    for (index, one) in others.iter().chain([&founder]).enumerate() {
        let address = if index == 0 { INSIDE } else { ONION };
        let frame = Whereabouts::of(one, address.to_owned(), now)
            .seal(one)
            .expect("seals");
        let from = Source::Peer {
            name: one.node_id().to_string(),
        };
        node.hear(&[frame], now, &from).await.expect("hears");
    }
}

#[tokio::test]
async fn a_vigil_without_tor_starts_no_tor_and_knocks_inside_no_house_for_others() {
    // The founder node on 0.10.1: a socket, no `--tor`, and a first round that ran
    // before it knew whether strangers could reach it. It started Tor for the onions
    // in its directory and knocked on places inside somebody else's machine.
    let common = common("tor-off");
    a_member_among_onions(&common).await;
    let home = common.paths.root().to_path_buf();
    let written_down = home.join("sources.json");
    assert!(
        !written_down.exists(),
        "only a round writes where addresses came from"
    );
    let vigil = Vigil {
        bind: Some("127.0.0.1:0".parse().expect("an address")),
        tor: false,
        announce: None,
        nearby: false,
        meet: None,
        plain: true,
        ask_the_router: false,
    };
    let keeping = common.clone();
    let running = tokio::spawn(async move { run(&keeping, vigil).await });

    // Every step of a round with nobody to dial is a read or a write on this disk, so
    // the first round (trading, asking, going, judging) is long over by then; one that
    // started Tor or knocked anywhere has written that down within milliseconds.
    tokio::time::sleep(Duration::from_secs(3)).await;
    assert!(
        !running.is_finished(),
        "the vigil is still keeping its hours"
    );
    running.abort();
    // Not a test of nothing: the round ran, and said where this node is.
    assert!(written_down.exists(), "the first round ran");

    let seen = crate::dial::seen_from(&home);
    assert!(!seen.iter().any(|what| what == "tor"), "{seen:?}");
    assert!(!seen.iter().any(|what| what == INSIDE), "{seen:?}");
    assert!(!seen.iter().any(|what| what == ONION), "{seen:?}");
}
