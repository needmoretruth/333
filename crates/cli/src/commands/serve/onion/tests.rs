use super::*;

use std::path::PathBuf;
use std::sync::atomic::{AtomicUsize, Ordering};

use n333_core::Identity;
use n333_net::direct;

use crate::commands::Common;
use crate::node::Keeping;
use crate::paths::NodePaths;

use super::super::socket::answer_direct;

#[test]
fn in_english_every_moved_line_says_exactly_what_it_said_before() {
    let pairs = crate::words::speaking("en", crate::words::count::Base::Ten, || {
        [
            (
                words!("serve-onion-launching"),
                "launching the onion service",
            ),
            (
                words!("serve-onion-raising"),
                "raising  the unseen address. this can take minutes.",
            ),
            (
                words!("serve-onion-not-reachable", seconds = 180_u64),
                "not reachable after 180 s",
            ),
            (
                words!("serve-onion-waiting"),
                "waiting for the service to be reachable",
            ),
            (
                words!("serve-onion-unseen", address = "abc.onion:3333"),
                "unseen   abc.onion:3333",
            ),
            (
                words!("serve-onion-invite", invitation = "333:abc.onion:3333"),
                "invite   333:abc.onion:3333",
            ),
            (words!("serve-onion-accepting"), "accepting a peer"),
        ]
    });
    for (now, before) in pairs {
        assert_eq!(now, before);
    }
}

#[test]
fn a_client_without_tor_says_so_in_lines_a_terminal_can_hold() {
    // One line nine columns too wide under `failed` before; broken once now.
    let said = crate::words::speaking("en", crate::words::count::Base::Ten, || {
        words!("serve-onion-not-built")
    });
    assert_eq!(
        said,
        "this client was built without Tor, so it cannot publish an onion\naddress"
    );
}

fn common(name: &str) -> Common {
    let root: PathBuf = std::env::temp_dir().join(format!("n333-onion-test-{name}"));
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

/// An onion that is never reachable, the way the stuck guard left the second node's.
fn never_reachable() -> impl Future<Output = Result<(), std::io::Error>> {
    std::future::pending()
}

#[tokio::test]
async fn beside_a_socket_an_onion_that_never_comes_up_ends_nothing_and_the_socket_answers() {
    let common = common("never-up");
    let home = common.paths.root().to_path_buf();
    let (node, _) = Node::open(&common.mistrust(), &home, Keeping::TheWindow).expect("opens");
    let node = Arc::new(node);
    let listener = direct::Listener::bind("127.0.0.1:0".parse().expect("an address"))
        .await
        .expect("binds");
    let socket = PeerAddress::from(listener.address().expect("bound"));

    // The vigil's own set of tasks, as `serve` builds it: the socket, and beside it an
    // onion that stops twice and then never comes up at all.
    let mut listening = tokio::task::JoinSet::new();
    let answering = Arc::clone(&node);
    listening.spawn(async move { answer_direct(listener, answering, Door::new()).await });
    let tries = Arc::new(AtomicUsize::new(0));
    let counted = Arc::clone(&tries);
    let raise = move || {
        let tried = counted.fetch_add(1, Ordering::SeqCst);
        async move {
            if tried < 2 {
                anyhow::bail!("the onion service stopped accepting requests");
            }
            until_reachable(never_reachable(), Duration::from_millis(30), true).await
        }
    };
    listening.spawn(keep_raising(raise, Duration::from_millis(20)));

    tokio::time::sleep(Duration::from_millis(400)).await;
    assert!(
        listening.try_join_next().is_none(),
        "nothing in the vigil ended"
    );
    assert_eq!(
        tries.load(Ordering::SeqCst),
        3,
        "started again after each stop"
    );

    let asker = Identity::from_seed(&[9; 32]);
    let answered = crate::commands::ping::knock(
        &asker,
        &Dialer::new(common.clone()),
        common.timeout,
        &socket,
    )
    .await
    .expect("the socket answers");
    assert_eq!(answered, node.identity().node_id());
    listening.shutdown().await;
}

#[tokio::test]
async fn a_node_with_no_socket_still_gives_up_on_an_onion_that_never_comes_up() {
    let given_up = until_reachable(never_reachable(), Duration::from_millis(30), false).await;
    assert!(given_up.is_err());
}

#[tokio::test]
async fn a_patient_onion_that_comes_up_late_is_published_after_all() {
    let late = async {
        tokio::time::sleep(Duration::from_millis(120)).await;
        Ok::<(), std::io::Error>(())
    };
    let up = until_reachable(late, Duration::from_millis(30), true).await;
    assert!(up.is_ok());
}
