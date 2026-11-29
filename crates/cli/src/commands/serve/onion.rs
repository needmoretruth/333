//! The other way to be reachable: an onion address, for a node that is hiding. Kept
//! apart from the socket listener because only this half depends on Tor being built in.
//!
//! AN ADD-ON BESIDE A SOCKET. A node that also answers on a socket is already doing its
//! job, and an onion that is slow or failing must not take that down with it: the
//! second official node once exited after 300 s of an onion that would not come up and
//! dropped a listener that was working. Beside a socket the onion waits past the
//! timeout, and starts again after a pause if it stops. A node with no socket still
//! ends when its onion does: it has nothing else to answer on, and a stuck guard is
//! only left behind by a fresh client, which arti 0.46 offers no stable way to make
//! inside a running one.

use std::sync::Arc;
#[cfg(any(feature = "tor", test))]
use std::time::Duration;

use n333_net::PeerAddress;
use tokio::sync::watch;

use crate::dial::Dialer;
use crate::node::Node;

use super::door::Door;

#[cfg(feature = "tor")]
use {
    super::door::{Caller, spawn_exchange},
    anyhow::Context as _,
    n333_net::Invite,
    n333_net::peer::ONION_PORT,
    n333_net::tor::SERVICE_NICKNAME,
    n333_net::tor::host::OnionHost,
};

/// Keep an onion address up beside a socket that already answers. Never ends.
///
/// Every failure is said and followed by a pause and a fresh start; none of them
/// reaches the vigil, which would end the socket with it.
#[cfg(feature = "tor")]
pub(super) async fn beside_a_socket(
    dialer: Dialer,
    node: Arc<Node>,
    found_address: watch::Sender<Option<PeerAddress>>,
) -> anyhow::Result<()> {
    let pause = dialer.timeout();
    keep_raising(
        || {
            answer(
                dialer.clone(),
                Arc::clone(&node),
                Door::new(),
                found_address.clone(),
                true,
            )
        },
        pause,
    )
    .await
}

/// Without Tor built in there is no onion to keep up, and saying so once is the job.
#[cfg(not(feature = "tor"))]
pub(super) async fn beside_a_socket(
    dialer: Dialer,
    node: Arc<Node>,
    found_address: watch::Sender<Option<PeerAddress>>,
) -> anyhow::Result<()> {
    answer(dialer, node, Door::new(), found_address, true).await
}

/// Run `raise` again after every time it ends, `pause` apart, saying why each time.
#[cfg(any(feature = "tor", test))]
async fn keep_raising<F, Raising>(mut raise: F, pause: Duration) -> anyhow::Result<()>
where
    F: FnMut() -> Raising,
    Raising: Future<Output = anyhow::Result<()>>,
{
    loop {
        if let Err(e) = raise().await {
            aloud_in!(
                "serve-onion-again",
                why = format!("{e:#}"),
                seconds = pause.as_secs()
            );
        }
        tokio::time::sleep(pause).await;
    }
}

/// Wait until `reachable` is done. A `patient` node goes on waiting past `waiting`,
/// saying so once; any other gives up there.
///
/// Arti keeps trying to publish the descriptor for as long as the service runs, so
/// waiting on is trying on: nothing is gained by tearing the service down.
#[cfg(any(feature = "tor", test))]
async fn until_reachable<E>(
    reachable: impl Future<Output = Result<(), E>>,
    waiting: Duration,
    patient: bool,
) -> anyhow::Result<()>
where
    E: std::error::Error + Send + Sync + 'static,
{
    use anyhow::Context as _;
    let mut reachable = std::pin::pin!(reachable);
    match tokio::time::timeout(waiting, &mut reachable).await {
        Ok(done) => return done.with_context(|| words!("serve-onion-waiting")),
        Err(_) if !patient => anyhow::bail!(words!(
            "serve-onion-not-reachable",
            seconds = waiting.as_secs()
        )),
        Err(_) => aloud_in!("serve-onion-still-raising", seconds = waiting.as_secs()),
    }
    reachable
        .await
        .with_context(|| words!("serve-onion-waiting"))
}

/// Publish an onion address and answer every peer that arrives on it.
///
/// `patient` is for a node that answers on a socket as well: see the module comment.
#[cfg(feature = "tor")]
pub(super) async fn answer(
    dialer: Dialer,
    node: Arc<Node>,
    door: Door,
    found_address: watch::Sender<Option<PeerAddress>>,
    patient: bool,
) -> anyhow::Result<()> {
    let client = dialer.tor().await?;
    let mut host = OnionHost::launch(&client, SERVICE_NICKNAME, ONION_PORT)
        .with_context(|| words!("serve-onion-launching"))?;
    aloud_in!("serve-onion-raising");

    // The address is deliberately not shown until here. Handed to a peer before
    // the network holds the descriptor, it produces a connection failure that
    // looks like a bug in one of the two clients and is not one.
    until_reachable(host.wait_until_reachable(), dialer.timeout(), patient).await?;
    let address = PeerAddress::Onion {
        host: host.address()?,
        port: ONION_PORT,
    };
    aloud_in!("serve-onion-unseen", address = address.to_string());
    aloud_in!(
        "serve-onion-invite",
        invitation = Invite::to(address.clone()).to_string()
    );
    // Written after the network holds the descriptor, so nobody is ever sent to an
    // address that does not answer yet.
    let _ = found_address.send(Some(address));

    loop {
        let stream = host
            .accept()
            .await
            .with_context(|| words!("serve-onion-accepting"))?;
        // Through Tor there is no address to show, which is the point of it.
        spawn_exchange(stream, &node, &door, Caller::Unseen);
    }
}

/// Stands in for the onion listener when arti is not built in.
///
/// Refuse, rather than quietly listen on a socket the caller asked not to use.
#[cfg(not(feature = "tor"))]
pub(super) async fn answer(
    _dialer: Dialer,
    _node: Arc<Node>,
    _door: Door,
    _found_address: watch::Sender<Option<PeerAddress>>,
    _patient: bool,
) -> anyhow::Result<()> {
    anyhow::bail!(words!("serve-onion-not-built"))
}

#[cfg(test)]
mod tests;
