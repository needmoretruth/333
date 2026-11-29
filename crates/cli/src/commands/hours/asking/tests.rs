use super::*;

use std::path::PathBuf;
use std::sync::Arc;

use n333_core::Identity;
use n333_core::subject::DIGEST;
use n333_core::transfer::{Half, Record};
use n333_core::whereabouts::Whereabouts;

use crate::commands::Common;
use crate::dial::Roads;
use crate::node::Keeping;
use crate::node::sources::Source;
use crate::paths::NodePaths;

#[test]
fn in_english_every_moved_line_says_exactly_what_it_said_before() {
    let pairs =
        crate::words::speaking("en", crate::words::count::Base::Ten, || {
            [
            (
                words!("hours-asking-failed-gathering", why = "disk full"),
                "failed   gathering what this node could pass on: disk full".to_owned(),
            ),
            (
                words!("hours-asking-quiet", address = "192.0.2.7:3333", why = "refused"),
                "quiet    192.0.2.7:3333: refused".to_owned(),
            ),
            (
                words!("hours-asking-going", drawn = 2_usize),
                "going    nobody outside can open a connection to this node, so it goes to the\n\
                 \x20        2 of us drawn to ask it this epoch. The draw falls out of the epoch\n\
                 \x20        and the keys, so this node knows who they are without being told."
                    .to_owned(),
            ),
            (
                words!("hours-asking-unknown-drawn-by"),
                "unknown  drawn to be asked by one of us that nobody has said the whereabouts of"
                    .to_owned(),
            ),
            (
                words!("hours-asking-unasked", epoch = 9_u64, why = "no"),
                "unasked  epoch 9: no".to_owned(),
            ),
            (
                words!("hours-asking-drawn", epoch = 9_u64, asked = 3_usize),
                "drawn    epoch 9 — to ask 3 of us. Nobody chose that: the names fall out of\n\
                 \x20        the epoch and the keys, identically on every machine."
                    .to_owned(),
            ),
            (
                words!("hours-asking-unknown-drawn-to-ask"),
                "unknown  drawn to ask one of us that nobody has said the whereabouts of"
                    .to_owned(),
            ),
            (
                words!("hours-asking-unheard", epoch = 9_u64, why = "no"),
                "unheard  epoch 9: no".to_owned(),
            ),
            (
                words!("hours-asking-witness", epoch = 9_u64, prover = "333ab"),
                "witness  epoch 9 answered by 333ab".to_owned(),
            ),
            (
                words!("hours-asking-silence", epoch = 9_u64, why = "no"),
                "silence  epoch 9: no".to_owned(),
            ),
            (
                words!("hours-asking-nothing-within", seconds = 180_u64),
                "nothing within the 180 s the window allows".to_owned(),
            ),
            (
                within(
                    &words!("hours-asking-did-not-answer", address = "192.0.2.7:3333"),
                    ROUND_TIMEOUT,
                )
                .to_string(),
                format!(
                    "192.0.2.7:3333 did not answer within the {} s the window allows",
                    ROUND_TIMEOUT.as_secs()
                ),
            ),
        ]
        });
    for (now, before) in pairs {
        assert_eq!(now, before);
    }
}

#[test]
fn a_trading_that_ran_out_of_time_says_so_in_a_keyword_that_fits_the_column() {
    // It was `unfinished  `, three columns too wide, with its next line to match.
    let said = crate::words::speaking("en", crate::words::count::Base::Ten, || {
        words!("hours-asking-unended", time = "111 minutes")
    });
    assert_eq!(
        said,
        "unended  the trading did not finish within 111 minutes of this epoch, and the\n\
         \x20        rest of the hours will not wait for it"
    );
}

/// A version 3 onion address, as Tor writes one.
const ONION: &str = "qprbghv6box5b5hx5ud7hcuzorklavqfdug3xacgnrm3c2bvjhnei3id.onion:3333";

fn scratch(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("n333-roads-test-{name}"));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("creates dir");
    dir
}

fn common(root: PathBuf) -> Common {
    Common {
        bridges: Arc::new(std::sync::Mutex::new(n333_net::bridges::Bridges::none())),
        paths: NodePaths::at(root),
        timeout: Duration::from_secs(10),
        keeping: Keeping::TheWindow,
        trust_directory_permissions: true,
    }
}

/// Both halves of `founder` handing the file to `key`'s holder.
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

/// The first epoch from now in which `me` is drawn to ask somebody.
fn an_epoch_drawing(me: &[u8; 32], pool: &n333_core::draw::Pool) -> Epoch {
    (Epoch::now().0..Epoch::now().0 + 333)
        .map(Epoch)
        .find(|epoch| {
            pool.members()
                .iter()
                .any(|prover| prover != me && draw::is_entitled(*epoch, prover, me, pool))
        })
        .expect("drawn in some epoch of 333")
}

#[tokio::test]
async fn a_plain_node_strangers_can_dial_never_asks_for_tor_in_its_hours() {
    // Every other member, and the founder, are known only by an onion address: the
    // directory the official founder node keeps. A node without `--tor` and with an
    // address of its own trades with none of them, asks none of them, and goes to
    // none of them. They come to it.
    let home = scratch("plain-reachable");
    let common = common(home.clone());
    let (node, _) = Node::open(&common.mistrust(), &home, Keeping::TheWindow).expect("opens");
    let founder = Identity::from_seed(&[1; 32]);
    let others: Vec<Identity> = (2..5_u8)
        .map(|seed| Identity::from_seed(&[seed; 32]))
        .collect();
    let joined = Epoch(Epoch::now().0.saturating_sub(2));
    let mut halves = admitted(&founder, node.identity(), joined);
    for other in &others {
        halves.extend(admitted(&founder, other, joined));
    }
    assert_eq!(node.admit(&halves).await.expect("admits"), 4);

    let me = node.identity().public_key();
    let pool = node.pool().await;
    let now = an_epoch_drawing(&me, &pool);
    for one in others.iter().chain([&founder]) {
        let frame = Whereabouts::of(one, ONION.to_owned(), now)
            .seal(one)
            .expect("seals");
        let from = Source::Peer {
            name: one.node_id().to_string(),
        };
        node.hear(&[frame], now, &from).await.expect("hears");
    }
    // Not a test of nothing: there is somebody drawn, and they are at an onion address.
    let drawn = pool
        .members()
        .iter()
        .find(|prover| **prover != me && draw::is_entitled(now, prover, &me, &pool))
        .copied()
        .expect("drawn");
    assert_eq!(node.address_of(&drawn).await.as_deref(), Some(ONION));
    assert!(node.where_others_are().await.iter().any(|at| at == ONION));

    let dialer = Dialer::travelling(common, Roads::Plain);
    let published: PeerAddress = "158.69.112.119:3333".parse().expect("an address");
    let standing = dialer.standing(Some(&published));
    assert_eq!(standing.published, Some(Kind::Plain));
    trade_news(&node, &dialer, standing, now).await;
    ask_those_drawn(&node, &dialer, standing, now).await;
    super::super::presenting::present_myself(&node, &dialer, standing, now).await;
    assert_eq!(dialer.times_asked_for_tor(), 0);
}
