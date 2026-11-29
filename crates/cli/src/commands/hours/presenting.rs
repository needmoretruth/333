//! Going to whoever was drawn to ask this node, when they cannot be counted on to come.
//!
//! The other side of [`super::asking::ask_those_drawn`]. It is not a workaround. The
//! draw takes the epoch, the prover's key and the candidate's key and nothing else, so
//! this node can work out which of us were drawn to ask it as exactly as they can, and
//! once the connection is open, the question travels down it in the ordinary direction.
//!
//! Nothing is claimed by arriving. A verifier that was not drawn, or that has already
//! asked this epoch, says nothing and hangs up, and the statement a verifier that was
//! drawn ends up publishing is the one it would have published had it dialled.

use anyhow::Context as _;
use n333_core::presenting::Presenting;
use n333_core::{Epoch, draw};
use n333_net::PeerAddress;

use super::asking::{ROUND_TIMEOUT, within};
use crate::dial::{Dialer, Kind, Standing};
use crate::node::Node;

/// Go to every drawn verifier that will not come here.
///
/// A node with no address a stranger can dial goes to all of them. A node known by an
/// onion address goes to those known by a plain one, which may not run Tor and so may
/// not come. A node known by a plain address goes to nobody: everybody reaches it.
pub(super) async fn present_myself(node: &Node, dialer: &Dialer, standing: Standing, now: Epoch) {
    let pool = node.pool().await;
    let me = node.identity().public_key();
    // Everybody who may ask this node, which in the changeover includes whoever the
    // roll alone would have drawn: a verifier still on that build is waiting for it.
    let drawn: Vec<_> = pool
        .everyone()
        .filter(|verifier| **verifier != me)
        .filter(|verifier| draw::may_ask(now, &me, verifier, &pool))
        .copied()
        .collect();
    let mut going = Vec::new();
    for verifier in drawn {
        let address = node.address_of(&verifier).await;
        if goes_to(standing, address.as_deref()) {
            going.push(address);
        }
    }
    if going.is_empty() {
        return;
    }
    // A node still finding out whether it can be reached says neither: both would be
    // a claim about it that nobody has checked yet.
    if standing.nobody_can_come() {
        aloud_in!("hours-asking-going", drawn = going.len());
    } else if standing.published.is_some() {
        aloud_in!("hours-asking-going-to-plain", drawn = going.len());
    }
    for address in going {
        let Some(address) = address else {
            aloud_in!("hours-asking-unknown-drawn-by");
            continue;
        };
        if let Err(e) = present_to(node, dialer, &address, now).await {
            aloud_in!(
                "hours-asking-unasked",
                epoch = now.0,
                why = format!("{e:#}")
            );
        }
    }
}

/// Whether to go to a verifier at `address`.
///
/// One nobody has said the whereabouts of is counted only by a node nobody can come
/// to, so that it says it could not go; for any other node it is one that comes.
/// An address this build cannot read goes on, to be reported where it fails.
fn goes_to(standing: Standing, address: Option<&str>) -> bool {
    let Some(address) = address else {
        return standing.nobody_can_come();
    };
    address
        .parse::<PeerAddress>()
        .ok()
        .is_none_or(|known| standing.presenting_to(Kind::of(&known)).is_some())
}

/// Arrive, say what for, and answer if there is a question waiting.
async fn present_to(node: &Node, dialer: &Dialer, address: &str, now: Epoch) -> anyhow::Result<()> {
    let address: PeerAddress = address
        .parse()
        .with_context(|| words!("hours-asking-reading-address"))?;
    let mut stream = tokio::time::timeout(ROUND_TIMEOUT, dialer.dial(&address))
        .await
        .map_err(|_| {
            let what = words!("hours-asking-did-not-answer", address = address.to_string());
            within(&what, ROUND_TIMEOUT)
        })??;
    tokio::time::timeout(
        ROUND_TIMEOUT,
        n333_net::initiate(&mut stream, node.identity()),
    )
    .await
    .map_err(|_| {
        let what = words!("hours-asking-did-not-finish", address = address.to_string());
        within(&what, ROUND_TIMEOUT)
    })?
    .with_context(|| words!("hours-asking-exchanging-heartbeats"))?;

    let frame = Presenting::of(node.identity(), now)
        .seal(node.identity())
        .with_context(|| words!("hours-asking-sealing-presenting"))?;
    n333_net::frame::write_frame(&mut stream, &frame)
        .await
        .with_context(|| words!("hours-asking-saying-what-for"))?;

    // A verifier that was not drawn hangs up, and that is this node reading `None`. It
    // is the ordinary outcome and not a failure of anything.
    let Some(question) = tokio::time::timeout(
        ROUND_TIMEOUT,
        n333_net::liveness::take_question(&mut stream),
    )
    .await
    .map_err(|_| {
        let what = words!("hours-asking-neither", address = address.to_string());
        within(&what, ROUND_TIMEOUT)
    })??
    else {
        return Ok(());
    };
    crate::commands::serve::answering::be_asked(&mut stream, node, question).await
}
