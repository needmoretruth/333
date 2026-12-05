//! Meeting a node behind a router through its door (spec/entry.md section 11):
//! the dialler's side, and the simultaneous open both sides run.
//!
//! A home router lets a TCP segment in only when it answers one that went out.
//! When both sides send their first segment to the address the door saw the
//! other's connection come from, from the port of that connection, each router
//! has seen a segment go out to the other by the time the other's arrives, and
//! the two connects become one connection (RFC 9293's simultaneous open). Both
//! sockets set SO_REUSEADDR and SO_REUSEPORT, so a second connection can leave
//! from the port of the one still open to the door: a router that keeps one
//! outside port per inside port (most do; RFC 4787 asks for it) then shows the
//! same outside port again. A router that picks a new port per destination
//! (symmetric, and some carrier NATs) defeats it unless the other side lets in
//! anything from that address (no NAT, a full-cone or address-restricted one:
//! the listening port then takes the connection); otherwise such a node stays
//! reachable only by its own connections, as before.

use crate::seal::{self, Link, Sealing};
use n333_engine::Seal;
use n333_msg::Punch;
use n333_wire::{Frame, Identity, Kind, decode};
use std::io;
use std::net::SocketAddr;
use std::time::Duration;
use tokio::net::{TcpSocket, TcpStream};
use tokio::time::Instant;

/// How long both sides keep trying to meet: a router that answers the first
/// segment with a reset makes each side try again until the other's has gone out.
pub const MEET_WITHIN: Duration = Duration::from_secs(5);

/// How long one attempt waits: past the first retransmission (one second).
const ATTEMPT: Duration = Duration::from_millis(1500);

/// The pause after a refused attempt.
const AGAIN: Duration = Duration::from_millis(150);

/// How long a dialler waits for the door's answer, and the door for a Punch
/// frame or the end of a connection.
pub(crate) const ANSWER: Duration = Duration::from_secs(5);

/// The largest Punch frame: an identity or an address.
pub(crate) const PUNCH_MAX: usize = 256;

/// A TCP socket at `local` that another connection from the same port may share.
fn shared(local: SocketAddr) -> io::Result<TcpSocket> {
    let s = if local.is_ipv4() { TcpSocket::new_v4()? } else { TcpSocket::new_v6()? };
    s.set_reuseaddr(true)?;
    #[cfg(all(unix, not(any(target_os = "solaris", target_os = "illumos", target_os = "cygwin"))))]
    s.set_reuseport(true)?;
    s.bind(local)?;
    Ok(s)
}

/// Opens a connection to `to` from a port another connection may share later.
///
/// # Errors
/// When the socket cannot be made or the node does not answer within the dial time.
pub async fn connect_shared(to: SocketAddr) -> io::Result<TcpStream> {
    let any: SocketAddr = if to.is_ipv4() { ([0, 0, 0, 0], 0).into() } else { (std::net::Ipv6Addr::UNSPECIFIED, 0).into() };
    tokio::time::timeout(Duration::from_secs(10), shared(any)?.connect(to)).await.map_err(|_| io::Error::from(io::ErrorKind::TimedOut))?
}

/// Opens a connection from port `local` to `remote` while the other side does
/// the same, trying again for [`MEET_WITHIN`] after a refusal or silence. The
/// port also listens meanwhile, for the other side's address only: a segment
/// that arrives between two tries, or from another port of the other side's
/// router (a symmetric NAT reaching a node with no NAT or a full-cone one),
/// becomes the connection instead of being refused.
///
/// # Errors
/// When no attempt met the other side in time.
pub async fn meet(local: SocketAddr, remote: SocketAddr) -> io::Result<TcpStream> {
    let until = Instant::now() + MEET_WITHIN;
    let bind: SocketAddr = (if local.is_ipv4() { std::net::IpAddr::from([0, 0, 0, 0]) } else { std::net::Ipv6Addr::UNSPECIFIED.into() }, local.port()).into();
    let listener = shared(bind).and_then(|s| s.listen(4)).ok();
    loop {
        let left = until.saturating_duration_since(Instant::now());
        if left.is_zero() {
            return Err(io::ErrorKind::TimedOut.into());
        }
        let attempt = async {
            match tokio::time::timeout(left.min(ATTEMPT), shared(bind)?.connect(remote)).await {
                Ok(Ok(s)) => io::Result::Ok(Some(s)),
                Ok(Err(_)) => {
                    tokio::time::sleep(AGAIN.min(left)).await;
                    Ok(None)
                }
                Err(_) => Ok(None),
            }
        };
        tokio::select! {
            s = attempt => if let Some(s) = s? { return Ok(s) },
            s = from(listener.as_ref(), remote) => return Ok(s),
        }
    }
}

/// The next connection `listener` takes from `remote`'s address (any port);
/// never, without a listener.
async fn from(listener: Option<&tokio::net::TcpListener>, remote: SocketAddr) -> TcpStream {
    let Some(l) = listener else { return std::future::pending().await };
    loop {
        if let Ok((s, at)) = l.accept().await
            && at.ip() == remote.ip()
        {
            return s;
        }
    }
}

/// Reads one Punch frame from a plain-or-sealed connection.
pub(crate) async fn read_punch(source: &mut crate::net::Source, wait: Duration) -> Option<Punch> {
    let f = source.read_frame(PUNCH_MAX, wait).await.ok()?;
    (f.kind == Kind::Punch.number()).then(|| decode(&f.body).ok()).flatten()
}

/// The frame of `p`.
pub(crate) fn frame(p: &Punch) -> Frame {
    Frame::of(Kind::Punch.number(), p)
}

/// Meets `target` through its door at `door`: asks the node there to introduce
/// this one, dials the address it gives from the port the door saw, and seals the
/// connection as `seal` says (the key the target's record names). `None` when the
/// door holds no such door, or the routers did not let the two connects meet.
pub(crate) async fn through(door: &str, target: Identity, seal: Seal, sealing: &Sealing) -> Option<Link> {
    let started = Instant::now();
    let to: SocketAddr = door.parse().ok()?;
    let stream = connect_shared(to).await.ok()?;
    let local = stream.local_addr().ok()?;
    // The door itself: its key is not in the target's record, so take the one it shows.
    let mut open = crate::net::Open::from(seal::dial_on(stream, door, Seal::Unknown, sealing).await?);
    open.send(&frame(&Punch::Ask(target))).await.ok()?;
    let Some(Punch::Dial(there)) = read_punch(&mut open.source, ANSWER).await else {
        println!("{} punch {} through {door}: no door there", crate::node::unix_now(), short(&target));
        return None;
    };
    let remote: SocketAddr = there.parse().ok()?;
    let met = meet(local, remote).await;
    // The connection to the door kept this port's mapping in the router until now.
    drop(open);
    let ms = started.elapsed().as_millis();
    let Ok(s) = met else {
        println!("{} punch {} through {door}: no meeting after {ms} ms", crate::node::unix_now(), short(&target));
        return None;
    };
    println!("{} punch {} through {door}: met at {there} in {ms} ms", crate::node::unix_now(), short(&target));
    seal::dial_on(s, &there, seal, sealing).await
}

/// The first characters of an identity's text, for the log.
fn short(id: &Identity) -> String {
    id.text().chars().take(12).collect()
}
