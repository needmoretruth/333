//! Wi-Fi: the board joins the network the computer put in and dials other
//! nodes over TCP itself, so a powered board is a node with no computer beside
//! it. The way OfflineCoin's firmware for the same board does it (esp-radio
//! station, embassy-net with DHCP), with one task per connection.
//!
//! Only bytes move here: what they mean, sealing included, is n333-zero's
//! [`n333_zero::board::Board`]. The node's loop hands in orders ([`Net::open`],
//! [`Net::send`], [`Net::close`]) and takes [`Event`]s; [`Net::wake`] tells it
//! when there are some. The clock comes from SNTP (`time.rs`) over the same
//! network.

use alloc::boxed::Box;
use alloc::collections::VecDeque;
use alloc::format;
use alloc::rc::Rc;
use alloc::string::String;
use alloc::vec;
use alloc::vec::Vec;
use core::cell::RefCell;
use core::net::{Ipv4Addr, SocketAddrV4};
use embassy_executor::Spawner;
use embassy_futures::select::{Either, Either3, select, select3};
use embassy_net::tcp::TcpSocket;
use embassy_net::{Runner, Stack, StackResources};
use embassy_sync::blocking_mutex::raw::NoopRawMutex;
use embassy_sync::signal::Signal;
use embassy_time::{Duration, Timer, with_timeout};
use embedded_io_async::Write as _;
use esp_hal::peripherals::WIFI;
use esp_println::println;
use esp_radio::wifi::sta::StationConfig;
use esp_radio::wifi::{AuthenticationMethodConfig, Config, Interface, WifiController};
use n333_engine::ConnId;
use n333_zero::settings::Wifi;

/// Connections at once: the node's eight neighbours and a few dials beside.
pub const SLOTS: usize = 12;
/// Each connection's TCP buffers, each way (in PSRAM).
const BUFFER: usize = 8 * 1024;
/// How long a dial may take.
const DIAL: Duration = Duration::from_secs(10);
/// Silence after which a connection is taken as dead: `333-nano` keeps idle
/// connections open, and keep-alives keep a live one from it.
const IDLE: Duration = Duration::from_secs(300);
const KEEP_ALIVE: Duration = Duration::from_secs(60);
/// Events held for the node before connections stop reading.
const BACKLOG: usize = 64;
/// The first wait before joining again, and the longest.
const RETRY: Duration = Duration::from_secs(3);
const LONGEST_RETRY: Duration = Duration::from_secs(60);
/// How long `leave-wifi` keeps the board off the Wi-Fi.
const AWAY: Duration = Duration::from_secs(60);
/// TCP sockets, and one each for DNS and SNTP.
const SOCKETS: usize = SLOTS + 4;

/// What happened on the network.
pub enum Event {
    /// A connection asked for is open.
    Opened(ConnId),
    /// It could not open, or it closed from the other side.
    Failed(ConnId),
    /// Bytes came in.
    Data(ConnId, Vec<u8>),
    /// All sent so far is written.
    Written(ConnId),
    /// An SNTP server (named) gave the time, in Unix seconds.
    Time(u64, String),
}

#[derive(Default)]
struct Slot {
    /// The node's connection it carries, and where to.
    conn: Option<(ConnId, SocketAddrV4)>,
    outgoing: VecDeque<Vec<u8>>,
    /// The node closed it.
    closing: bool,
}

/// What the tasks share with the node's loop (one executor: no locks).
#[derive(Default)]
pub struct Hub {
    slots: [Slot; SLOTS],
    /// Connections asked for while every slot was busy, in order: each takes
    /// the next slot that frees (failing them at once had the node dial
    /// again and again, hundreds of times an epoch).
    waiting: VecDeque<(ConnId, SocketAddrV4)>,
    events: VecDeque<Event>,
    /// The address DHCP gave, once joined.
    pub address: Option<Ipv4Addr>,
    /// The signal strength (dBm) when last asked.
    pub rssi: Option<i32>,
    /// Times joined.
    pub joins: u32,
    /// Bytes in and out over Wi-Fi in all.
    pub bytes: (u64, u64),
}

impl Hub {
    /// An event for the node.
    pub fn push(&mut self, e: Event) {
        self.events.push_back(e);
    }
}

type Shared = Rc<RefCell<Hub>>;
type Poke = Rc<Signal<NoopRawMutex, ()>>;

/// The node loop's handle on the network.
pub struct Net {
    hub: Shared,
    pokes: Vec<Poke>,
    wake: Poke,
    /// Asks the Wi-Fi to leave for [`AWAY`] (`leave-wifi` on the cable).
    away: Poke,
}

impl Net {
    /// What the node's loop waits on: something happened.
    pub fn wake(&self) -> Poke {
        self.wake.clone()
    }

    /// Leaves the Wi-Fi for [`AWAY`], then joins again: to see the node
    /// come back after a drop.
    pub fn leave(&self) {
        self.away.signal(());
    }

    /// The shared state, for status lines.
    pub fn hub(&self) -> core::cell::Ref<'_, Hub> {
        self.hub.borrow()
    }

    /// Dials `addr` for connection `conn`, at once or when a slot frees;
    /// false when it cannot be (not an IPv4 `ip:port`).
    pub fn open(&self, conn: ConnId, addr: &str) -> bool {
        let Ok(to) = addr.parse::<SocketAddrV4>() else { return false };
        let mut hub = self.hub.borrow_mut();
        let Some(i) = hub.slots.iter().position(|s| s.conn.is_none()) else {
            hub.waiting.push_back((conn, to));
            return true;
        };
        if let Some(s) = hub.slots.get_mut(i) {
            *s = Slot { conn: Some((conn, to)), ..Slot::default() };
        }
        self.poke(i);
        true
    }

    /// Queues `bytes` on `conn`.
    pub fn send(&self, conn: ConnId, bytes: Vec<u8>) {
        if let Some(i) = self.slot_of(conn) {
            if let Some(s) = self.hub.borrow_mut().slots.get_mut(i) {
                s.outgoing.push_back(bytes);
            }
            self.poke(i);
        }
    }

    /// Ends `conn`; nothing more is said of it.
    pub fn close(&self, conn: ConnId) {
        self.hub.borrow_mut().waiting.retain(|(c, _)| *c != conn);
        if let Some(i) = self.slot_of(conn) {
            if let Some(s) = self.hub.borrow_mut().slots.get_mut(i) {
                s.closing = true;
            }
            self.poke(i);
        }
    }

    /// The next event.
    pub fn next(&self) -> Option<Event> {
        let mut hub = self.hub.borrow_mut();
        let e = hub.events.pop_front();
        if hub.events.len() == BACKLOG - 1 {
            // Connections that stopped reading for the backlog read again.
            drop(hub);
            self.pokes.iter().for_each(|p| p.signal(()));
        }
        e
    }

    fn slot_of(&self, conn: ConnId) -> Option<usize> {
        self.hub.borrow().slots.iter().position(|s| s.conn.is_some_and(|(c, _)| c == conn) && !s.closing)
    }

    fn poke(&self, i: usize) {
        if let Some(p) = self.pokes.get(i) {
            p.signal(());
        }
    }
}

fn say(hub: &Shared, wake: &Poke, e: Event) {
    hub.borrow_mut().events.push_back(e);
    wake.signal(());
}

/// Joins `wifi`, keeps the time from its servers, and starts the connection
/// tasks; `None` when Wi-Fi cannot start.
pub fn start(spawner: Spawner, device: WIFI<'static>, wifi: &Wifi, seed: u64) -> Option<Net> {
    let auth = if wifi.password.is_empty() {
        AuthenticationMethodConfig::Open
    } else {
        AuthenticationMethodConfig::Wpa2Personal(wifi.password.as_str().try_into().ok()?)
    };
    let station = StationConfig::default().with_ssid(wifi.ssid.as_str().try_into().ok()?).with_authentication(auth);
    let mut controller = WifiController::new(device, Default::default()).ok()?;
    controller.set_config(&Config::Station(station)).ok()?;
    let resources = Box::leak(Box::new(StackResources::<SOCKETS>::new()));
    let (stack, runner) = embassy_net::new(Interface::station(), embassy_net::Config::dhcpv4(Default::default()), resources, seed);
    let (hub, wake) = (Shared::default(), Poke::default());
    spawner.spawn(run_stack(runner).ok()?);
    let away = Poke::default();
    spawner.spawn(stay_joined(controller, stack, hub.clone(), away.clone()).ok()?);
    spawner.spawn(crate::time::keep_time(stack, wifi.time.clone(), hub.clone(), wake.clone()).ok()?);
    let mut pokes = Vec::new();
    for i in 0..SLOTS {
        let poke = Poke::default();
        spawner.spawn(connection(stack, hub.clone(), i, poke.clone(), wake.clone()).ok()?);
        pokes.push(poke);
    }
    Some(Net { hub, pokes, wake, away })
}

#[embassy_executor::task]
async fn run_stack(mut runner: Runner<'static, Interface>) {
    runner.run().await;
}

/// Keeps the board on the network: joins, says the address DHCP gave, notes
/// the signal, and joins again after a drop, waiting longer each time it fails.
#[embassy_executor::task]
async fn stay_joined(mut controller: WifiController<'static>, stack: Stack<'static>, hub: Shared, away: Poke) {
    let mut wait = RETRY;
    loop {
        match controller.connect_async().await {
            Ok(_) => {
                wait = RETRY;
                hub.borrow_mut().joins += 1;
                if with_timeout(Duration::from_secs(30), stack.wait_config_up()).await.is_ok() {
                    let address = stack.config_v4().map(|c| c.address.address());
                    hub.borrow_mut().address = address;
                    if let Some(a) = address {
                        println!("zero: joined Wi-Fi, address {a}");
                    }
                }
                loop {
                    hub.borrow_mut().rssi = controller.rssi().ok();
                    let ended = select3(controller.wait_for_disconnect_async(), Timer::after(Duration::from_secs(30)), away.wait());
                    match ended.await {
                        Either3::First(_) => break,
                        Either3::Second(()) => {}
                        Either3::Third(()) => {
                            println!("zero: leaving Wi-Fi for {} s, as asked", AWAY.as_secs());
                            let _ = controller.disconnect_async().await;
                            Timer::after(AWAY).await;
                            break;
                        }
                    }
                }
                hub.borrow_mut().address = None;
                println!("zero: left Wi-Fi; joining again");
            }
            // The reason only: the log does not name the home network.
            Err(e) => {
                let why = match e {
                    esp_radio::wifi::ConnectionError::Failed(info) => format!("{:?}", info.reason),
                    other => format!("{other:?}"),
                };
                println!("zero: could not join Wi-Fi ({why}); trying again in {} s", wait.as_secs());
            }
        }
        Timer::after(wait).await;
        wait = (wait + wait).min(LONGEST_RETRY);
    }
}

/// One connection slot: waits for an order, dials, then carries bytes both
/// ways until either side ends it.
#[embassy_executor::task(pool_size = SLOTS)]
async fn connection(stack: Stack<'static>, hub: Shared, i: usize, poke: Poke, wake: Poke) {
    let rx: &'static mut [u8] = Box::leak(vec![0u8; BUFFER].into_boxed_slice());
    let tx: &'static mut [u8] = Box::leak(vec![0u8; BUFFER].into_boxed_slice());
    let mut buf = vec![0u8; 1460];
    loop {
        let order = hub.borrow().slots.get(i).and_then(|s| s.conn.filter(|_| !s.closing));
        let Some((conn, to)) = order else {
            // A slot closed before it dialled frees, and may take one waiting.
            free(&hub, i);
            if hub.borrow().slots.get(i).is_none_or(|s| s.conn.is_none()) {
                poke.wait().await;
            }
            continue;
        };
        let mut socket = TcpSocket::new(stack, &mut *rx, &mut *tx);
        socket.set_timeout(Some(IDLE));
        socket.set_keep_alive(Some(KEEP_ALIVE));
        let up = stack.is_config_up() && with_timeout(DIAL, socket.connect(to)).await.is_ok_and(|r| r.is_ok());
        if !up {
            socket.abort();
            free(&hub, i);
            say(&hub, &wake, Event::Failed(conn));
            continue;
        }
        say(&hub, &wake, Event::Opened(conn));
        let ended_here = carry(&mut socket, &hub, i, conn, &poke, &wake, &mut buf).await;
        socket.close();
        let _ = with_timeout(Duration::from_secs(2), socket.flush()).await;
        socket.abort();
        free(&hub, i);
        if !ended_here {
            say(&hub, &wake, Event::Failed(conn));
        }
    }
}

/// Frees slot `i` for the next connection waiting, if any.
fn free(hub: &Shared, i: usize) {
    let mut h = hub.borrow_mut();
    let next = if i < SLOTS { h.waiting.pop_front() } else { None };
    if let Some(s) = h.slots.get_mut(i) {
        *s = Slot { conn: next, ..Slot::default() };
    }
}

/// Carries bytes until the node closes the connection (true) or the other
/// side or the network does (false).
async fn carry(socket: &mut TcpSocket<'_>, hub: &Shared, i: usize, conn: ConnId, poke: &Poke, wake: &Poke, buf: &mut [u8]) -> bool {
    loop {
        let (next, closing) = {
            let mut h = hub.borrow_mut();
            let Some(s) = h.slots.get_mut(i) else { return true };
            (s.outgoing.pop_front(), s.closing)
        };
        if closing {
            return true;
        }
        if let Some(bytes) = next {
            if socket.write_all(&bytes).await.is_err() {
                return false;
            }
            hub.borrow_mut().bytes.1 += bytes.len() as u64;
            if hub.borrow().slots.get(i).is_some_and(|s| s.outgoing.is_empty()) {
                say(hub, wake, Event::Written(conn));
            }
            continue;
        }
        if hub.borrow().events.len() >= BACKLOG {
            // The node is behind: leave the bytes in the socket until it reads.
            poke.wait().await;
            continue;
        }
        match select(socket.read(buf), poke.wait()).await {
            Either::First(Ok(0) | Err(_)) => return false,
            Either::First(Ok(n)) => {
                let bytes = buf.get(..n).unwrap_or_default().to_vec();
                hub.borrow_mut().bytes.0 += n as u64;
                say(hub, wake, Event::Data(conn, bytes));
            }
            Either::Second(()) => {}
        }
    }
}

/// The state of the network as status lines.
pub fn status(net: Option<&Net>) -> String {
    let Some(net) = net else { return String::from("off") };
    let h = net.hub();
    let open = h.slots.iter().filter(|s| s.conn.is_some()).count();
    let address = h.address.map_or_else(|| String::from("-"), |a| alloc::format!("{a}"));
    let rssi = h.rssi.map_or_else(|| String::from("-"), |r| alloc::format!("{r}"));
    alloc::format!(
        "joined={} address={address} rssi={rssi} joins={} connections={open} waiting={} in={} out={}",
        u8::from(h.address.is_some()),
        h.joins,
        h.waiting.len(),
        h.bytes.0,
        h.bytes.1
    )
}
