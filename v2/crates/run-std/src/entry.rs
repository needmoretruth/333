//! The entry sources that need sockets of their own: same-network beacons,
//! meeting points, the mainline rendezvous, and the contact file. Each only offers
//! candidates to the engine, which decides whom to dial (`n333_engine::Source`).
//!
//! Every source is the user's choice: beacons can be turned off, and meeting
//! points, mainline bootstrap nodes and seed addresses are used only if the user
//! named them. The program names none.

use crate::home::Settings;
use crate::node::{Input, Node, unix_now};
use n333_engine::Source;
use n333_msg::Beacon;
use n333_wire::Identity;
use std::net::{IpAddr, Ipv4Addr, SocketAddr, SocketAddrV4, UdpSocket};
use tokio::sync::mpsc::UnboundedSender;

/// FROZEN: the UDP port of same-network beacons (every node of every 333 network
/// must listen on the same one to hear the others).
pub const BEACON_PORT: u16 = 3333;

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
    meets: Vec<SocketAddr>,
    mainline: Vec<SocketAddrV4>,
    next_beacon: u64,
    next_meet: u64,
    next_mainline: u64,
    needed: bool,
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
            meets: addrs(&s.meets),
            mainline: addrs(&s.mainline),
            next_beacon: 0,
            next_meet: 0,
            next_mainline: 0,
            needed: false,
        }
    }

    /// Runs what is due: a beacon, a visit to each meeting point, a rendezvous.
    pub(crate) fn due(&mut self, engine: &Node, tx: &UnboundedSender<Input>) {
        let Some(genesis) = engine.genesis() else {
            return;
        };
        let (now, len) = (unix_now(), u64::from(self.net));
        let needed = engine.needs_entry();
        if needed && !self.needed {
            (self.next_meet, self.next_mainline) = (now, now);
        }
        self.needed = needed;
        let period = if needed { (len / 8).clamp(2, 600) } else { len };
        if let (Some(out), Some(l), Some(me)) = (&self.beacon_out, self.listen, engine.locals().first())
            && now >= self.next_beacon
        {
            self.next_beacon = now + (len / 16).clamp(2, 60);
            let b = Beacon { net: self.net, genesis, identity: me.id, port: l.port() };
            let _ = out.send_to(&b.to_bytes(), (Ipv4Addr::BROADCAST, BEACON_PORT));
        }
        let record = engine.own_address_record();
        if !self.meets.is_empty() && now >= self.next_meet && (needed || record.is_some()) {
            self.next_meet = now + period;
            for &m in &self.meets {
                let (tx, record) = (tx.clone(), record.clone());
                tokio::spawn(async move {
                    let records = crate::meet::visit(m, genesis, record, needed).await;
                    let _ = tx.send(Input::Entry(Arrival::Records(records)));
                });
            }
        }
        if !self.mainline.is_empty() && now >= self.next_mainline && (needed || self.listen.is_some()) {
            self.next_mainline = now + period;
            let (tx, boot, port) = (tx.clone(), self.mainline.clone(), self.listen.map(|l| l.port()));
            let mut own = [0u8; 20];
            let _ = getrandom::fill(&mut own);
            let hash = n333_dht::krpc::info_hash(&genesis);
            tokio::spawn(async move {
                let peers = crate::mainline::rendezvous(boot, hash, own, port).await;
                let _ = tx.send(Input::Entry(Arrival::Peers(peers)));
            });
        }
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
