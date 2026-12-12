//! Asking one serving node for what it observed (spec/archive.md): a Hello that
//! shows the archive's identity and a Prove that it holds it, then Recent after
//! Recent (or History after History, for one of its kept windows) until the
//! node has no more. A node that does not answer in time, or
//! refuses, is left for others.

use crate::seal::Signer;
use crate::store::Fetched;
use n333_crypto::domain;
use n333_msg::{Hello, History, Observed, Prove, RECENT_PAGE, Recent, SERVED, VERSION, prove_body, window_end};
use n333_run_std::socks::{Via, connect};
use n333_wire::{Caps, Frame, Identity, Kind, LENGTH_LEN, frame_length};
use std::time::Duration;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpStream;

/// How long a node may take to answer one request.
const ANSWER: Duration = Duration::from_secs(15);

/// The most pages taken from one node in a round: far more than a watch table
/// of 3,000 needs, so a node that always says "more" cannot hold the archive.
const MOST_PAGES: usize = 64;

/// Why a node gave nothing (more).
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Failure {
    /// It could not be reached, or did not answer in time.
    Silent,
    /// It answered with a refusal code.
    Refused(u8),
    /// It is of another network or broke the protocol.
    Broken,
}

/// Who the archive is, as its Hello says.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Me {
    pub net: u32,
    pub genesis: Identity,
    pub identity: Identity,
    pub epoch: u64,
}

async fn read_frame(s: &mut TcpStream) -> Option<Frame> {
    let mut prefix = [0u8; LENGTH_LEN];
    s.read_exact(&mut prefix).await.ok()?;
    let mut body = vec![0u8; frame_length(prefix)?];
    s.read_exact(&mut body).await.ok()?;
    Frame::from_bytes(body)
}

/// The next frame of `kind`, skipping the others a node sends on a new
/// connection (its pulls and asks).
pub(crate) async fn next_of(s: &mut TcpStream, kind: Kind) -> Result<Frame, Failure> {
    loop {
        let f = tokio::time::timeout(ANSWER, read_frame(s)).await.map_err(|_| Failure::Silent)?.ok_or(Failure::Silent)?;
        if f.kind == kind.number() {
            return Ok(f);
        }
        if f.kind == Kind::Bye.number() {
            return Err(Failure::Silent);
        }
    }
}

pub(crate) async fn send(s: &mut TcpStream, kind: Kind, body: &impl serde::Serialize) -> Result<(), Failure> {
    s.write_all(&Frame::of(kind.number(), body).to_bytes()).await.map_err(|_| Failure::Silent)
}

/// Connects to the node at `addr`, shows the archive's identity and proves it
/// holds it: a node that has long counted that identity present then serves it
/// from the share fresh identities cannot take (spec/archive.md).
pub(crate) async fn session(addr: &str, via: Via, me: Me, signer: &Signer) -> Result<(TcpStream, Identity), Failure> {
    let mut s = tokio::time::timeout(ANSWER, connect(via, addr)).await.map_err(|_| Failure::Silent)?.map_err(|_| Failure::Silent)?;
    let salt = u8::try_from(me.epoch % 16).unwrap_or(0);
    let hello = Hello { net: me.net, genesis: Some(me.genesis), version: VERSION, caps: Caps::ours(salt), identity: Some(me.identity), epoch: me.epoch };
    send(&mut s, Kind::Hello, &hello).await?;
    let theirs: Hello = next_of(&mut s, Kind::Hello).await?.read().map_err(|_| Failure::Broken)?;
    if theirs.net != me.net || theirs.genesis != Some(me.genesis) {
        return Err(Failure::Broken);
    }
    let server = theirs.identity.ok_or(Failure::Broken)?;
    if let Some((scheme, signature)) = signer.sign(domain::SERVE_PROVE, &me.genesis, &prove_body(&server, me.epoch)) {
        send(&mut s, Kind::Prove, &Prove { epoch: me.epoch, scheme, signature }).await?;
    }
    Ok((s, server))
}

/// Asks the node at `addr` for everything it serves of its attendance window,
/// or with `window` of that kept window. Identities whose document `known`
/// says the archive lacks are asked again with their documents.
pub(crate) async fn fetch(
    addr: &str,
    via: Via,
    me: Me,
    signer: &Signer,
    known: &dyn Fn(&Identity) -> bool,
    window: Option<u64>,
) -> Result<(Identity, Fetched), Failure> {
    let (mut s, server) = session(addr, via, me, signer).await?;
    let mut out = Fetched::default();
    let mut after = None;
    for _ in 0..MOST_PAGES {
        let page = match ask(&mut s, window, after, false).await {
            Ok(p) if p.seen.iter().any(|x| !known(&x.identity)) => ask(&mut s, window, after, true).await,
            other => other,
        };
        // A node that stops partway (its share ran out) still gave what it gave.
        let page = match page {
            Ok(p) => p,
            Err(e) if out.seen.is_empty() => return Err(e),
            Err(_) => break,
        };
        (out.closed, out.ran) = (page.closed, page.ran);
        after = page.seen.last().map(|x| x.identity);
        out.seen.extend(page.seen);
        if !page.more || after.is_none() {
            break;
        }
    }
    let _ = send(&mut s, Kind::Bye, &n333_msg::Bye).await;
    Ok((server, out))
}

async fn ask(s: &mut TcpStream, window: Option<u64>, after: Option<Identity>, documents: bool) -> Result<Observed, Failure> {
    let most = RECENT_PAGE;
    match window {
        None => send(s, Kind::Recent, &Recent { after, most, documents }).await?,
        Some(window) => send(s, Kind::History, &History { window, after, most, documents }).await?,
    }
    let o: Observed = next_of(s, Kind::Observed).await?.read().map_err(|_| Failure::Broken)?;
    if o.refused != SERVED {
        return Err(Failure::Refused(o.refused));
    }
    // A kept window's answer covers exactly that window.
    if window.is_some_and(|w| o.closed != window_end(w))
        || o.seen.windows(2).any(|w| w.first().map(|a| a.identity) >= w.get(1).map(|b| b.identity))
        || o.seen.first().is_some_and(|x| after.is_some_and(|a| x.identity <= a))
    {
        return Err(Failure::Broken);
    }
    Ok(o)
}
