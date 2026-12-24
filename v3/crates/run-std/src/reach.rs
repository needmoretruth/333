//! How a node without an address of its own becomes dialable (design 11.1): it
//! asks its router for a port (`crate::portmap`), and while it has none it opens a
//! door at a node others can dial (`crate::door`). A node with a `--listen`
//! address, or one running through Tor, does neither: through Tor nothing may
//! show the machine's address, and nothing falls back to a direct connection.
//!
//! Under the VPN lock (`crate::lock`) the node asks no router: the router is
//! outside the VPN. It opens doors through the VPN instead.
//!
//! Until the router answered and a door had its chance, the node holds back its
//! address record a few seconds (`n333_engine::Engine::hold_address`): one record
//! stands for a whole epoch.

use crate::door::{self, Ctx, Doors, Event};
use crate::node::{Input, Node};
use crate::portmap::Portmap;
use crate::seal::Sealing;
use std::net::SocketAddr;
use std::sync::Arc;
use std::time::{Duration, Instant};
use tokio::sync::mpsc::UnboundedSender;
use tokio::sync::oneshot;

/// The port asked for first: the program's usual one.
const PORT: u16 = 3333;

/// How long a door that never opened is skipped, and one that closed.
const SKIP_FAILED: Duration = Duration::from_secs(120);
const SKIP_CLOSED: Duration = Duration::from_secs(10);

/// How long the node waits before looking for a door again when no node could hold one.
const NO_DOOR_WAIT: Duration = Duration::from_secs(10);

/// This node's own door, with the end that stops its task (dropping it does too).
enum Door {
    None,
    Opening(String, oneshot::Sender<()>),
    Open(String, oneshot::Sender<()>),
}

/// The node's ways of being dialled, beyond a `--listen` address.
pub(crate) struct Reach {
    /// Whether the node looks for a way at all (no `--listen`, no Tor).
    on: bool,
    /// Whether the node holds others' doors whenever it can be dialled (no Tor).
    serves: bool,
    /// Whether it has an address of its own from `--listen`.
    listens: bool,
    /// Whether the VPN lock is on: no router is asked.
    vpn: bool,
    /// The address of this machine it takes connections on, if it does: how a
    /// program here reaches it (the ESP32 module gives it to a board).
    pub(crate) here: Option<SocketAddr>,
    hold_until: Instant,
    portmap: Option<Portmap>,
    /// The router answered at least once.
    asked: bool,
    mapped: Option<String>,
    door: Door,
    skip: Vec<(String, Instant)>,
    next_door: Instant,
    pub doors: Arc<Doors>,
}

impl Reach {
    /// The ways for a node with `--listen` address `listen` (or none), a Tor
    /// transport or none, and the VPN lock or none; nothing starts yet.
    pub(crate) fn new(listen: bool, tor: bool, vpn: bool, net: u32, doors: Arc<Doors>) -> Self {
        let now = Instant::now();
        let hold = Duration::from_secs(u64::from(net / 4).clamp(2, 15));
        Self {
            on: !listen && !tor,
            serves: !tor,
            listens: listen,
            vpn,
            here: None,
            hold_until: now + hold,
            portmap: None,
            asked: false,
            mapped: None,
            door: Door::None,
            skip: Vec::new(),
            next_door: now,
            doors,
        }
    }

    /// Listens on a port of this machine and asks the router to send it here,
    /// asking again every quarter epoch (at least every 10 minutes, at most every 5 seconds).
    pub(crate) async fn start(&mut self, engine: &mut Node, tx: &UnboundedSender<Input>, sealing: &Arc<Sealing>) {
        self.doors.set_open(self.serves && self.listens);
        if !self.on {
            return;
        }
        engine.hold_address(true);
        if self.vpn {
            self.asked = true;
            return;
        }
        let any = |p| SocketAddr::from(([0, 0, 0, 0], p));
        let port = match crate::net::listen(any(PORT), tx.clone(), sealing.clone(), self.doors.clone()) {
            Ok(p) => Ok(p),
            Err(_) => crate::net::listen(any(0), tx.clone(), sealing.clone(), self.doors.clone()),
        };
        match port {
            Ok(p) => {
                self.here = Some(any(p));
                let every = Duration::from_secs(u64::from(engine.status().net / 4).clamp(5, 600));
                self.portmap = Some(Portmap::start(p, every, tx.clone()));
            }
            Err(_) => self.asked = true,
        }
    }

    /// The router's answer: the address others dial now, or none.
    pub(crate) fn mapped(&mut self, engine: &mut Node, addr: Option<String>) {
        n333_modkit::outln!(
            "{} router {}",
            crate::node::unix_now(),
            addr.as_deref().map_or_else(|| "opened no port".to_string(), |a| format!("sends {a} here"))
        );
        self.asked = true;
        self.mapped = addr.clone();
        engine.set_listen(addr);
        self.doors.set_open(self.serves && (self.listens || self.mapped.is_some()));
    }

    /// News of this node's own door.
    pub(crate) fn door_event(&mut self, engine: &mut Node, e: Event) {
        let now = Instant::now();
        let door = std::mem::replace(&mut self.door, Door::None);
        self.door = match (e, door) {
            (Event::Open(a), Door::Opening(o, stop)) if o == a => {
                engine.set_door(Some(a.clone()));
                Door::Open(a, stop)
            }
            (Event::Shut(a), Door::Opening(o, _)) if o == a => {
                self.skip.push((a, now + SKIP_FAILED));
                Door::None
            }
            (Event::Shut(a), Door::Open(o, _)) if o == a => {
                self.skip.push((a, now + SKIP_CLOSED));
                engine.set_door(None);
                Door::None
            }
            (_, door) => door,
        };
    }

    /// The status lines: the address the router sends here, this node's door,
    /// and how many doors it holds for others.
    pub(crate) fn lines(&self) -> String {
        let door = match &self.door {
            Door::Open(a, _) => a.as_str(),
            _ => "-",
        };
        let listens = u8::from(self.listens);
        let here = self.here.map_or_else(|| "-".to_string(), |a| a.to_string());
        format!("listens {listens}\nhere {here}\nmapped {}\ndoor {door}\ndoors-held {}\n", self.mapped.as_deref().unwrap_or("-"), self.doors.count())
    }

    /// Gives the router's port back when the node stops.
    pub(crate) async fn stop(&mut self) {
        self.close_door();
        if let Some(p) = self.portmap.as_mut() {
            p.stop().await;
        }
    }

    /// Ends this node's door task, open or still opening.
    fn close_door(&mut self) {
        if let Door::Opening(_, stop) | Door::Open(_, stop) = std::mem::replace(&mut self.door, Door::None) {
            let _ = stop.send(());
        }
    }

    /// Every tick: lets the record go once the node knows where it can be
    /// dialled, and opens or closes the door.
    pub(crate) fn tick(&mut self, engine: &mut Node, ctx: &Ctx) {
        if !self.on {
            return;
        }
        let now = Instant::now();
        let settled = self.asked && (self.mapped.is_some() || matches!(self.door, Door::Open(..)));
        if settled || now >= self.hold_until {
            engine.hold_address(false);
        }
        if self.mapped.is_some() {
            if !matches!(self.door, Door::None) {
                self.close_door();
                engine.set_door(None);
            }
            return;
        }
        if self.asked && matches!(self.door, Door::None) && now >= self.next_door {
            self.open_next(engine, ctx, now);
        }
    }

    /// Starts opening a door at the first candidate not skipped: the one this
    /// node's record states already, if it is among them.
    fn open_next(&mut self, engine: &Node, ctx: &Ctx, now: Instant) {
        let Some(me) = engine.locals().first().map(|l| l.id) else { return };
        self.skip.retain(|(_, until)| *until > now);
        let stated = engine.stated_address();
        let mut cands = engine.door_candidates();
        cands.retain(|(a, _)| !self.skip.iter().any(|(s, _)| s == a));
        if let Some(i) = cands.iter().position(|(a, _)| Some(a.as_str()) == stated.as_deref()) {
            cands.swap(0, i);
        }
        let Some((addr, key)) = cands.into_iter().next() else {
            self.next_door = now + NO_DOOR_WAIT;
            return;
        };
        let (stop, stopped) = oneshot::channel();
        self.door = Door::Opening(addr.clone(), stop);
        tokio::spawn(door::open_door(addr, key, me, ctx.clone(), stopped));
    }
}
