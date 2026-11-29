//! The entry sources that need sockets of their own: same-network beacons,
//! meeting points, the mainline rendezvous, and the contact file. Each only offers
//! candidates to the engine, which decides whom to dial (`n333_engine::Source`).
//!
//! A fresh install finds the network with no settings: the program ships a list
//! of meeting points and of mainline bootstrap nodes (program defaults, not
//! protocol). The user adds to them, drops the built-in lists, or turns any source
//! off. Names are resolved when used, off the event loop, and a name that does not
//! resolve only means that source gives nothing this time.

use crate::home::Settings;
use crate::node::{Input, Node, unix_now};
use crate::socks::Via;
use n333_engine::Source;
use n333_msg::Beacon;
use n333_wire::Identity;
use std::net::{IpAddr, Ipv4Addr, SocketAddr, SocketAddrV4, UdpSocket};
use std::time::Duration;
use tokio::sync::mpsc::UnboundedSender;

/// FROZEN: the UDP port of same-network beacons (every node of every 333 network
/// must listen on the same one to hear the others).
pub const BEACON_PORT: u16 = 3333;

/// Built-in meeting points (program default): the meeting points of known
/// operators. Anyone can run one; a meeting point can hide or choose records but
/// never forge one, and it learns each visitor's address.
pub const DEFAULT_MEETS: &[&str] = &["meet.the333.dev:3330"];

/// Built-in mainline DHT bootstrap nodes (program default): the ones Transmission
/// ships (`DefaultBootstraps` in `tr-dht.cc`), which include libtorrent's default
/// (`dht_bootstrap_nodes`).
pub const DEFAULT_MAINLINE: &[&str] = &["dht.transmissionbt.com:6881", "router.bittorrent.com:6881", "dht.libtorrent.org:25401"];

/// How often a node on the network announces itself in the mainline DHT, plus up
/// to [`ANNOUNCE_SPREAD`] seconds drawn from the OS (program default). Mainline nodes
/// drop an announced peer after 32 minutes (jech/dht, which Transmission uses) or
/// 45 (libtorrent); Transmission announces every 25 to 28 minutes.
pub const ANNOUNCE_EVERY: u64 = 25 * 60;

/// The random spread of mainline announces, in seconds.
pub const ANNOUNCE_SPREAD: u64 = 180;

/// How long resolving one name may take before the source gives nothing.
const RESOLVE: Duration = Duration::from_secs(5);

/// The port of the onion service a Tor transport publishes (program default): the
/// node's address is `<56 characters>.onion:3333`.
pub const ONION_PORT: u16 = 3333;

/// Resolves `HOST:PORT` (or reads `IP:PORT`) without blocking the event loop.
pub(crate) async fn resolve(name: &str) -> Vec<SocketAddr> {
    match tokio::time::timeout(RESOLVE, tokio::net::lookup_host(name)).await {
        Ok(Ok(found)) => found.collect(),
        _ => Vec::new(),
    }
}

/// Seconds until the next mainline announce.
fn announce_period() -> u64 {
    let mut b = [0u8; 8];
    let _ = getrandom::fill(&mut b);
    ANNOUNCE_EVERY + u64::from_le_bytes(b) % (ANNOUNCE_SPREAD + 1)
}

/// What an entry source found.
#[derive(Debug)]
pub(crate) enum Arrival {
    /// A beacon from this address.
    Beacon(IpAddr, Beacon),
    /// Signed address records a meeting point handed out.
    Records(Vec<Vec<u8>>),
    /// Addresses announced in the mainline DHT.
    Peers(Vec<SocketAddr>),
}

/// The lines of a contact file: `[IDENTITY@]IP:PORT`, `#` starts a comment.
#[must_use]
pub fn read_contacts(text: &str) -> Vec<(SocketAddr, Option<Identity>)> {
    text.lines()
        .filter_map(|l| {
            let l = l.split('#').next()?.trim();
            match l.split_once('@') {
                Some((id, addr)) => Some((addr.parse().ok()?, Some(Identity::parse(id)?))),
                None => Some((l.parse().ok()?, None)),
            }
        })
        .collect()
}

fn addrs<T: std::str::FromStr>(list: &[String]) -> Vec<T> {
    list.iter().filter_map(|a| a.parse().ok()).collect()
}

/// The sources of a running node.
pub(crate) struct Sources {
    net: u32,
    listen: Option<SocketAddr>,
    beacon_out: Option<UdpSocket>,
    meets: Vec<String>,
    mainline: Vec<String>,
    next_beacon: u64,
    next_meet: u64,
    /// The next search while the node needs entry.
    next_mainline: u64,
    /// The next announce while it is on the network.
    next_announce: u64,
    needed: bool,
    /// Visits and searches since the node began to need entry, for the backoff.
    meet_tries: u32,
    search_tries: u32,
    /// Whether this run left its address record at the meeting points yet.
    left: bool,
}

/// The wait after try `tries` while the node needs entry: 2, 4, 8 ... seconds up
/// to an eighth of an epoch, at most ten minutes. On the clock, not the epoch: at
/// the real epoch length an eighth of one is 41 minutes.
fn backoff(tries: u32, len: u64) -> u64 {
    (2u64 << tries.min(20)).min((len / 8).clamp(2, 600))
}

impl Sources {
    /// Starts the sources: offers the contact file, gives the seeds, and listens
    /// for beacons.
    pub(crate) fn start(s: &Settings, engine: &mut Node, tx: &UnboundedSender<Input>) -> Self {
        if let Some(text) = s.contacts.as_deref().and_then(|p| std::fs::read_to_string(p).ok()) {
            for (addr, id) in read_contacts(&text) {
                engine.offer(Source::File, addr, id);
            }
        }
        engine.add_seeds(&addrs(&s.seeds));
        let listen: Option<SocketAddr> = s.listen.as_deref().and_then(|l| l.parse().ok());
        let mut beacon_out = None;
        if s.nearby {
            listen_beacons(tx.clone());
            // Bound to the listening address, the limited broadcast leaves by that
            // address's interface.
            beacon_out = listen.and_then(|l| UdpSocket::bind(SocketAddr::new(l.ip(), 0)).ok()).filter(|u| u.set_broadcast(true).is_ok());
        }
        Self {
            net: s.net,
            listen,
            beacon_out,
            meets: s.meet_points(),
            mainline: s.mainline_bootstrap(),
            next_beacon: 0,
            next_meet: 0,
            next_mainline: 0,
            next_announce: 0,
            needed: false,
            meet_tries: 0,
            search_tries: 0,
            left: false,
        }
    }

    /// Runs what is due: a beacon, a visit to each meeting point, a rendezvous.
    /// Through Tor (`via` not direct) only the visits run, and they leave no
    /// record: a meeting point keeps a record only from the address it names, and
    /// the visit comes from a Tor exit.
    pub(crate) fn due(&mut self, engine: &Node, tx: &UnboundedSender<Input>, via: Via) {
        let Some(genesis) = engine.genesis() else {
            return;
        };
        let (now, len) = (unix_now(), u64::from(self.net));
        let needed = engine.needs_entry();
        if needed && !self.needed {
            (self.next_meet, self.next_mainline, self.meet_tries, self.search_tries) = (now, now, 0, 0);
        }
        self.needed = needed;
        if let (Some(out), Some(l), Some(me)) = (&self.beacon_out, self.listen, engine.locals().first())
            && now >= self.next_beacon
        {
            self.next_beacon = now + (len / 16).clamp(2, 60);
            let b = Beacon { net: self.net, genesis, identity: me.id, port: l.port() };
            let _ = out.send_to(&b.to_bytes(), (Ipv4Addr::BROADCAST, BEACON_PORT));
        }
        let record = engine.own_address_record().filter(|_| via == Via::Direct);
        // The first record of this run goes at once, not after an epoch: others
        // entering find this node only once it is there.
        let first_record = record.is_some() && !self.left;
        if !self.meets.is_empty() && via != Via::Down && (now >= self.next_meet || first_record) && (needed || record.is_some()) {
            self.next_meet = now + if needed { backoff(self.meet_tries, len) } else { len };
            self.meet_tries = self.meet_tries.saturating_add(u32::from(needed));
            self.left |= record.is_some();
            for name in &self.meets {
                let (tx, record, name) = (tx.clone(), record.clone(), name.clone());
                tokio::spawn(async move {
                    let records = crate::meet::visit(name, via, genesis, record, needed).await;
                    let _ = tx.send(Input::Entry(Arrival::Records(records)));
                });
            }
        }
        self.rendezvous(now, len, genesis, tx);
    }

    /// Searches the mainline DHT on the backoff while the node needs entry, and
    /// announces itself on its own timer while others can dial it.
    fn rendezvous(&mut self, now: u64, len: u64, genesis: Identity, tx: &UnboundedSender<Input>) {
        let search = self.needed && now >= self.next_mainline;
        let announce = self.listen.is_some() && now >= self.next_announce;
        if self.mainline.is_empty() || !(search || announce) {
            return;
        }
        if search {
            self.next_mainline = now + backoff(self.search_tries, len);
            self.search_tries = self.search_tries.saturating_add(1);
        }
        if self.listen.is_some() {
            self.next_announce = now + announce_period();
        }
        let (tx, names, port) = (tx.clone(), self.mainline.clone(), self.listen.map(|l| l.port()));
        let mut own = [0u8; 20];
        let _ = getrandom::fill(&mut own);
        let hash = n333_dht::krpc::info_hash(&genesis);
        tokio::spawn(async move {
            let mut boot: Vec<SocketAddrV4> = Vec::new();
            for n in &names {
                boot.extend(resolve(n).await.into_iter().filter_map(|a| if let SocketAddr::V4(v4) = a { Some(v4) } else { None }));
            }
            let peers = crate::mainline::rendezvous(boot, hash, own, port).await;
            let _ = tx.send(Input::Entry(Arrival::Peers(peers)));
        });
    }

    /// Hands what a source found to the engine.
    pub(crate) fn arrived(&self, engine: &mut Node, a: Arrival) {
        match a {
            Arrival::Beacon(ip, b) if Some(b.genesis) == engine.genesis() && b.net == self.net => {
                engine.offer(Source::Nearby, SocketAddr::new(ip, b.port), Some(b.identity))
            }
            Arrival::Beacon(..) => {}
            Arrival::Records(rs) => {
                for r in rs {
                    engine.offer_record(Source::Meet, &r);
                }
            }
            Arrival::Peers(ps) => {
                for p in ps {
                    engine.offer(Source::Mainline, p, None);
                }
            }
        }
    }
}

/// Listens for beacons on [`BEACON_PORT`] (if the port is free).
fn listen_beacons(tx: UnboundedSender<Input>) {
    tokio::spawn(async move {
        let Ok(sock) = tokio::net::UdpSocket::bind((Ipv4Addr::UNSPECIFIED, BEACON_PORT)).await else {
            println!("{} beacon port {BEACON_PORT} is taken; same-network beacons are not heard", unix_now());
            return;
        };
        let mut buf = [0u8; 512];
        while let Ok((n, from)) = sock.recv_from(&mut buf).await {
            if let Some(b) = buf.get(..n).and_then(|d| Beacon::from_bytes(d).ok())
                && tx.send(Input::Entry(Arrival::Beacon(from.ip(), b))).is_err()
            {
                return;
            }
        }
    });
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;

    #[test]
    fn a_contact_file_lists_addresses_and_identities() {
        let id = Identity([0x33; 32]);
        let text = format!("# contacts\n10.0.0.1:3333\n{}@10.0.0.2:3333 # with identity\nnot an address\n", id.text());
        let c = read_contacts(&text);
        assert_eq!(c, vec![("10.0.0.1:3333".parse().unwrap(), None), ("10.0.0.2:3333".parse().unwrap(), Some(id))]);
    }
}
