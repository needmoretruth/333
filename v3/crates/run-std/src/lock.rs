//! The node's VPN lock (`vpn` in the settings): it watches the chosen VPN, opens
//! the way out through it while it is up (`crate::egress`), shuts it while it is
//! down, and keeps the node's listening port on the VPN's address.
//!
//! Under the lock nothing of the node shows on the networks outside the VPN: no
//! beacons to the local network, no router asked for a port (`crate::reach`).
//! The meeting points, the BitTorrent DHT, the doors and every connection to
//! other nodes go through the VPN, and the programs beside the node through its
//! proxy (`crate::proxy`).

use crate::egress::{self, Egress};
use crate::node::Input;
use crate::seal::Sealing;
use crate::vpn::{self, Choice, Tunnel};
use std::net::SocketAddr;
use std::sync::Arc;
use tokio::sync::mpsc::UnboundedSender;
use tokio::task::AbortHandle;

/// What changed at a look.
#[derive(Debug, Default, PartialEq, Eq)]
pub(crate) struct Change {
    /// The VPN went down or came up as another interface: the connections open
    /// are bound to one that is gone, and close.
    pub(crate) lost: bool,
    /// The VPN is up as a new interface: the node may look for others at once.
    pub(crate) up: bool,
}

/// The lock of a running node.
pub(crate) struct Lock {
    choice: Choice,
    /// The node keeps to Tor and its Tor is off (`crate::hold`): it goes through a
    /// VPN, but not through an interface picked as one that is none, such as the
    /// home network's own, whose address is this computer's.
    only_vpn: bool,
    /// The interface chosen is up and refused for that.
    pub(crate) refused: bool,
    up: Option<Tunnel>,
    /// The port the node listens on through the VPN, if it listens.
    port: Option<u16>,
    listener: Option<AbortHandle>,
    /// The proxy's loopback port.
    pub(crate) proxy: u16,
    tx: UnboundedSender<Input>,
    sealing: Arc<Sealing>,
    doors: Arc<crate::door::Doors>,
}

impl Lock {
    /// Locks the node to `choice`: nothing leaves until the VPN is seen up. The
    /// node's listening address keeps its port, on the VPN's address.
    ///
    /// # Errors
    /// When the proxy finds no loopback port.
    pub(crate) fn start(
        choice: Choice,
        only_vpn: bool,
        s: &crate::home::Settings,
        tx: UnboundedSender<Input>,
        sealing: Arc<Sealing>,
        doors: Arc<crate::door::Doors>,
    ) -> std::io::Result<Self> {
        egress::set(Egress::Shut);
        egress::set_resolvers(s.vpn_dns.iter().filter_map(|r| r.parse().ok()).collect());
        let listen: Option<SocketAddr> = s.bind.as_ref().or(s.listen.as_ref()).and_then(|l| l.parse().ok());
        let proxy = crate::proxy::start()?;
        let mut lock = Self { choice, only_vpn, refused: false, up: None, port: listen.map(|l| l.port()), listener: None, proxy, tx, sealing, doors };
        lock.look();
        Ok(lock)
    }

    /// The VPN's interface now; returns what changed.
    pub(crate) fn look(&mut self) -> Change {
        let seen = vpn::interfaces();
        let found = vpn::interface(&self.choice, &seen);
        self.refused = self.only_vpn && found.is_some_and(|s| !s.looks_vpn());
        let now = found.filter(|_| !self.refused).and_then(vpn::Seen::tunnel);
        if now == self.up {
            return Change::default();
        }
        let was = std::mem::replace(&mut self.up, now);
        let name = &self.choice.name;
        if let Some(l) = self.listener.take() {
            l.abort();
        }
        match now {
            None => {
                egress::set(Egress::Shut);
                println!("{} vpn {name} off: nothing leaves", crate::node::unix_now());
                Change { lost: true, up: false }
            }
            Some(t) => {
                egress::set(Egress::Vpn(t));
                let at = [t.v4.map(std::net::IpAddr::V4), t.v6.map(std::net::IpAddr::V6)].into_iter().flatten().map(|a| a.to_string()).collect::<Vec<_>>();
                println!("{} vpn {name} on at {}: connections go through it alone", crate::node::unix_now(), at.join(" "));
                if let Some(port) = self.port {
                    let any = SocketAddr::from(([0, 0, 0, 0], port));
                    match crate::net::listen_held(any, self.tx.clone(), self.sealing.clone(), self.doors.clone()) {
                        Ok((_, h)) => self.listener = Some(h),
                        Err(e) => println!("{} vpn {name}: cannot listen on port {port}: {e}", crate::node::unix_now()),
                    }
                }
                Change { lost: was.is_some(), up: true }
            }
        }
    }

    /// Whether the VPN is up.
    pub(crate) const fn up(&self) -> bool {
        self.up.is_some()
    }

    /// The status line: `vpn NAME up=0|1 socks=127.0.0.1:PORT`.
    pub(crate) fn line(&self) -> String {
        format!("vpn {} up={} socks=127.0.0.1:{}\n", self.choice.name, u8::from(self.up.is_some()), self.proxy)
    }
}
