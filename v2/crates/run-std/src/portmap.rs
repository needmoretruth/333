//! Asking the home router to open a port, so a node behind it can be dialled at
//! an address of its own (design 11.1): UPnP IGD first (most home routers speak
//! it), then PCP, then NAT-PMP (`crab_nat`, the maintained crate for both). Only
//! the router of the machine's own network is asked: the gateway of its default
//! route, and SSDP with a TTL of 1.
//!
//! The mapping is a lease of two hours (RFC 6886's recommendation; a UPnP router
//! that takes permanent ones only gets a permanent one), asked again every few
//! minutes so that a router that restarted, or dropped it, is noticed: the node
//! then stops stating the address (`Input::Mapped(None)`). It is given back when
//! the node stops. A router that reports an outside address that is not public
//! (a carrier NAT's 100.64/10, a private range of a second router in front) gets
//! its mapping given back at once: nobody outside could dial it.

use crate::node::Input;
use crate::upnp::{self, Said};
use crab_nat::{InternetProtocol, PortMapping, PortMappingOptions, PortMappingType, TimeoutConfig, natpmp, pcp};
use std::net::{IpAddr, Ipv4Addr, SocketAddr};
use std::num::NonZeroU16;
use std::time::Duration;
use tokio::sync::mpsc::UnboundedSender;
use tokio::sync::oneshot;

/// How long a mapping is asked for: the two hours RFC 6886 recommends.
const LEASE: u32 = 7200;

/// UPnP's error code for "only permanent leases are supported".
const ONLY_PERMANENT: u16 = 725;

/// A quarter second, doubling, four sends: under four seconds before deciding no
/// router answers PCP or NAT-PMP (the router is one hop away).
const PATIENCE: TimeoutConfig = TimeoutConfig { initial_timeout: Duration::from_millis(250), max_retries: 3, max_retry_timeout: Some(Duration::from_secs(2)) };

/// A port the router sends here.
enum Mapping {
    Upnp { gateway: upnp::Gateway, external: u16, internal: u16, lease: u32, outside: Ipv4Addr },
    Nat { mapping: PortMapping, outside: IpAddr },
}

impl Mapping {
    /// The address others dial.
    fn address(&self) -> SocketAddr {
        match self {
            Self::Upnp { external, outside, .. } => SocketAddr::from((*outside, *external)),
            Self::Nat { mapping, outside } => SocketAddr::new(*outside, mapping.external_port().get()),
        }
    }

    /// Asks for it again; whether the router still grants it (and where).
    async fn renew(&mut self) -> bool {
        match self {
            Self::Upnp { gateway, external, internal, lease, outside } => {
                matches!(gateway.add(*external, *internal, *lease).await, Said::Ok(_)) && gateway.external().await.map(|o| *outside = o).is_some()
            }
            Self::Nat { mapping, outside } => {
                if mapping.renew().await.is_err() {
                    return false;
                }
                match mapping.mapping_type() {
                    PortMappingType::Pcp { external_ip, .. } => *outside = external_ip,
                    PortMappingType::NatPmp => match natpmp::external_address(mapping.gateway(), Some(PATIENCE)).await {
                        Ok(ip) => *outside = IpAddr::V4(ip),
                        Err(_) => return false,
                    },
                }
                true
            }
        }
    }

    /// Gives it back to the router.
    async fn give_back(self) {
        match self {
            Self::Upnp { gateway, external, .. } => drop(gateway.delete(external).await),
            Self::Nat { mapping, .. } => drop(mapping.try_drop().await),
        }
    }
}

/// Whether others on the internet can dial `ip`: not private, carrier NAT,
/// loopback, link-local or unspecified.
#[must_use]
pub(crate) fn public(ip: IpAddr) -> bool {
    match ip {
        IpAddr::V4(v4) => {
            let [a, b, ..] = v4.octets();
            !(v4.is_private() || v4.is_loopback() || v4.is_link_local() || v4.is_unspecified() || v4.is_broadcast() || a == 100 && (64..128).contains(&b))
        }
        IpAddr::V6(v6) => !(v6.is_loopback() || v6.is_unspecified() || v6.is_unicast_link_local() || v6.is_unique_local()),
    }
}

/// Asks UPnP, then PCP, then NAT-PMP for TCP `port` here.
async fn ask(port: u16) -> Option<Mapping> {
    if let Some(gateway) = upnp::find().await {
        let lease = match gateway.add(port, port, LEASE).await {
            Said::Ok(_) => Some(LEASE),
            Said::Error(ONLY_PERMANENT) => matches!(gateway.add(port, port, 0).await, Said::Ok(_)).then_some(0),
            _ => None,
        };
        if let Some(lease) = lease {
            match gateway.external().await {
                Some(outside) => return Some(Mapping::Upnp { gateway, external: port, internal: port, lease, outside }),
                None => drop(gateway.delete(port).await),
            }
        }
    }
    let router = default_gateway()?;
    let internal = NonZeroU16::new(port)?;
    let client = local_toward(SocketAddr::new(router.into(), crab_nat::GATEWAY_PORT)).await?;
    let options = PortMappingOptions { external_port: Some(internal), lifetime_seconds: Some(LEASE), timeout_config: Some(PATIENCE) };
    let request = pcp::BaseMapRequest::new(router.into(), client, InternetProtocol::Tcp, internal);
    if let Ok(mapping) = pcp::port_mapping(request, None, None, options).await {
        let outside = match mapping.mapping_type() {
            PortMappingType::Pcp { external_ip, .. } => external_ip,
            PortMappingType::NatPmp => return None,
        };
        return Some(Mapping::Nat { mapping, outside });
    }
    let mapping = natpmp::port_mapping(router.into(), InternetProtocol::Tcp, internal, options).await.ok()?;
    match natpmp::external_address(router.into(), Some(PATIENCE)).await {
        Ok(ip) => Some(Mapping::Nat { mapping, outside: IpAddr::V4(ip) }),
        Err(_) => {
            drop(mapping.try_drop().await);
            None
        }
    }
}

/// This machine's address on the way to `to` (no packet is sent).
async fn local_toward(to: SocketAddr) -> Option<IpAddr> {
    let s = crate::egress::udp(SocketAddr::from((Ipv4Addr::UNSPECIFIED, 0))).ok()?;
    s.connect(to).await.ok()?;
    Some(s.local_addr().ok()?.ip())
}

/// The gateway of the default IPv4 route (Linux: `/proc/net/route`; elsewhere
/// only UPnP is asked).
fn default_gateway() -> Option<Ipv4Addr> {
    let table = std::fs::read_to_string("/proc/net/route").ok()?;
    table.lines().skip(1).find_map(|l| {
        let mut f = l.split_whitespace();
        let (dest, gw) = (f.nth(1)?, f.next()?);
        (dest == "00000000").then(|| u32::from_str_radix(gw, 16).ok()).flatten().map(|g| Ipv4Addr::from(g.to_le_bytes()))
    })
}

/// The mapping task, until told to stop.
pub(crate) struct Portmap {
    stop: Option<oneshot::Sender<()>>,
    done: Option<oneshot::Receiver<()>>,
}

impl Portmap {
    /// Asks for TCP `port` and keeps the mapping, every `every` asking again;
    /// each change of the address others can dial goes to the loop.
    pub(crate) fn start(port: u16, every: Duration, to_node: UnboundedSender<Input>) -> Self {
        let (stop, mut stopped) = oneshot::channel();
        let (finished, done) = oneshot::channel();
        tokio::spawn(async move {
            let mut held: Option<Mapping> = None;
            let mut said: Option<Option<String>> = None;
            loop {
                let kept = match held.as_mut() {
                    Some(m) => m.renew().await,
                    None => false,
                };
                if !kept {
                    held = ask(port).await;
                }
                if let Some(m) = held.take_if(|m| !public(m.address().ip())) {
                    m.give_back().await;
                }
                let now = held.as_ref().map(|m| m.address().to_string());
                if said.as_ref() != Some(&now) {
                    let _ = to_node.send(Input::Mapped(now.clone()));
                    said = Some(now);
                }
                tokio::select! {
                    () = tokio::time::sleep(every) => {}
                    _ = &mut stopped => break,
                }
            }
            if let Some(m) = held {
                m.give_back().await;
            }
            let _ = finished.send(());
        });
        Self { stop: Some(stop), done: Some(done) }
    }

    /// Gives the mapping back, waiting at most a second and a half for the router.
    pub(crate) async fn stop(&mut self) {
        if let (Some(stop), Some(done)) = (self.stop.take(), self.done.take()) {
            let _ = stop.send(());
            let _ = tokio::time::timeout(Duration::from_millis(1500), done).await;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_public_addresses_are_stated() {
        for ip in ["10.1.2.3", "172.16.0.1", "192.168.1.1", "100.64.0.9", "100.127.255.1", "127.0.0.1", "169.254.1.1", "0.0.0.0"] {
            assert!(!public(ip.parse().unwrap_or(IpAddr::V4(Ipv4Addr::LOCALHOST))), "{ip}");
        }
        for ip in ["203.0.113.5", "100.128.0.1", "8.8.8.8", "2001:db8::1"] {
            assert!(public(ip.parse().unwrap_or(IpAddr::V4(Ipv4Addr::LOCALHOST))), "{ip}");
        }
    }
}
