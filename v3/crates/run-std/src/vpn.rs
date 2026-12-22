//! The VPN the user chose (`vpn` in the settings): which of the machine's network
//! interfaces it is, and whether it is up now.
//!
//! A VPN shows itself to every system as a network interface of its own: Linux
//! names it (`wg0`, `tun0`, `proton0`), Windows gives its adapter the VPN's name
//! (`Mullvad`, `ProtonVPN`, the WireGuard tunnel's), macOS numbers it (`utun4`).
//! The choice is that interface's name; it counts as up while the interface runs
//! and holds an address. macOS numbers its `utun` interfaces anew at each
//! connection, so a choice also keeps the address the interface had: a
//! point-to-point interface that holds that address is the same VPN under a new
//! number.
//!
//! Nothing here decides where a packet goes: `crate::egress` binds each socket to
//! the interface found here, so a VPN whose interface is there while the
//! machine's routes lead outside it (a VPN that only looks on) still carries all
//! of 333 or nothing of it.

use std::net::{IpAddr, Ipv4Addr, Ipv6Addr};
use std::num::NonZeroU32;

/// The user's choice: the interface's name, and the address it had when chosen.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Choice {
    /// The interface's name.
    pub name: String,
    /// An address the interface held when chosen (found again under a new name).
    pub addr: Option<IpAddr>,
}

impl Choice {
    /// Reads the settings value `NAME [ADDRESS]`. A name may hold spaces (a
    /// Windows adapter's), so the address is the last word only when it reads as one.
    #[must_use]
    pub fn parse(v: &str) -> Option<Self> {
        let v = v.trim();
        let (name, addr) = match v.rsplit_once(' ').map(|(n, a)| (n.trim(), a.parse::<IpAddr>())) {
            Some((n, Ok(a))) => (n, Some(a)),
            _ => (v, None),
        };
        (!name.is_empty()).then(|| Self { name: name.to_string(), addr })
    }

    /// The settings value.
    #[must_use]
    pub fn word(&self) -> String {
        match self.addr {
            Some(a) => format!("{} {a}", self.name),
            None => self.name.clone(),
        }
    }

    /// The choice of interface `seen`, keeping one of its addresses.
    #[must_use]
    pub fn of(seen: &Seen) -> Self {
        Self { name: seen.name.clone(), addr: seen.v4().map(IpAddr::V4).or_else(|| seen.v6().map(IpAddr::V6)) }
    }
}

/// The chosen VPN while it is up: what a socket needs to leave through it alone.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Tunnel {
    /// The interface's index (sockets are bound to it on Linux and macOS).
    pub index: NonZeroU32,
    /// Its IPv4 address, if it has one (sockets of that family leave from it).
    pub v4: Option<Ipv4Addr>,
    /// Its IPv6 address, if it has one.
    pub v6: Option<Ipv6Addr>,
}

/// One interface of the machine, its addresses together.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Seen {
    /// Its name.
    pub name: String,
    /// Its addresses.
    pub addrs: Vec<IpAddr>,
    /// Its index, when the system gives one.
    pub index: Option<u32>,
    /// Whether it runs.
    pub up: bool,
    /// Whether it is point to point (how most VPN interfaces show).
    pub p2p: bool,
}

/// The name beginnings of VPN interfaces: WireGuard, OpenVPN and other tunnels,
/// PPP and IPsec, and the names the common VPN apps give theirs.
const VPN_NAMES: [&str; 12] = ["wg", "tun", "tap", "utun", "ppp", "ipsec", "proton", "mullvad", "nordlynx", "wireguard", "openvpn", "vpn"];

impl Seen {
    /// Its first IPv4 address that is not link-local.
    #[must_use]
    pub fn v4(&self) -> Option<Ipv4Addr> {
        self.addrs.iter().find_map(|a| match a {
            IpAddr::V4(v) if !v.is_link_local() && !v.is_loopback() => Some(*v),
            _ => None,
        })
    }

    /// Its first IPv6 address that is not link-local.
    #[must_use]
    pub fn v6(&self) -> Option<Ipv6Addr> {
        self.addrs.iter().find_map(|a| match a {
            IpAddr::V6(v) if !v.is_unicast_link_local() && !v.is_loopback() => Some(*v),
            _ => None,
        })
    }

    /// Whether it looks like a VPN: point to point, or named as VPNs name theirs.
    #[must_use]
    pub fn looks_vpn(&self) -> bool {
        let lower = self.name.to_lowercase();
        let mut words = lower.split(|c: char| !c.is_ascii_alphanumeric());
        self.p2p || words.any(|w| w.ends_with("vpn") || VPN_NAMES.iter().any(|n| w.starts_with(n)))
    }

    /// The tunnel to bind sockets to, when it runs with an index and an address.
    #[must_use]
    pub fn tunnel(&self) -> Option<Tunnel> {
        let index = NonZeroU32::new(self.index?)?;
        let (v4, v6) = (self.v4(), self.v6());
        (self.up && (v4.is_some() || v6.is_some())).then_some(Tunnel { index, v4, v6 })
    }
}

/// The interfaces of this machine with an address, loopback left out, the ones
/// that look like VPNs first.
#[must_use]
pub fn interfaces() -> Vec<Seen> {
    let mut out: Vec<Seen> = Vec::new();
    for i in if_addrs::get_if_addrs().unwrap_or_default() {
        if i.is_loopback() {
            continue;
        }
        let up = i.is_oper_up();
        let (p2p, index, ip) = (i.is_p2p(), i.index, i.ip());
        match out.iter_mut().find(|s| s.name == i.name) {
            Some(s) => {
                s.addrs.push(ip);
                s.up |= up;
                s.p2p |= p2p;
                s.index = s.index.or(index);
            }
            None => out.push(Seen { name: i.name, addrs: vec![ip], index, up, p2p }),
        }
    }
    out.sort_by_key(|s| !s.looks_vpn());
    out
}

/// The interface of the chosen VPN among `seen`, while it is up: the one of that
/// name, else a point-to-point one holding the address the choice kept.
#[must_use]
pub fn interface<'a>(choice: &Choice, seen: &'a [Seen]) -> Option<&'a Seen> {
    let up = |s: &&Seen| s.tunnel().is_some();
    seen.iter().find(|s| s.name == choice.name).filter(up).or_else(|| {
        let addr = choice.addr?;
        seen.iter().filter(|s| s.p2p && s.addrs.contains(&addr)).find(up)
    })
}

/// The chosen VPN among `seen`, while it is up ([`interface`]).
#[must_use]
pub fn find(choice: &Choice, seen: &[Seen]) -> Option<Tunnel> {
    interface(choice, seen).and_then(Seen::tunnel)
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;

    fn seen(name: &str, addrs: &[&str], index: u32, up: bool, p2p: bool) -> Seen {
        Seen { name: name.into(), addrs: addrs.iter().map(|a| a.parse().unwrap()).collect(), index: Some(index), up, p2p }
    }

    #[test]
    fn a_choice_reads_back_with_or_without_its_address() {
        let c = Choice::parse("wg0 10.2.0.2").unwrap();
        assert_eq!((c.name.as_str(), c.addr), ("wg0", Some("10.2.0.2".parse().unwrap())));
        assert_eq!(Choice::parse(&c.word()), Some(c));
        assert_eq!(Choice::parse("Proton VPN").unwrap().name, "Proton VPN", "a Windows adapter's name with a space");
        assert_eq!(Choice::parse("Proton VPN 10.2.0.2").unwrap().name, "Proton VPN");
        assert_eq!(Choice::parse("  "), None);
    }

    #[test]
    fn the_vpn_is_up_only_while_its_interface_runs_with_an_address() {
        let wg = seen("wg0", &["10.2.0.2", "fe80::1"], 7, true, true);
        let eth = seen("eth0", &["192.168.1.5"], 2, true, false);
        let c = Choice::parse("wg0").unwrap();
        let t = find(&c, &[eth.clone(), wg.clone()]).unwrap();
        assert_eq!((t.index.get(), t.v4, t.v6), (7, Some("10.2.0.2".parse().unwrap()), None), "a link-local address is not one to leave from");
        assert_eq!(find(&c, std::slice::from_ref(&eth)), None, "gone");
        assert_eq!(find(&c, &[Seen { up: false, ..wg.clone() }]), None, "not running");
        assert_eq!(find(&c, &[seen("wg0", &["fe80::1"], 7, true, true)]), None, "no address to leave from");
        assert_eq!(find(&Choice::parse("eth0").unwrap(), &[eth]).map(|t| t.index.get()), Some(2), "any interface may be chosen");
    }

    #[test]
    fn a_renumbered_utun_is_found_by_its_address() {
        let c = Choice::parse("utun4 10.64.1.2").unwrap();
        let now = seen("utun6", &["10.64.1.2"], 19, true, true);
        assert_eq!(find(&c, std::slice::from_ref(&now)).map(|t| t.index.get()), Some(19));
        let lan = seen("en0", &["10.64.1.2"], 4, true, false);
        assert_eq!(find(&c, &[lan]), None, "the same address on a network that is not point to point is not the VPN");
    }

    #[test]
    fn vpn_interfaces_are_told_apart() {
        assert!(seen("wg0", &[], 1, true, false).looks_vpn());
        assert!(seen("ProtonVPN", &[], 1, true, false).looks_vpn());
        assert!(seen("Mullvad", &[], 1, true, false).looks_vpn());
        assert!(seen("NordVPN Tunnel", &[], 1, true, false).looks_vpn());
        assert!(seen("utun3", &[], 1, true, false).looks_vpn());
        assert!(!seen("eth0", &[], 1, true, false).looks_vpn());
        assert!(!seen("Wi-Fi", &[], 1, true, false).looks_vpn());
        assert!(seen("enp1s0", &[], 1, true, true).looks_vpn(), "point to point");
    }
}
