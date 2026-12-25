//! The node's single loop: the clock, the sockets, the modules and the local API
//! feed the engine, and the engine's commands go back out.

use crate::control;
use crate::entry::Sources;
use crate::fallback::{Fallback, Look};
use crate::hold::Hold;
use crate::home::Home;
use crate::modules::{FromModule, Modules};
use crate::net::{self, Out};
use crate::platform::OsPlatform;
use crate::seal::{Counts, Encrypt, Link, Sealing, static_key};
use crate::socks::Via;
use crate::wire_log::WireLog;
use n333_engine::{Command, Config, ConnId, Engine, Local, Platform};
use n333_modkit::{Message, way};
use n333_store_fs::FsJournal;
use n333_wire::{Frame, Identity, PIN_LEN};
use std::collections::BTreeMap;
use std::io;
use std::sync::Arc;
use std::time::{Duration, SystemTime, UNIX_EPOCH};
use tokio::sync::mpsc::{UnboundedSender, unbounded_channel};
use tokio::sync::oneshot;

/// The genesis of the main network: the founder's identity
/// `33301ba982d5eb356fa8d34d0f3b3c57e26c5e9d03935ac7dce11e4a408c9792`. FROZEN: a
/// program for one genesis refuses every other, so another value is another network.
/// A build with the feature `lab` pins none: the isolated lab begins networks
/// of its own (`n333-lab`).
pub const PINNED_GENESIS: Option<Identity> = if cfg!(feature = "lab") {
    None
} else {
    Some(Identity([
        0x33, 0x30, 0x1b, 0xa9, 0x82, 0xd5, 0xeb, 0x35, 0x6f, 0xa8, 0xd3, 0x4d, 0x0f, 0x3b, 0x3c, 0x57, 0xe2, 0x6c, 0x5e, 0x9d, 0x03, 0x93, 0x5a, 0xc7, 0xdc,
        0xe1, 0x1e, 0x4a, 0x40, 0x8c, 0x97, 0x92,
    ]))
};

pub use n333_engine::RELEASED_SWITCH;

/// The switch the node of `home` goes by (spec/stable.md 12.4): its
/// setting's or its release's, or the one the collision proofs it kept name,
/// whichever is earlier. What a new identity or node of this home is made
/// for, read whether the node runs or not.
#[must_use]
pub fn switch_of(home: &Home, s: &crate::home::Settings) -> Option<n333_engine::Switch> {
    let journal = home.journal();
    n333_engine::stored_switch(s.switch.or(RELEASED_SWITCH), |k| n333_store_fs::value(&journal, k))
}

/// A node over files.
pub type Node = Engine<FsJournal, OsPlatform>;

/// What reaches the loop.
#[derive(Debug)]
pub(crate) enum Input {
    Accepted(net::Open),
    /// The router sends this address here now, or none (`crate::portmap`).
    Mapped(Option<String>),
    /// News of this node's own door (`crate::door`).
    Door(crate::door::Event),
    Connected(ConnId, Link),
    /// A frame, holding its share of the read budget until it is handled.
    Frame(ConnId, Frame, net::Held),
    /// A writer wrote everything it was given.
    Flushed(ConnId),
    Closed(ConnId),
    Failed(ConnId),
    Control(String, oneshot::Sender<String>),
    /// A connection to this node, for the module that carries letters (`crate::carry`).
    /// With an address record the module was told, when the node may hold none.
    Carry(Identity, Option<Vec<u8>>, oneshot::Sender<Option<crate::carry::Lent>>),
    Entry(crate::entry::Arrival),
    Module(FromModule),
    /// A job done on its own thread (`crate::offloop`).
    Done(Box<n333_engine::Done>),
}

impl Input {
    /// What woke the loop, for the line on its longest hold: the kind of
    /// input, and a frame's kind number (`None`: the clock).
    fn what(input: Option<&Self>) -> (&'static str, u16) {
        match input {
            None => ("tick", 0),
            Some(Self::Frame(_, f, _)) => ("frame", f.kind),
            Some(Self::Accepted(_) | Self::Connected(..)) => ("connection", 0),
            Some(Self::Flushed(_) | Self::Closed(_) | Self::Failed(_)) => ("closed or written", 0),
            Some(Self::Mapped(_) | Self::Door(_)) => ("router", 0),
            Some(Self::Control(..) | Self::Carry(..)) => ("local API", 0),
            Some(Self::Entry(_)) => ("entry source", 0),
            Some(Self::Module(_)) => ("module", 0),
            Some(Self::Done(_)) => ("job done", 0),
        }
    }
}

/// Unix time now.
#[must_use]
pub fn unix_now() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_secs())
}

/// Opens the engine of a home with all its identities, for a command that
/// works with it and ends: it signs and builds in place, as no loop runs to
/// hand that work to another thread (`333-nano begin` signs the genesis's
/// first address record here).
///
/// # Errors
/// When the home cannot be read.
pub fn open(home: &Home) -> io::Result<Node> {
    open_engine(home, false)
}

/// Opens the engine of a home with all its identities; `apart`: the work
/// that takes seconds goes to another thread ([`Config::apart`]), as the
/// running node's loop does.
fn open_engine(home: &Home, apart: bool) -> io::Result<Node> {
    let offline = home.offline();
    if offline && apart {
        // The one door every way of running a node goes through.
        return Err(io::Error::new(io::ErrorKind::PermissionDenied, "this home is kept without a network and runs no node"));
    }
    way::note_lost(&home.dir)?;
    let mut s = home.settings()?;
    let tor = Hold::of(home, &mut s)?.tor;
    let mut engine = engine_of(home, s, tor.as_deref(), apart)?;
    if offline {
        let own: Vec<_> = engine.locals().iter().map(|l| l.inception).collect();
        engine.watch_documents(&own);
    }
    // A home that never says it used Tor, whose name does: a restored backup, a
    // copied home. The name keeps to Tor there too.
    if tor.is_none() && crate::hold::told_by_name(home, engine.stated_address().as_deref())? {
        drop(engine);
        return open_engine(home, apart);
    }
    Ok(engine)
}

/// The engine of a home with settings `s`, through Tor module `tor` or not.
fn engine_of(home: &Home, s: crate::home::Settings, tor: Option<&str>, apart: bool) -> io::Result<Node> {
    // A name in the settings that is none is said, not passed over in silence.
    let named = |key: &str, text: &String| {
        Identity::typed(text).inspect_err(|e| n333_modkit::errln!("333-nano: the settings' `{key}` is not a 333 name ({e:?}) and is not used: {text}")).ok()
    };
    let pinned = s.pinned.iter().filter_map(|p| named("pin", p)).collect();
    // Through a Tor transport the node states only its onion address: the one its
    // transport last reported, or none until the transport reports one (design
    // 11.2). The user's --listen never reaches a record then, nor under the
    // VPN lock: it names this machine outside the VPN, which the lock hides; the
    // node is dialled through a door then (`crate::reach`).
    let listen = match tor {
        Some(t) => std::fs::read_to_string(way::onion_file(&home.dir, t)).ok().map(|o| o.trim().to_string()).filter(|o| o.ends_with(".onion:3333")),
        None => s.listen.clone().filter(|_| s.vpn.is_none()),
    };
    let mut cfg = Config::new(s.net, listen, s.height);
    // A Tor transport reaches onion addresses; nothing else does.
    (cfg.address_later, cfg.onion) = (tor.is_some(), tor.is_some());
    cfg.pinned = pinned;
    cfg.watch = s.watch;
    cfg.inherit_age = s.inherit_age;
    cfg.neighbours = s.neighbours;
    cfg.serve = s.serve;
    (cfg.push, cfg.relay, cfg.lookups) = (s.push, s.relay, s.lookups);
    cfg.tag = s.tag();
    cfg.history = s.history;
    cfg.genesis = s.genesis.as_ref().and_then(|g| named("genesis", g)).or(PINNED_GENESIS);
    cfg.switch = s.switch.or(RELEASED_SWITCH);
    cfg.apart = apart;
    let identities = home.stored()?;
    // A node states the key it answers sealed connections with (spec/stable.md 5.1).
    cfg.key = identities.first().filter(|_| s.encrypt != Encrypt::Off).map(|i| static_key(Some(&i.seed)).public());
    cfg.plain = s.encrypt != Encrypt::Only;
    let mut engine = Engine::new(cfg, FsJournal::open(&home.journal())?, OsPlatform::beside(&home.dir), unix_now());
    for i in identities {
        let local = match i.rotation {
            Some(record) => turned(&mut engine, i.seed, i.inception, record, i.roots.clone()),
            None => Local::open(i.seed, i.inception),
        };
        let local = local.ok_or(io::ErrorKind::InvalidData)?;
        engine.add_local(match i.roots {
            Some(r) => local.with_roots(r),
            None => local,
        });
    }
    Ok(engine)
}

/// The local half of an identity its owner moved or retired with the backup,
/// after the engine took the record (`333-nano rotate` and `retire` write it
/// beside the seed, with the new bridges' roots, and restart the node, which
/// then passes it on).
fn turned(
    engine: &mut Node,
    seed: n333_crypto::Seed,
    inception: n333_wire::Inception,
    record: Vec<u8>,
    roots: Option<n333_crypto::bridge::Roots>,
) -> Option<Local> {
    let r = n333_msg::open_signed::<n333_msg::Recovery>(&record).ok()?.body;
    engine.take_record(n333_wire::Kind::Recovery.number(), record);
    match r.head() {
        Some((suite, key, _)) => Some(Local::open_in(seed, inception, suite, roots)).filter(|l| *l.public() == key),
        None => Some(Local::open_retired(seed, inception)),
    }
}

/// The invitation others join with: the first digits of this node's first
/// identity and its address. `None` behind a router (nobody could dial it).
#[must_use]
pub fn invite(engine: &Node, listen: Option<&str>) -> Option<String> {
    let id = engine.locals().first()?.id.text();
    Some(format!("{}@{}", id.get(..PIN_LEN)?, listen?))
}

/// The running node: the engine and everything around it.
struct Running {
    home: Home,
    /// The node's and its modules' logs, kept within bounds.
    logs: crate::logs::Logs,
    engine: Node,
    writers: BTreeMap<ConnId, UnboundedSender<Out>>,
    tx: UnboundedSender<Input>,
    modules: Modules,
    /// The way the node may go: its Tor transport (design 11.2), held or not.
    hold: Hold,
    via: Via,
    /// Where it goes while that way is gone, the kill switch off.
    fallback: Fallback,
    /// What the readers of all connections may hold unhandled (`net::Budget`).
    budget: net::Budget,
    /// The sealing mode and the static key (`crate::seal`).
    sealing: Arc<Sealing>,
    /// The connections opened, sealed and plain.
    counts: Counts,
    /// Bytes sent by kind, logged per epoch when asked (`wire_log`).
    wire: WireLog,
    /// Ticks since start.
    ticks: u32,
    /// The router's port and the doors (`crate::reach`).
    reach: crate::reach::Reach,
    ctx: crate::door::Ctx,
    /// Names searched ahead of a named switch (`crate::naming::Ahead`).
    ahead: crate::naming::Ahead,
    /// Work done on its own thread; the loop's longest hold.
    off: crate::offloop::OffLoop,
    /// The record of this node's prayers in its home (`crate::prayers`).
    prayers: crate::prayers::Record,
    /// The VPN lock, when the settings name a VPN (`crate::lock`).
    lock: Option<crate::lock::Lock>,
}

/// Runs a node until it is told to stop.
///
/// # Errors
/// When the home cannot be read or the sockets cannot be opened.
pub async fn run(home: Home) -> io::Result<()> {
    run_until(home, None).await
}

/// Joins by the invitation of the settings, until the node knows anybody else of its
/// network. (Until 0.333.4 only while it knew no network: a release pins the genesis
/// of 333, so it never dialled whoever invited it.)
fn join_first(engine: &mut Node, s: &crate::home::Settings) -> io::Result<()> {
    if let Some(j) = s.join.as_deref().filter(|_| engine.genesis().is_none() || !engine.knows_others()) {
        let (pin, addr) = j.split_once('@').ok_or(io::ErrorKind::InvalidInput)?;
        engine.join(addr.to_string(), pin.to_string());
    }
    Ok(())
}

/// Runs a node until it is told to stop or, given one, until Unix time `until`:
/// the node `333-nano restore` starts to look for an identity ends by itself
/// even when nobody is left to stop it.
///
/// # Errors
/// When the home cannot be read or the sockets cannot be opened.
pub async fn run_until(home: Home, until: Option<u64>) -> io::Result<()> {
    let mut settings = home.settings()?;
    let mut engine = open_engine(&home, true)?;
    join_first(&mut engine, &settings)?;
    let (tx, rx) = unbounded_channel::<Input>();
    let first = home.identities()?.into_iter().next().map(|(seed, _)| seed);
    let sealing = Arc::new(Sealing::new(settings.encrypt, static_key(first.as_ref())));
    let doors = Arc::new(crate::door::Doors::default());
    // The gateway answers with the node's first identity and its network (`crate::gateway`).
    let gateway_of = engine.locals().first().map(|l| (l.id.text(), settings.net, engine.genesis()));
    // Before anything is opened: only a node that connects directly leaves its own way out open.
    let hold = Hold::begin(&home, &mut settings)?;
    // Under the VPN lock no beacon goes to the local network: it is outside the VPN.
    settings.nearby &= settings.vpn.is_none();
    let tor = hold.tor.is_some();
    let forward = net::bind(tor, &mut settings, &tx, &sealing, &doors, gateway_of).await?;
    let lock = settings.vpn.clone().map(|c| crate::lock::Lock::start(c, &settings, tx.clone(), sealing.clone(), doors.clone())).transpose()?;
    let mut reach = crate::reach::Reach::new(settings.listen.is_some() && lock.is_none(), tor, lock.is_some(), settings.net, doors.clone());
    reach.here = settings.bind.as_ref().or(settings.listen.as_ref()).filter(|_| lock.is_none()).and_then(|a| a.parse().ok());
    reach.start(&mut engine, &tx, &sealing).await;
    let ctx = crate::door::Ctx { sealing: sealing.clone(), to_node: tx.clone(), doors };
    control::serve(&home.control(), tx.clone())?;
    let proxy = hold.proxy(lock.as_ref())?;
    let modules = Modules::start(home.dir.clone(), settings.modules.clone(), forward, proxy, tx.clone()).await;
    let (via, fallback) = (if tor { Via::Down } else { Via::Direct }, Fallback::default());
    let sources = Sources::start(&settings, &mut engine, &tx);
    let (writers, budget, counts, ahead) = (BTreeMap::new(), net::Budget::new(), Counts::default(), crate::naming::Ahead::default());
    let (logs, wire, off) = (crate::logs::Logs::of(&home), WireLog::from_env(), crate::offloop::OffLoop::default());
    let prayers = crate::prayers::Record::open(&home.dir, u64::from(settings.net), || engine.own_present());
    let r = Running {
        prayers,
        logs,
        home,
        engine,
        writers,
        tx,
        modules,
        hold,
        via,
        fallback,
        budget,
        sealing,
        counts,
        wire,
        ticks: 0,
        reach,
        ctx,
        ahead,
        off,
        lock,
    };
    r.run(rx, sources, until).await
}

impl Running {
    /// Runs until it is told to stop or, given one, until Unix time `until`.
    async fn run(mut self, mut rx: tokio::sync::mpsc::UnboundedReceiver<Input>, mut sources: Sources, until: Option<u64>) -> io::Result<()> {
        crate::traffic::begin(unix_now());
        let mut tick = tokio::time::interval(Duration::from_millis(500));
        loop {
            let woke = tokio::select! {
                _ = tick.tick() => None,
                Some(input) = rx.recv() => Some(input),
            };
            let (held, what) = (std::time::Instant::now(), Input::what(woke.as_ref()));
            self.engine.platform_mut().begin();
            let stop = self.woke(woke, &mut sources, until).await;
            self.engine.platform_mut().step("input");
            for c in self.engine.drain() {
                self.apply(c);
            }
            self.engine.platform_mut().step("commands");
            self.held(held.elapsed(), what);
            if stop {
                self.end().await;
                return Ok(());
            }
        }
    }

    /// The last things of a node told to stop.
    async fn end(&mut self) {
        self.modules.stop_all().await;
        self.reach.stop().await;
        // Let the local API task write "stopping" before the runtime goes away;
        // otherwise the client sees a closed socket and reports the node as not running.
        tokio::time::sleep(Duration::from_millis(200)).await;
        let _ = std::fs::remove_file(self.home.control());
    }

    /// Rereads the tag and the module settings. Another way (a transport added or
    /// removed, another VPN, a choice to connect directly) changes how the node listens and dials:
    /// that takes a restart, which the caller does. The kill switch takes effect
    /// here: when it is on, nothing that went round Tor or the VPN is left once
    /// the caller has its answer.
    async fn reload(&mut self, reply: oneshot::Sender<String>) {
        let settings = self.home.settings().ok();
        if let Some(s) = &settings {
            self.engine.set_tag(s.tag());
        }
        let now = way::state(&self.home.dir).ok().filter(|w| w.same_way(&self.hold.state));
        if now.as_ref().is_none_or(|w| w.kill_switch) && self.fallback.end().await {
            self.close_all();
        }
        let answer = if now.is_some() {
            self.look_way();
            self.modules.reload(settings.map(|s| s.modules).unwrap_or_default()).await;
            "reloaded\n"
        } else {
            "restart\n"
        };
        let _ = reply.send(answer.into());
    }

    /// Logs a hold of the loop as long as [`crate::offloop::OffLoop::held`]
    /// logs, with its longest step and, where the system tells, its time on a
    /// processor and waiting for one (what is left, it was blocked).
    fn held(&mut self, took: std::time::Duration, what: (&'static str, u16)) {
        let Some(line) = self.off.held(took, what) else {
            return;
        };
        let (took, step) = self.engine.platform_mut().slowest();
        let split = self
            .engine
            .platform_mut()
            .split()
            .map_or_else(String::new, |(on, wait)| format!(", on a processor {} ms, waiting for one {} ms", on.as_millis(), wait.as_millis()));
        n333_modkit::outln!("{} {line}, the longest step {step} {} ms{split}", unix_now(), took.as_millis());
    }

    /// Handles what woke the loop (`None`: the clock); true when the node
    /// is to stop.
    async fn woke(&mut self, woke: Option<Input>, sources: &mut Sources, until: Option<u64>) -> bool {
        match woke {
            None => {
                self.tick();
                sources.due(&self.engine, &self.tx, self.via());
                until.is_some_and(|t| unix_now() >= t)
            }
            Some(Input::Entry(a)) => {
                sources.arrived(&mut self.engine, a);
                false
            }
            Some(Input::Control(what, reply)) if what == "reload" => {
                self.reload(reply).await;
                false
            }
            Some(Input::Control(what, reply)) if crate::fallen::asks(&what) => {
                let _ = reply.send(crate::fallen::raise(&mut self.engine, &what));
                false
            }
            Some(Input::Done(done)) => {
                self.off.done(&mut self.engine, *done, &self.tx);
                false
            }
            Some(other) => self.handle(other),
        }
    }

    /// How the node dials now: its own way, or while that is gone as the
    /// fallback says (not at all with the kill switch on).
    fn via(&self) -> Via {
        match self.own_way() {
            Via::Down => self.fallback.via(),
            own => own,
        }
    }

    /// Reads the kill switch, and goes round a way that is gone or back to one that
    /// is there again. The file is read every time: one that is lost or broken
    /// while the node runs is a kill switch that is on.
    fn look_way(&mut self) {
        if !self.hold.state.has_kill_switch() {
            return;
        }
        let off = way::state(&self.home.dir).is_ok_and(|w| !w.kill_switch && w.same_way(&self.hold.state));
        self.hold.state.kill_switch = !off;
        let look = Look {
            there: self.own_way() != Via::Down,
            off,
            no_tor: matches!(self.hold.state.way, way::Way::Held(_)),
            vpn: self.lock.as_ref().map(|l| (l.proxy, l.up())),
        };
        if self.fallback.look(look) {
            self.close_all();
            if self.via() != Via::Down {
                self.engine.transport_ready();
            }
        }
    }

    /// Closes every connection: the node goes another way now.
    fn close_all(&mut self) {
        for (conn, w) in std::mem::take(&mut self.writers) {
            let _ = w.send(Out::Close);
            self.engine.closed(conn);
        }
        self.modules.carry.end();
    }

    /// The node's own way: as its transport says, and not at all while the
    /// VPN of the lock is off.
    fn own_way(&self) -> Via {
        match &self.lock {
            Some(l) if !l.up() => Via::Down,
            _ => self.via,
        }
    }

    /// Looks at the VPN of the lock: when it went off or changed, every
    /// connection closes (each is bound to an interface that is gone); when it
    /// came up, the node looks for others at once.
    fn watch_vpn(&mut self) {
        let Some(change) = self.lock.as_mut().map(crate::lock::Lock::look) else { return };
        if change.lost {
            self.close_all();
        }
        if change.up {
            self.engine.transport_ready();
        }
    }

    fn tick(&mut self) {
        self.watch_vpn();
        self.look_way();
        // Every ten seconds: whether an archive beside it published a snapshot.
        if self.ticks.is_multiple_of(20) {
            self.engine.set_snapshot(crate::serving::snapshot_span(&self.home.dir));
            self.engine.set_carries(self.modules.ready(crate::carry::MODULE));
        }
        self.ticks = self.ticks.wrapping_add(1);
        self.reach.tick(&mut self.engine, &self.ctx);
        self.engine.platform_mut().step("reach");
        self.engine.tick(unix_now());
        self.off.start(&mut self.engine, &self.tx);
        let (now, before) = self.engine.took_counts();
        self.prayers.note(self.engine.epoch(), unix_now(), now, before);
        self.engine.platform_mut().step("next job");
        self.modules.tick();
        if self.ticks.is_multiple_of(120) {
            self.logs.check();
        }
        self.engine.platform_mut().step("modules and logs");
        if self.ticks.is_multiple_of(4) {
            self.ahead.tick(&mut self.engine);
        }
        self.engine.platform_mut().step("name search");
    }

    /// Hands a connection that began with a Carry frame to the module `mail`.
    fn carried(&mut self, open: crate::net::Open) {
        self.counts.add(false, open.sealed);
        let source = open.peer.map_or(0, |a| crate::serving::source_of(a.ip()));
        self.modules.carry.take(open, source);
    }

    /// What dialling `id` for the module `mail` goes by. Its own way only: letters
    /// of a node that keeps to Tor or a VPN never go round it, kill switch or not.
    fn lend(&mut self, id: &Identity, record: Option<Vec<u8>>) -> Option<crate::carry::Lent> {
        let way = match record {
            Some(r) => self.engine.way_by(id, &r),
            None => self.engine.way_to(id),
        };
        self.modules.carry.lend(way, self.own_way())
    }

    /// Takes a connection another node opened.
    fn accepted(&mut self, open: net::Open) {
        self.counts.add(false, open.sealed);
        if open.sealed {
            self.wire.sealed(open.resumed);
        }
        let conn = self.engine.accept_from(open.peer.map_or(0, |a| crate::serving::source_of(a.ip())));
        self.writers.insert(conn, net::attach(conn, open, &self.tx, &self.budget));
    }

    /// Handles one input; true when the node is to stop.
    fn handle(&mut self, input: Input) -> bool {
        let (engine, writers, tx, budget) = (&mut self.engine, &mut self.writers, &self.tx, &self.budget);
        match input {
            Input::Accepted(open) if open.first.as_ref().is_some_and(crate::carry::is_carry) => self.carried(open),
            Input::Accepted(open) => self.accepted(open),
            Input::Mapped(addr) => self.reach.mapped(engine, addr),
            Input::Door(e) => self.reach.door_event(engine, e),
            Input::Connected(conn, link) => {
                self.counts.add(true, link.session.is_some());
                if link.session.is_some() {
                    self.wire.sealed(link.resumed);
                }
                engine.shown(conn, link.session.as_ref().and_then(|s| s.peer));
                writers.insert(conn, net::attach(conn, link, tx, budget));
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
            Input::Entry(_) | Input::Done(_) => {}
            Input::Module(f) => {
                if let Some((name, state)) = self.modules.on_frame(f) {
                    self.module_state(&name, &state);
                }
            }
            Input::Carry(id, record, reply) => drop(reply.send(self.lend(&id, record))),
            Input::Control(what, reply) => {
                let (answer, stop) = self.control(&what);
                let _ = reply.send(answer);
                return stop;
            }
        }
        false
    }

    fn record(&mut self, id: &Identity, record: Option<Vec<u8>>) -> String {
        let said = match record {
            Some(r) => self.engine.way_by(id, &r).map(|_| "ok".to_string()),
            None => self.engine.address_record(id).map(|r| n333_wire::hex::encode(&r)),
        };
        format!("record {}\n", said.unwrap_or("-".into()))
    }

    /// Answers a local API request.
    fn control(&mut self, what: &str) -> (String, bool) {
        match what {
            "status" => {
                let mut out = crate::status::status_lines(&self.engine);
                out.push_str(&crate::status::holds_lines(&self.engine, &self.home.identity_sizes()));
                out.push_str(&self.counts.lines(self.sealing.mode));
                out.push_str(&crate::traffic::line());
                out.push_str(&self.reach.lines());
                if let Some(l) = &self.lock {
                    out.push_str(&l.line());
                }
                if let Some(t) = &self.hold.tor {
                    let socks = if let Via::Socks(p) = self.via { format!(" socks={p}") } else { String::new() };
                    out.push_str(&format!("transport {t} ready={}{socks}\n", u8::from(self.via != Via::Down)));
                }
                out.push_str(&self.hold.line());
                if self.hold.state.has_kill_switch() {
                    let own = (self.own_way() != Via::Down).then_some(if self.hold.tor.is_some() { "tor" } else { "vpn" });
                    out.push_str(if self.hold.state.kill_switch { "kill-switch on\n" } else { "kill-switch off\n" });
                    out.push_str(&self.fallback.line(own));
                }
                out.push_str(&format!("process {}\n", std::process::id()));
                out.push_str(&self.modules.status_lines());
                (out, false)
            }
            "servers" => (crate::serving::servers_lines(&self.engine), false),
            "nodes" => (crate::status::nodes_lines(&self.engine), false),
            "tags" => (crate::tags::tag_lines(&self.engine, usize::MAX), false),
            "invite" => (invite(&self.engine, self.engine.listen()).map_or("invite -\n".into(), |i| format!("invite {i}\n")), false),
            "stop" => ("stopping\n".into(), true),
            // `key IDENTITY`: the key it signs with now, as this node followed
            // its turns (an archive checks heads and snapshots with it).
            w if let Some(id) = w.strip_prefix("key ").and_then(n333_wire::Identity::parse) => (
                self.engine.key_now(&id).map_or_else(
                    || if self.engine.is_retired(&id) { "key -\nretired\n".into() } else { "key -\n".into() },
                    |(s, k)| format!("key {s} {}\n", n333_wire::hex::encode(&k.0)),
                ),
                false,
            ),
            // `moved IDENTITY`: the name it crossed to, for a program that knows
            // it by the old one (a letter to it, spec/messages.md).
            w if let Some(id) = w.strip_prefix("moved ").and_then(n333_wire::Identity::parse) => {
                (format!("moved {}\n", self.engine.name_now(&id).map_or("-".into(), |n| n.text())), false)
            }
            // `record IDENTITY`: the record it is dialled by; with a record, whether
            // it could be dialled by that one (letters, spec/messages.md 7.5).
            w if let Some((id, record)) = w.strip_prefix("record ").and_then(crate::carry::whom) => (self.record(&id, record), false),
            // `seek VALUES`: the newest documents this node watches that a
            // backup committed to (`n333_engine::Sought`), each with the
            // generation its key is at: what `333-nano restore` runs again.
            w if let Some(s) = w.strip_prefix("seek ").and_then(n333_engine::Sought::parse) => {
                let found = self.engine.sought(&s);
                (found.iter().map(|(d, g)| format!("document {} {g}\n", n333_wire::hex::encode(&d.to_bytes()))).collect(), false)
            }
            // `crossed IDENTITY`: the documents a local identity's crossings
            // made, oldest first (an archive signs as the newest).
            w if let Some(id) = w.strip_prefix("crossed ").and_then(n333_wire::Identity::parse) => {
                let docs = self.engine.crossed_documents(&id);
                (docs.iter().map(|d| format!("document {}\n", n333_wire::hex::encode(&d.to_bytes()))).collect(), false)
            }
            // Names whose keys are on a computer without a network (`crate::guest`).
            w => (crate::guest::answer(&mut self.engine, w).unwrap_or_else(|| "error unknown request\n".into()), false),
        }
    }

    /// A module's new state. Only the transport's changes the node: its SOCKS port
    /// carries every dial, and its onion address is the one the node states.
    fn module_state(&mut self, name: &str, state: &Message) {
        if self.hold.tor.as_deref() != Some(name) {
            return;
        }
        let socks = state.get("socks").and_then(|s| s.parse().ok());
        let via = match (state.get("ready"), socks) {
            (Some("1"), Some(p)) => Via::Socks(p),
            _ => Via::Down,
        };
        if via != self.via {
            n333_modkit::outln!(
                "{} transport {name} {}",
                unix_now(),
                if via != Via::Down {
                    "ready"
                } else if self.hold.state.kill_switch {
                    "down: the network is stopped"
                } else {
                    "down"
                }
            );
            self.via = via;
            if via != Via::Down {
                self.engine.transport_ready();
            }
            self.look_way();
        }
        let onion = state.get("onion").filter(|o| o.ends_with(".onion:3333"));
        if let Some(o) = onion
            && self.engine.listen() != Some(o)
        {
            let _ = std::fs::write(way::onion_file(&self.home.dir, name), o);
            self.engine.set_listen(Some(o.to_string()));
        }
    }

    fn apply(&mut self, c: Command) {
        match c {
            Command::Connect { conn, addr, seal, door } => net::dial(conn, addr, self.via(), seal, door, self.sealing.clone(), self.tx.clone()),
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
                if let n333_engine::Event::Epoch { epoch, .. } = e {
                    for line in [self.wire.take_line(), self.off.began(epoch)].into_iter().flatten() {
                        n333_modkit::outln!("{} {line}", unix_now());
                    }
                }
                n333_modkit::outln!("{} {e}", unix_now());
            }
        }
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;
    use n333_crypto::Seed;
    use n333_modkit::{Installed, Registry, SourceKey};

    #[test]
    fn a_tor_home_states_only_its_onion() {
        let dir = std::env::temp_dir().join(format!("n333-open-tor-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let home = Home::new(dir.clone());
        let settings = crate::home::Settings { listen: Some("10.0.0.1:3333".into()), ..Default::default() };
        home.save_settings(&settings).unwrap();
        let (local, _) = Local::create(Seed::from_bytes([7; 32]), 1, 5).unwrap();
        home.save_identity(local.seed(), &local.inception, local.roots()).unwrap();
        for _ in 0..2 {
            assert_eq!(open(&home).unwrap().listen(), None, "a name that never ran here and says no way, also once its journal is there");
        }
        n333_modkit::way::choose_direct(&dir).unwrap();
        assert_eq!(open(&home).unwrap().listen(), Some("10.0.0.1:3333"), "without Tor the user's --listen");
        let locked = crate::home::Settings { vpn: crate::vpn::Choice::parse("wg0"), ..settings.clone() };
        home.save_settings(&locked).unwrap();
        assert_eq!(open(&home).unwrap().listen(), None, "under the VPN lock it would name the machine outside the VPN");
        home.save_settings(&settings).unwrap();
        let key = SourceKey::of_seed(&Seed::from_bytes([1; 32]));
        Registry::of_home(&dir).record(Installed { name: "tor".into(), version: "0.1.0".into(), sha256: [3; 32], key }).unwrap();
        assert_eq!(open(&home).unwrap().listen(), None, "with Tor nothing until the onion");
        let onion = way::onion_file(&dir, "tor");
        std::fs::create_dir_all(onion.parent().unwrap()).unwrap();
        std::fs::write(&onion, "abc.onion:3333\n").unwrap();
        assert_eq!(open(&home).unwrap().listen(), Some("abc.onion:3333"), "the onion the transport reported last");
        let _ = std::fs::remove_dir_all(&dir);
    }
}
