//! The node's single loop: the clock, the sockets, the modules and the local API
//! feed the engine, and the engine's commands go back out.

use crate::control;
use crate::entry::Sources;
use crate::home::Home;
use crate::modules::{FromModule, Modules};
use crate::net::{self, Out};
use crate::socks::Via;
use crate::wire_log::WireLog;
use n333_engine::{Command, Config, ConnId, Engine, JoinFailure, Local, Platform};
use n333_modkit::{Message, Registry};
use n333_store_fs::FsJournal;
use n333_wire::{Frame, Identity};
use std::collections::BTreeMap;
use std::io;
use std::net::SocketAddr;
use std::time::{Duration, SystemTime, UNIX_EPOCH};
use tokio::net::{TcpListener, TcpStream};
use tokio::sync::mpsc::{UnboundedSender, unbounded_channel};
use tokio::sync::oneshot;

/// Randomness from the operating system; the real signature scheme; the
/// snapshot an archive beside the node published, read from its directory.
#[derive(Debug, Default)]
pub struct OsPlatform {
    snapshot: Option<std::path::PathBuf>,
}

impl Platform for OsPlatform {
    fn random(&mut self) -> [u8; 32] {
        let mut b = [0u8; 32];
        // The operating system's generator does not fail on the systems the nano
        // edition runs on; if it ever did, signing with these bytes would still be
        // safe (SLH-DSA's randomizer is optional), and the peer picks merely repeat.
        let _ = getrandom::fill(&mut b);
        b
    }

    fn snapshot_part(&mut self, name: &str, offset: u64, most: usize) -> Option<(u64, Vec<u8>)> {
        crate::serving::part(self.snapshot.as_deref()?, name, offset, most)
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
    Module(FromModule),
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
    // Through a Tor transport the node states only its onion address: the one its
    // transport last reported, or none until the transport reports one (design
    // 11.2). The user's --listen never reaches a record then.
    let transport = Registry::of_home(&home.dir).transport()?;
    let listen = match &transport {
        Some(t) => std::fs::read_to_string(onion_file(home, t)).ok().map(|o| o.trim().to_string()).filter(|o| o.ends_with(".onion:3333")),
        None => s.listen.clone(),
    };
    let mut cfg = Config::new(s.net, listen, s.height);
    cfg.address_later = transport.is_some();
    cfg.pinned = pinned;
    cfg.watch = s.watch;
    cfg.inherit_age = s.inherit_age;
    cfg.neighbours = s.neighbours;
    cfg.serve = s.serve;
    cfg.genesis = s.genesis.as_deref().and_then(Identity::parse).or(PINNED_GENESIS);
    let mut engine = Engine::new(cfg, FsJournal::open(&home.journal())?, OsPlatform { snapshot: Some(crate::serving::snapshot_dir(&home.dir)) }, unix_now());
    for (seed, inc) in home.identities()? {
        engine.add_local(Local::open(seed, inc).ok_or(io::ErrorKind::InvalidData)?);
    }
    Ok(engine)
}

/// The answer to `status` in the local API (the engine's part).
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
    out.push_str(&format!(
        "neighbours {}\ndht-nodes {}\ntook-leaf {}\ntook-leaf-before {}\n",
        s.neighbours.len(),
        s.dht_nodes,
        s.took_leaf,
        s.took_leaf_before
    ));
    out.push_str(&format!("address {}\n", engine.listen().unwrap_or("-")));
    let age = |t: Option<u64>| t.map_or_else(|| "-".into(), |t| s.now.saturating_sub(t).to_string());
    out.push_str(&format!("contact-age {}\nreached-age {}\n", age(s.last_contact), age(s.last_reached)));
    if let Some(before) = &s.stated_before {
        out.push_str(&format!("stated-address {}\n", before.as_deref().unwrap_or("-")));
    }
    out.push_str(&format!("estimate {}\nheld {}\nexact {}\n", s.estimate.present, s.estimate.held, u8::from(s.estimate.exact)));
    out.push_str(&crate::serving::served_line(engine));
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

/// The running node: the engine and everything around it.
struct Running {
    home: Home,
    engine: Node,
    writers: BTreeMap<ConnId, UnboundedSender<Out>>,
    tx: UnboundedSender<Input>,
    modules: Modules,
    /// The Tor transport module, when one is installed (design 11.2).
    transport: Option<String>,
    via: Via,
    /// What the readers of all connections may hold unhandled (`net::Budget`).
    budget: net::Budget,
    /// Bytes sent by kind, logged per epoch when asked (`wire_log`).
    wire: WireLog,
    /// Ticks since start.
    ticks: u32,
}

/// Binds the listening socket and feeds its connections to the loop. Through a
/// Tor transport the node listens on a loopback port only, which the onion service
/// forwards to; others never learn the machine's address.
async fn listen(addr: SocketAddr, tx: UnboundedSender<Input>) -> io::Result<u16> {
    let listener = TcpListener::bind(addr).await?;
    let port = listener.local_addr()?.port();
    tokio::spawn(async move {
        while let Ok((s, _)) = listener.accept().await {
            if tx.send(Input::Accepted(s)).is_err() {
                return;
            }
        }
    });
    Ok(port)
}

/// Opens the listening socket: the user's address, or with a Tor transport a
/// loopback port its onion service forwards to (design 11.2: then nothing that
/// shows this machine's address runs). Returns the transport and that port.
async fn bind(home: &Home, settings: &mut crate::home::Settings, tx: &UnboundedSender<Input>) -> io::Result<(Option<String>, Option<u16>)> {
    let transport = Registry::of_home(&home.dir).transport()?;
    if transport.is_none() {
        if let Some(l) = &settings.listen {
            listen(l.parse().map_err(|_| io::ErrorKind::InvalidInput)?, tx.clone()).await?;
        }
        return Ok((None, None));
    }
    // Nothing of this run sees the machine's address: no beacons, no BitTorrent
    // DHT, no --listen.
    (settings.nearby, settings.mainline_dht, settings.listen) = (false, false, None);
    let forward = listen(SocketAddr::from(([127, 0, 0, 1], 0)), tx.clone()).await?;
    Ok((transport, Some(forward)))
}

/// Runs a node until it is told to stop.
///
/// # Errors
/// When the home cannot be read or the sockets cannot be opened.
pub async fn run(home: Home) -> io::Result<()> {
    let mut settings = home.settings()?;
    let mut engine = open(&home)?;
    if let Some(j) = settings.join.as_deref().filter(|_| engine.genesis().is_none()) {
        let (pin, addr) = j.split_once('@').ok_or(io::ErrorKind::InvalidInput)?;
        engine.join(addr.to_string(), pin.to_string());
    }
    let (tx, mut rx) = unbounded_channel::<Input>();
    let (transport, forward) = bind(&home, &mut settings, &tx).await?;
    control::serve(&home.control(), tx.clone())?;
    let modules = Modules::start(home.dir.clone(), settings.modules.clone(), forward, tx.clone()).await;
    let via = if transport.is_some() { Via::Down } else { Via::Direct };
    let mut sources = Sources::start(&settings, &mut engine, &tx);
    let mut r =
        Running { home, engine, writers: BTreeMap::new(), tx, modules, transport, via, budget: net::Budget::new(), wire: WireLog::from_env(), ticks: 0 };
    let mut tick = tokio::time::interval(Duration::from_millis(500));
    loop {
        let stop = tokio::select! {
            _ = tick.tick() => {
                r.tick();
                sources.due(&r.engine, &r.tx, r.via);
                false
            }
            Some(input) = rx.recv() => match input {
                Input::Entry(a) => { sources.arrived(&mut r.engine, a); false }
                Input::Control(what, reply) if what == "reload" => {
                    // A transport added or removed changes how the node listens and
                    // dials: that takes a restart, which the caller does.
                    let transport = Registry::of_home(&r.home.dir).transport().ok().flatten();
                    let answer = if transport == r.transport {
                        r.modules.reload(r.home.settings().map(|s| s.modules).unwrap_or_default()).await;
                        "reloaded\n"
                    } else {
                        "restart\n"
                    };
                    let _ = reply.send(answer.into());
                    false
                }
                other => r.handle(other),
            },
        };
        for c in r.engine.drain() {
            r.apply(c);
        }
        if stop {
            r.modules.stop_all().await;
            // Let the local API task write "stopping" before the runtime goes away;
            // otherwise the client sees a closed socket and reports the node as not running.
            tokio::time::sleep(Duration::from_millis(200)).await;
            let _ = std::fs::remove_file(r.home.control());
            return Ok(());
        }
    }
}

/// Where the node keeps the onion address its transport last reported, so the
/// first address record after a restart already names it.
fn onion_file(home: &Home, transport: &str) -> std::path::PathBuf {
    Registry::of_home(&home.dir).data(transport).join("onion")
}

impl Running {
    fn tick(&mut self) {
        // Every ten seconds: whether an archive beside it published a snapshot.
        if self.ticks.is_multiple_of(20) {
            self.engine.set_snapshot(crate::serving::snapshot_span(&self.home.dir));
        }
        self.ticks = self.ticks.wrapping_add(1);
        self.engine.tick(unix_now());
        self.modules.tick();
    }

    /// Handles one input; true when the node is to stop.
    fn handle(&mut self, input: Input) -> bool {
        let (engine, writers, tx, budget) = (&mut self.engine, &mut self.writers, &self.tx, &self.budget);
        match input {
            Input::Accepted(s) => {
                let conn = engine.accept_from(s.peer_addr().map_or(0, |a| crate::serving::source_of(a.ip())));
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
            Input::Module(f) => {
                if let Some((name, state)) = self.modules.on_frame(f) {
                    self.module_state(&name, &state);
                }
            }
            Input::Control(what, reply) => {
                let (answer, stop) = self.control(&what);
                let _ = reply.send(answer);
                return stop;
            }
        }
        false
    }

    /// Answers a local API request.
    fn control(&self, what: &str) -> (String, bool) {
        match what {
            "status" => {
                let mut out = status_lines(&self.engine);
                if let Some(t) = &self.transport {
                    let socks = if let Via::Socks(p) = self.via { format!(" socks={p}") } else { String::new() };
                    out.push_str(&format!("transport {t} ready={}{socks}\n", u8::from(self.via != Via::Down)));
                }
                out.push_str(&self.modules.status_lines());
                (out, false)
            }
            "servers" => (crate::serving::servers_lines(&self.engine), false),
            "invite" => (invite(&self.engine, self.engine.listen()).map_or("invite -\n".into(), |i| format!("invite {i}\n")), false),
            "stop" => ("stopping\n".into(), true),
            _ => ("error unknown request\n".into(), false),
        }
    }

    /// A module's new state. Only the transport's changes the node: its SOCKS port
    /// carries every dial, and its onion address is the one the node states.
    fn module_state(&mut self, name: &str, state: &Message) {
        if self.transport.as_deref() != Some(name) {
            return;
        }
        let socks = state.get("socks").and_then(|s| s.parse().ok());
        let via = match (state.get("ready"), socks) {
            (Some("1"), Some(p)) => Via::Socks(p),
            _ => Via::Down,
        };
        if via != self.via {
            println!("{} transport {name} {}", unix_now(), if via == Via::Down { "down: the network is stopped" } else { "ready" });
            self.via = via;
            if via != Via::Down {
                self.engine.transport_ready();
            }
        }
        let onion = state.get("onion").filter(|o| o.ends_with(".onion:3333"));
        if let Some(o) = onion
            && self.engine.listen() != Some(o)
        {
            let _ = std::fs::write(onion_file(&self.home, name), o);
            self.engine.set_listen(Some(o.to_string()));
        }
    }

    fn apply(&mut self, c: Command) {
        match c {
            Command::Connect { conn, addr } => net::dial(conn, addr, self.via, self.tx.clone()),
            Command::Send { conn, bytes, delay_ms } => {
                self.wire.note(&bytes);
                if let Some(w) = self.writers.get(&conn) {
                    let _ = w.send(Out::Bytes(bytes, delay_ms));
                }
            }
            Command::Close { conn } => {
                if let Some(w) = self.writers.remove(&conn) {
                    let _ = w.send(Out::Close);
                    self.engine.closed(conn);
                }
            }
            Command::Log(e) => {
                if matches!(e, n333_engine::Event::Epoch { .. })
                    && let Some(line) = self.wire.take_line()
                {
                    println!("{} {line}", unix_now());
                }
                println!("{} {e}", unix_now());
            }
        }
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;
    use n333_crypto::Seed;
    use n333_modkit::{Installed, SourceKey};

    #[test]
    fn a_tor_home_states_only_its_onion() {
        let dir = std::env::temp_dir().join(format!("n333-open-tor-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let home = Home::new(dir.clone());
        let settings = crate::home::Settings { listen: Some("10.0.0.1:3333".into()), ..Default::default() };
        home.save_settings(&settings).unwrap();
        let (local, _) = Local::create(Seed::from_bytes([7; 32]), 1, 5).unwrap();
        home.save_identity(local.seed(), &local.inception).unwrap();
        assert_eq!(open(&home).unwrap().listen(), Some("10.0.0.1:3333"), "without Tor the user's --listen");
        let key = SourceKey::of_seed(&Seed::from_bytes([1; 32]));
        Registry::of_home(&dir).record(Installed { name: "tor".into(), version: "0.1.0".into(), sha256: [3; 32], key }).unwrap();
        assert_eq!(open(&home).unwrap().listen(), None, "with Tor nothing until the onion");
        let onion = onion_file(&home, "tor");
        std::fs::create_dir_all(onion.parent().unwrap()).unwrap();
        std::fs::write(&onion, "abc.onion:3333\n").unwrap();
        assert_eq!(open(&home).unwrap().listen(), Some("abc.onion:3333"), "the onion the transport reported last");
        let _ = std::fs::remove_dir_all(&dir);
    }
}
