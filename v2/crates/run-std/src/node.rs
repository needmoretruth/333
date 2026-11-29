//! The node's single loop: the clock, the sockets and the local API feed the
//! engine, and the engine's commands go back out.

use crate::control;
use crate::entry::Sources;
use crate::home::Home;
use crate::net::{self, Out};
use n333_engine::{Command, Config, ConnId, Engine, JoinFailure, Local, Platform};
use n333_store_fs::FsJournal;
use n333_wire::{Frame, Identity};
use std::collections::BTreeMap;
use std::io;
use std::net::SocketAddr;
use std::time::{Duration, SystemTime, UNIX_EPOCH};
use tokio::net::{TcpListener, TcpStream};
use tokio::sync::mpsc::{UnboundedSender, unbounded_channel};
use tokio::sync::oneshot;

/// Randomness from the operating system; the real signature scheme.
#[derive(Debug, Default)]
pub struct OsPlatform;

impl Platform for OsPlatform {
    fn random(&mut self) -> [u8; 32] {
        let mut b = [0u8; 32];
        // The operating system's generator does not fail on the systems the nano
        // edition runs on; if it ever did, signing with these bytes would still be
        // safe (SLH-DSA's randomizer is optional), and the peer picks merely repeat.
        let _ = getrandom::fill(&mut b);
        b
    }
}

/// The genesis of the main network, once it opens. Until then a program joins the
/// network its contact names, or makes its own with `begin`. Owner's choice; FROZEN
/// once set: a program for one genesis refuses every other.
pub const PINNED_GENESIS: Option<Identity> = None;

/// A node over files.
pub type Node = Engine<FsJournal, OsPlatform>;

/// What reaches the loop.
#[derive(Debug)]
pub(crate) enum Input {
    Accepted(TcpStream),
    Connected(ConnId, TcpStream),
    /// A frame, holding its share of the read budget until it is handled.
    Frame(ConnId, Frame, net::Held),
    /// A writer wrote everything it was given.
    Flushed(ConnId),
    Closed(ConnId),
    Failed(ConnId),
    Control(String, oneshot::Sender<String>),
    Entry(crate::entry::Arrival),
}

/// Unix time now.
#[must_use]
pub fn unix_now() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_secs())
}

/// Opens the engine of a home with all its identities.
///
/// # Errors
/// When the home cannot be read.
pub fn open(home: &Home) -> io::Result<Node> {
    let s = home.settings()?;
    let pinned = s.pinned.iter().filter_map(|p| Identity::parse(p)).collect();
    let mut cfg = Config::new(s.net, s.listen.clone(), s.height);
    cfg.pinned = pinned;
    cfg.watch = s.watch;
    cfg.inherit_age = s.inherit_age;
    cfg.neighbours = s.neighbours;
    cfg.genesis = s.genesis.as_deref().and_then(Identity::parse).or(PINNED_GENESIS);
    let mut engine = Engine::new(cfg, FsJournal::open(&home.journal())?, OsPlatform, unix_now());
    for (seed, inc) in home.identities()? {
        engine.add_local(Local::open(seed, inc).ok_or(io::ErrorKind::InvalidData)?);
    }
    Ok(engine)
}

/// The answer to `status` in the local API.
#[must_use]
pub fn status_lines(engine: &Node) -> String {
    let s = engine.status();
    let mut out = format!("now {}\nepoch {}\nnet {}\n", s.now, s.epoch, s.net);
    out.push_str(&format!("genesis {}\nactive {}\nwatched {}\nlimit {}\n", s.genesis.map_or("-".into(), |g| g.text()), s.active, s.watched, s.limit));
    out.push_str(&format!("file {}\njoining {}\nbytes-per-identity {}\n", u8::from(s.file), u8::from(s.joining), s.bytes_per_identity));
    if let Some(r) = s.refused {
        let why = match r {
            JoinFailure::Pin => "pin",
            JoinFailure::Genesis => "genesis",
            JoinFailure::NoNetwork => "no-network",
        };
        out.push_str(&format!("refused {why}\n"));
    }
    out.push_str(&format!("neighbours {}\ndht-nodes {}\n", s.neighbours.len(), s.dht_nodes));
    out.push_str(&format!("estimate {}\nheld {}\nexact {}\n", s.estimate.present, s.estimate.held, u8::from(s.estimate.exact)));
    for (source, n) in &s.first_contacts {
        out.push_str(&format!("first-contacts {} {n}\n", format!("{source:?}").to_lowercase()));
    }
    for m in &s.identities {
        out.push_str(&format!(
            "identity {} local={} seen={} present={} absent={} standing={} now={} reachable={} duplicity={}\n",
            m.id.text(),
            u8::from(m.local),
            m.seen_for,
            m.present,
            m.absent,
            u8::from(m.standing),
            u8::from(m.now),
            u8::from(m.reachable),
            u8::from(m.duplicity)
        ));
    }
    out
}

/// The invitation others join with: the first 16 characters of this node's first
/// identity and its address. `None` behind a router (nobody could dial it).
#[must_use]
pub fn invite(engine: &Node, listen: Option<&str>) -> Option<String> {
    let id = engine.locals().first()?.id.text();
    Some(format!("{}@{}", id.get(..16)?, listen?))
}

/// Runs a node until it is told to stop.
///
/// # Errors
/// When the home cannot be read or the sockets cannot be opened.
pub async fn run(home: Home) -> io::Result<()> {
    let settings = home.settings()?;
    let mut engine = open(&home)?;
    if let Some(j) = settings.join.as_deref().filter(|_| engine.genesis().is_none()) {
        let (pin, addr) = j.split_once('@').ok_or(io::ErrorKind::InvalidInput)?;
        engine.join(addr.to_string(), pin.to_string());
    }
    let (tx, mut rx) = unbounded_channel::<Input>();
    if let Some(l) = &settings.listen {
        let addr: SocketAddr = l.parse().map_err(|_| io::ErrorKind::InvalidInput)?;
        let listener = TcpListener::bind(addr).await?;
        let tx = tx.clone();
        tokio::spawn(async move {
            while let Ok((s, _)) = listener.accept().await {
                if tx.send(Input::Accepted(s)).is_err() {
                    return;
                }
            }
        });
    }
    control::serve(&home.control(), tx.clone())?;
    let mut sources = Sources::start(&settings, &mut engine, &tx);
    let mut writers: BTreeMap<ConnId, UnboundedSender<Out>> = BTreeMap::new();
    let budget = net::Budget::new();
    let mut tick = tokio::time::interval(Duration::from_millis(500));
    loop {
        let stop = tokio::select! {
            _ = tick.tick() => {
                engine.tick(unix_now());
                sources.due(&engine, &tx);
                false
            }
            Some(input) = rx.recv() => match input {
                Input::Entry(a) => { sources.arrived(&mut engine, a); false }
                other => handle(&mut engine, &settings.listen, &mut writers, (&tx, &budget), other),
            },
        };
        for c in engine.drain() {
            apply(&mut engine, &mut writers, &tx, c);
        }
        if stop {
            // Let the local API task write "stopping" before the runtime goes away;
            // otherwise the client sees a closed socket and reports the node as not running.
            tokio::time::sleep(Duration::from_millis(200)).await;
            let _ = std::fs::remove_file(home.control());
            return Ok(());
        }
    }
}

/// Handles one input; true when the node is to stop.
fn handle(
    engine: &mut Node,
    listen: &Option<String>,
    writers: &mut BTreeMap<ConnId, UnboundedSender<Out>>,
    (tx, budget): (&UnboundedSender<Input>, &net::Budget),
    input: Input,
) -> bool {
    match input {
        Input::Accepted(s) => {
            let conn = engine.accept();
            writers.insert(conn, net::attach(conn, s, tx, budget));
        }
        Input::Connected(conn, s) => {
            writers.insert(conn, net::attach(conn, s, tx, budget));
            engine.connected(conn);
        }
        // The frame's share of the budget goes back when `_held` drops, after
        // the engine took the frame (its records are on disk or refused by then).
        Input::Frame(conn, f, _held) => {
            if writers.contains_key(&conn) {
                engine.received(conn, &f);
            }
        }
        Input::Flushed(conn) => {
            if writers.contains_key(&conn) {
                engine.flushed(conn);
            }
        }
        Input::Closed(conn) => {
            // After our own close the engine has already heard.
            if writers.remove(&conn).is_some() {
                engine.closed(conn);
            }
        }
        Input::Failed(conn) => engine.closed(conn),
        Input::Entry(_) => {}
        Input::Control(what, reply) => {
            let (answer, stop) = match what.as_str() {
                "status" => (status_lines(engine), false),
                "invite" => (invite(engine, listen.as_deref()).map_or("invite -\n".into(), |i| format!("invite {i}\n")), false),
                "stop" => ("stopping\n".into(), true),
                _ => ("error unknown request\n".into(), false),
            };
            let _ = reply.send(answer);
            return stop;
        }
    }
    false
}

fn apply(engine: &mut Node, writers: &mut BTreeMap<ConnId, UnboundedSender<Out>>, tx: &UnboundedSender<Input>, c: Command) {
    match c {
        Command::Connect { conn, addr } => net::dial(conn, addr, tx.clone()),
        Command::Send { conn, bytes, delay_ms } => {
            if let Some(w) = writers.get(&conn) {
                let _ = w.send(Out::Bytes(bytes, delay_ms));
            }
        }
        Command::Close { conn } => {
            if let Some(w) = writers.remove(&conn) {
                let _ = w.send(Out::Close);
                engine.closed(conn);
            }
        }
        Command::Log(e) => println!("{} {e}", unix_now()),
    }
}
