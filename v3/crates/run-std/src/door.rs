//! Doors (spec/entry.md section 11), both sides of the held connection.
//!
//! A node others can dial holds doors: a node behind a router that opened no port
//! connects to it and sends Punch::Hold; the connection stays open with TCP
//! keepalives, so the router keeps its mapping. When a dialler sends Punch::Ask
//! for that identity, the door node sends each side the address it saw the
//! other's connection come from (Punch::Dial), and both open a connection to it
//! at once (`crate::punch::meet`). The door node learns nothing it did not see
//! anyway: both addresses are the ones their connections came from.
//!
//! A node behind a router opens one door, at a node its records say can be
//! dialled, and states that node's address in its record (`crate::reach`).

use crate::net::{self, Open};
use crate::node::{Input, unix_now};
use crate::punch::{self, ANSWER, read_punch};
use crate::seal::{self, Sealing};
use n333_engine::Seal;
use n333_msg::Punch;
use n333_wire::Identity;
use socket2::{SockRef, TcpKeepalive};
use std::collections::HashMap;
use std::net::{IpAddr, SocketAddr};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use tokio::net::TcpStream;
use tokio::sync::mpsc::{UnboundedSender, unbounded_channel};
use tokio::sync::oneshot;

/// The most doors one node holds: each is a socket and a task.
const MAX_DOORS: usize = 64;

/// The most doors held for one identity (from different addresses: a new Hold
/// from the address of an old one replaces it, which a restart leaves behind).
const PER_IDENTITY: usize = 2;

/// The most introductions one address may ask for in a minute, and the most
/// dials one door passes on in a minute: what a stranger can make two nodes send.
const PER_MINUTE: u32 = 30;

/// How long a held connection may stay silent before the end that opened it
/// probes it: home routers forget an idle TCP mapping after an hour or so (half
/// of those measured by Hätönen et al., IMC 2010, kept one under the two hours
/// RFC 5382 asks for; some far less). 4 minutes keeps all but the most forgetful.
const KEEPALIVE: Duration = Duration::from_secs(240);

/// The door node's own probe time: later than the other end's, so while that
/// end probes, the door node's timer never fires (any segment resets it).
const KEEPALIVE_DOOR: Duration = Duration::from_secs(600);

/// How long a held connection may be silent between frames: keepalives end a
/// dead one long before.
const HELD: Duration = Duration::from_secs(365 * 24 * 3600);

/// Turns on TCP keepalive on `s`: probes after `idle`, then every 30 seconds
/// until the system's count of unanswered probes (9 on Linux) calls it dead.
pub(crate) fn keepalive(s: &TcpStream, idle: Duration) {
    let k = TcpKeepalive::new().with_time(idle);
    #[cfg(any(target_os = "linux", target_os = "android", target_os = "macos", target_os = "ios", target_os = "freebsd", target_os = "windows"))]
    let k = k.with_interval(Duration::from_secs(30));
    let _ = SockRef::from(s).set_tcp_keepalive(&k);
}

/// One door held here.
struct Held {
    number: u64,
    identity: Identity,
    from: SocketAddr,
    tell: UnboundedSender<String>,
}

#[derive(Default)]
struct Table {
    /// Whether this node holds doors now: it can be dialled at an address of its own, and no Tor transport runs.
    open: bool,
    held: Vec<Held>,
    next: u64,
    /// Introductions asked by address in the current minute.
    asks: HashMap<IpAddr, (Instant, u32)>,
}

/// The doors this node holds for others.
#[derive(Default)]
pub(crate) struct Doors(Mutex<Table>);

impl Doors {
    fn table(&self) -> Option<std::sync::MutexGuard<'_, Table>> {
        self.0.lock().ok()
    }

    /// Whether this node holds doors from now on (a node that cannot be dialled
    /// at an address of its own, or runs through Tor, does not).
    pub(crate) fn set_open(&self, open: bool) {
        if let Some(mut t) = self.table() {
            t.open = open;
            if !open {
                t.held.clear();
            }
        }
    }

    /// How many doors are held.
    pub(crate) fn count(&self) -> usize {
        self.table().map_or(0, |t| t.held.len())
    }

    /// Serves a connection whose first frame is a Punch frame.
    pub(crate) async fn serve(&self, mut open: Open) {
        let first = open.first.take().and_then(|f| n333_wire::decode::<Punch>(&f.body).ok());
        let Some(from) = open.peer else { return };
        match first {
            Some(Punch::Hold(identity)) => self.hold(open, identity, from).await,
            Some(Punch::Ask(identity)) => self.introduce(open, identity, from).await,
            _ => {}
        }
    }

    /// Takes a door for `identity` and keeps it until either end closes it.
    async fn hold(&self, mut open: Open, identity: Identity, from: SocketAddr) {
        let (tell, mut told) = unbounded_channel::<String>();
        let taken = self.table().and_then(|mut t| {
            t.held.retain(|h| !(h.identity == identity && h.from.ip() == from.ip()));
            if !t.open || t.held.len() >= MAX_DOORS || t.held.iter().filter(|h| h.identity == identity).count() >= PER_IDENTITY {
                return None;
            }
            t.next += 1;
            let number = t.next;
            t.held.push(Held { number, identity, from, tell });
            Some(number)
        });
        let Some(number) = taken else {
            let _ = open.send(&punch::frame(&Punch::Shut)).await;
            return;
        };
        keepalive(open.w.as_ref(), KEEPALIVE_DOOR);
        if open.send(&punch::frame(&Punch::Open(from.to_string()))).await.is_ok() {
            // The reader only notices the end; the other end sends nothing more.
            let (ended, mut end) = oneshot::channel::<()>();
            let mut source = open.source;
            tokio::spawn(async move {
                while source.read_frame(punch::PUNCH_MAX, HELD).await.is_ok() {}
                let _ = ended.send(());
            });
            let mut w = (open.w, open.sealer);
            loop {
                tokio::select! {
                    addr = told.recv() => match addr {
                        Some(a) => {
                            let bytes = punch::frame(&Punch::Dial(a)).to_bytes();
                            if net::write_out(&mut w.0, w.1.as_mut(), &bytes).await.is_err() {
                                break;
                            }
                        }
                        None => break,
                    },
                    _ = &mut end => break,
                }
            }
        }
        if let Some(mut t) = self.table() {
            t.held.retain(|h| h.number != number);
        }
    }

    /// Introduces the dialler at `from` to `identity`, if a door is held for it.
    async fn introduce(&self, mut open: Open, identity: Identity, from: SocketAddr) {
        let there = {
            let Some(mut t) = self.table() else { return };
            let now = Instant::now();
            let n = t.asks.entry(from.ip()).or_insert((now, 0));
            if now.duration_since(n.0) >= Duration::from_secs(60) {
                *n = (now, 0);
            }
            n.1 += 1;
            let allowed = n.1 <= PER_MINUTE;
            t.asks.retain(|_, (since, _)| now.duration_since(*since) < Duration::from_secs(60));
            let doors: Vec<&Held> = t.held.iter().filter(|h| h.identity == identity && allowed).collect();
            for h in &doors {
                let _ = h.tell.send(from.to_string());
            }
            doors.first().map(|h| h.from)
        };
        let answer = there.map_or(Punch::Shut, |a| Punch::Dial(a.to_string()));
        if open.send(&punch::frame(&answer)).await.is_ok() {
            // Until the dialler is done with the port (it closes), or a while.
            let _ = open.source.read_frame(punch::PUNCH_MAX, ANSWER).await;
        }
    }
}

/// What the loop hears of this node's own door.
#[derive(Debug)]
pub(crate) enum Event {
    /// The door at this address is open.
    Open(String),
    /// The door at this address closed, or never opened.
    Shut(String),
}

/// Opens this node's door at `addr` (whose record names `key`) for identity
/// `me`, and keeps it until it closes or `stop` fires; each Punch::Dial on it
/// becomes a connection met from the door's port and handed to the loop like one
/// accepted.
pub(crate) async fn open_door(addr: String, key: Option<[u8; 32]>, me: Identity, ctx: Ctx, stop: oneshot::Receiver<()>) {
    let opened = async {
        let stream = punch::connect_shared(addr.parse().ok()?).await.ok()?;
        keepalive(&stream, KEEPALIVE);
        let local = stream.local_addr().ok()?;
        let link = seal::dial_on(stream, &addr, key.map_or(Seal::Plain, Seal::Key), &ctx.sealing).await?;
        let mut open = Open::from(link);
        open.send(&punch::frame(&Punch::Hold(me))).await.ok()?;
        match read_punch(&mut open.source, ANSWER).await {
            Some(Punch::Open(seen)) => Some((open, local, seen)),
            _ => None,
        }
    };
    let Some((mut open, local, seen)) = opened.await else {
        let _ = ctx.to_node.send(Input::Door(Event::Shut(addr)));
        return;
    };
    n333_modkit::outln!("{} door open at {addr}, seen from {seen}", unix_now());
    let _ = ctx.to_node.send(Input::Door(Event::Open(addr.clone())));
    let mut stop = stop;
    let (mut minute, mut dials) = (Instant::now(), 0u32);
    loop {
        let p = tokio::select! {
            p = read_punch(&mut open.source, HELD) => p,
            _ = &mut stop => break,
        };
        let Some(p) = p else { break };
        let Punch::Dial(there) = p else { continue };
        if minute.elapsed() >= Duration::from_secs(60) {
            (minute, dials) = (Instant::now(), 0);
        }
        dials += 1;
        if let (true, Ok(remote)) = (dials <= PER_MINUTE, there.parse::<SocketAddr>()) {
            tokio::spawn(answer(local, remote, ctx.clone()));
        }
    }
    n333_modkit::outln!("{} door at {addr} closed", unix_now());
    let _ = ctx.to_node.send(Input::Door(Event::Shut(addr)));
}

/// Meets a dialler the door introduced, and takes its connection like one accepted.
async fn answer(local: SocketAddr, remote: SocketAddr, ctx: Ctx) {
    let t = Instant::now();
    match punch::meet(local, remote).await {
        Ok(s) => {
            n333_modkit::outln!("{} punch from {remote}: met in {} ms", unix_now(), t.elapsed().as_millis());
            net::accepted(s, ctx.sealing, ctx.to_node, ctx.doors);
        }
        Err(_) => n333_modkit::outln!("{} punch from {remote}: no meeting after {} ms", unix_now(), t.elapsed().as_millis()),
    }
}

/// What a door's tasks need of the node.
#[derive(Clone)]
pub(crate) struct Ctx {
    pub sealing: Arc<Sealing>,
    pub to_node: UnboundedSender<Input>,
    pub doors: Arc<Doors>,
}
