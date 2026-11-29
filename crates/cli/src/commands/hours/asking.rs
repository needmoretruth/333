//! Talking to the other nodes, once an epoch: trading what each of us knows, and
//! putting the question to whoever this node was drawn to ask.
//!
//! Both steps are bounded in the same two ways, because both of them can be made slow
//! by peers this node has no control over: rounds run concurrently, and the whole step
//! has a deadline. A node that spends its epoch dialling has not kept the hours, it has
//! only been busy.
//!
//! Which peers are dialled at all is [`Standing`]'s to say. A node that does not run
//! Tor leaves onion addresses to come to it, rather than start Tor to go to them.

use std::time::Duration;

use anyhow::Context as _;
use futures::StreamExt as _;
use n333_core::challenge::RESPONSE_WINDOW_SECONDS;
use n333_core::{Epoch, draw};
use n333_net::{PeerAddress, gossip, liveness};

use crate::dial::{Dialer, Kind, Standing};
use crate::node::Node;

/// How long one round with one peer may take.
///
/// The response window is what the protocol allows a node to answer within, so this
/// node stops waiting when the answer would no longer count anyway. Over Tor a round
/// can genuinely take tens of seconds, which is why the window is minutes.
pub(super) const ROUND_TIMEOUT: Duration = Duration::from_secs(RESPONSE_WINDOW_SECONDS);

/// How much of an epoch may go on trading statements before the rest of the hours run.
///
/// A third. The questions this node was drawn to put are what its neighbours are
/// waiting on, and they must not be reached only after every dead address in the
/// directory has been dialled to its own timeout. A node that runs out of budget says
/// so and goes on; it does not skip the epoch.
const TRADING_BUDGET: Duration = Duration::from_secs(n333_core::EPOCH_SECONDS / 3);

/// How many peers to speak to at once.
///
/// Enough that a directory of dead addresses costs one round rather than a hundred, and
/// small enough that a node on a domestic connection is not opening more sockets than
/// it has any use for. Over Tor each one is a circuit.
const AT_ONCE: usize = 16;

/// Trade statements with every node this one knows how to reach.
///
/// Every one of them, not a sample: at this cadence a node with a thousand neighbours
/// opens three connections a minute, and choosing a few would mean choosing, which
/// means a rule about whom to prefer, which is a thing this protocol does not have.
/// The only ones left out are those `standing` has no road to, and they trade with
/// this node by dialling it.
pub(super) async fn trade_news(node: &Node, dialer: &Dialer, standing: Standing, now: Epoch) {
    let mine = match node.tidings(now).await {
        Ok(mine) => mine,
        Err(e) => {
            aloud_in!("hours-asking-failed-gathering", why = format!("{e:#}"));
            return;
        }
    };
    crate::commands::report_left_behind(&mine);

    let (addresses, left) = with_a_road(standing, node.where_others_are().await);
    if left {
        aloud_in!("hours-asking-not-trading-unseen");
    }
    if addresses.is_empty() {
        return;
    }
    // Before the rounds, not inside one: a round is bounded by the response window and
    // a bootstrap is allowed longer than that, so paying for it inside a round means
    // giving up on a peer for being slow when what was slow was this node starting.
    dialer.wake_for(standing, &addresses).await;
    // Concurrently and under a deadline, because the alternative is a node that spends
    // its whole epoch dialling. A hundred and twelve addresses nobody answers, one after
    // another at three minutes each, is longer than an epoch — the questions this node
    // was drawn to put would never be reached, and everyone waiting on them would lose
    // that epoch too.
    let mine = &mine.frames;
    // Borrowed rather than spawned: these all belong to this one step and none of them
    // outlives it, so there is nothing here that needs its own lifetime.
    let round = futures::stream::iter(addresses)
        .map(|address| async move {
            match trade_with(node, dialer, &address, now, mine).await {
                Ok(heard) => crate::commands::report_heard(&heard),
                Err(e) => aloud_in!(
                    "hours-asking-quiet",
                    address = &address,
                    why = format!("{e:#}")
                ),
            }
        })
        .buffer_unordered(AT_ONCE)
        .collect::<()>();
    if tokio::time::timeout(TRADING_BUDGET, round).await.is_err() {
        aloud_in!(
            "hours-asking-unended",
            time = super::minutes(TRADING_BUDGET)
        );
    }
}

/// The addresses `standing` has a road to, and whether any were left out.
///
/// One this build cannot read is kept, so that the round says what is wrong with it.
fn with_a_road(standing: Standing, addresses: Vec<String>) -> (Vec<String>, bool) {
    let (kept, left): (Vec<String>, Vec<String>) = addresses.into_iter().partition(|address| {
        address
            .parse::<PeerAddress>()
            .ok()
            .is_none_or(|known| standing.road_to(Kind::of(&known)).is_some())
    });
    (kept, !left.is_empty())
}

/// Trade with one address now, without waiting for the next epoch.
///
/// For a node that has just turned up on this network. The hours come round every 333
/// minutes, and a person who starts a second node in the same house and watches
/// nothing happen for five hours has been told, correctly, that nothing is happening.
pub(crate) async fn trade_at_once(node: &Node, dialer: &Dialer, address: &str) -> bool {
    let now = Epoch::now();
    let mine = match node.tidings(now).await {
        Ok(mine) => mine,
        Err(e) => {
            aloud_in!("hours-asking-failed-gathering", why = format!("{e:#}"));
            return false;
        }
    };
    match trade_with(node, dialer, address, now, &mine.frames).await {
        Ok(heard) => {
            crate::commands::report_heard(&heard);
            true
        }
        Err(e) => {
            aloud_in!(
                "hours-asking-quiet",
                address = address,
                why = format!("{e:#}")
            );
            false
        }
    }
}

/// One round with one node: greet, trade, file whatever came back.
async fn trade_with(
    node: &Node,
    dialer: &Dialer,
    address: &str,
    now: Epoch,
    mine: &[Vec<u8>],
) -> anyhow::Result<crate::node::Heard> {
    let typed = address;
    let address: PeerAddress = address
        .parse()
        .with_context(|| words!("hours-asking-reading-address"))?;
    let (teller, theirs) = tokio::time::timeout(ROUND_TIMEOUT, async {
        let mut stream = dialer.dial(&address).await?;
        let exchange = n333_net::initiate(&mut stream, node.identity())
            .await
            .with_context(|| words!("hours-asking-exchanging-heartbeats"))?;
        let theirs = gossip::tell(&mut stream, node.identity(), now, mine)
            .await
            .with_context(|| words!("hours-asking-trading"))?;
        anyhow::Ok((exchange.peer.node_id, theirs))
    })
    .await
    .map_err(|_| within(&words!("hours-asking-no-answer"), ROUND_TIMEOUT))??;
    node.answered_at(typed, teller).await;
    let from = crate::node::sources::Source::Peer {
        name: teller.to_string(),
    };
    node.hear(&theirs, now, &from).await
}

/// Ask everybody this node was drawn to ask this epoch.
///
/// Once each: one that came here first to be asked has been, and a prover known by an
/// onion address, to a node that does not run Tor, comes here instead.
pub(super) async fn ask_those_drawn(node: &Node, dialer: &Dialer, standing: Standing, now: Epoch) {
    let pool = node.pool().await;
    let me = node.identity().public_key();
    // Provers are read off the roll alone. A founder is drawn to ask and is never
    // asked: it is on no roll, so it is nobody's prover.
    let asked: Vec<_> = pool
        .members()
        .iter()
        .filter(|peer| **peer != me)
        .filter(|peer| draw::is_entitled(now, peer, &me, &pool))
        .copied()
        .collect();
    if asked.is_empty() {
        return;
    }
    // Said out loud because from the outside being drawn looks like a chore the client
    // performs, and it is the one moment in an epoch where this node is doing something
    // nobody, including this node, chose.
    aloud_in!("hours-asking-drawn", epoch = now.0, asked = asked.len());

    for peer in asked {
        if node.witnessed_in(now, &peer).await {
            continue;
        }
        let Some(address) = node.address_of(&peer).await else {
            // Drawn to ask somebody nobody has said the whereabouts of. Not their
            // fault and not a silence worth publishing: this node simply cannot ask.
            aloud_in!("hours-asking-unknown-drawn-to-ask");
            continue;
        };
        if let Ok(known) = address.parse::<PeerAddress>()
            && standing.road_to(Kind::of(&known)).is_none()
        {
            aloud_in!("hours-asking-waiting-for", epoch = now.0);
            continue;
        }
        if let Err(e) = ask_one(node, dialer, &address, peer, now).await {
            aloud_in!(
                "hours-asking-unheard",
                epoch = now.0,
                why = format!("{e:#}")
            );
        }
    }
}

/// One round with one node: greet, ask, and say what came of it either way.
///
/// BOTH OUTCOMES ARE PUBLISHED. A verifier that simply gave up when nobody answered
/// would leave no trace of having asked, and absence would be a thing that no node ever
/// said out loud — which would make the two-thirds rule unable to bind on anybody, for
/// ever. So silence is signed for too, and it is deliberately the weaker statement: it
/// carries no signature from the node it is about, because silence cannot be signed.
async fn ask_one(
    node: &Node,
    dialer: &Dialer,
    address: &str,
    peer: [u8; 32],
    now: Epoch,
) -> anyhow::Result<()> {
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

    // From here on the peer has been reached, so silence is the peer's silence and not
    // the road's. Everything before this point says nothing about anybody and is
    // reported without a statement being made.
    let question = liveness::put(&mut stream, node.identity(), peer, now)
        .await
        .with_context(|| words!("hours-asking-putting"))?;
    match tokio::time::timeout(ROUND_TIMEOUT, question.hear(&mut stream, node.identity())).await {
        Ok(Ok(witnessed)) => {
            aloud_in!(
                "hours-asking-witness",
                epoch = now.0,
                prover = witnessed.exchange.answer.prover.to_string()
            );
            node.keep(now, &witnessed.attestation).await
        }
        // The whole of it: the outermost sentence of a liveness failure is only which
        // part of the exchange it was in.
        Ok(Err(e)) => {
            unanswered(
                node,
                &question,
                now,
                &format!("{:#}", anyhow::Error::new(e)),
            )
            .await
        }
        Err(_elapsed) => {
            unanswered(
                node,
                &question,
                now,
                &words!(
                    "hours-asking-nothing-within",
                    seconds = ROUND_TIMEOUT.as_secs()
                ),
            )
            .await
        }
    }
}

/// Publish and keep the statement that says nobody answered.
async fn unanswered(
    node: &Node,
    question: &liveness::Question,
    now: Epoch,
    why: &str,
) -> anyhow::Result<()> {
    let sealed = question
        .unanswered(node.identity())
        .with_context(|| words!("hours-asking-sealing-silence"))?;
    aloud_in!("hours-asking-silence", epoch = now.0, why = why);
    node.keep(now, &question.frame).await?;
    node.keep(now, &sealed).await
}

/// A deadline that passed, said as what did not happen and how long it was given.
///
/// The deadline's own words are "deadline has elapsed", which says the same thing again
/// and not how long.
pub(super) fn within(what: &str, deadline: Duration) -> anyhow::Error {
    anyhow::anyhow!(words!(
        "hours-asking-within",
        what = what,
        seconds = deadline.as_secs()
    ))
}

#[cfg(test)]
mod tests;
