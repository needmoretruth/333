//! Home routers in network namespaces, for the NAT runs (`crate::natscene`,
//! `crate::holes`). The router namespace's bridge stands for the internet, on
//! 203.0.113.0/24 (TEST-NET-3: public-looking, so a node states an address a
//! router reports there, and routed nowhere outside). Each NATed host sits alone
//! behind its own router namespace `g<name>`, which translates with nftables the
//! way one kind of home router does:
//!
//! | kind | mapping | what gets in |
//! |---|---|---|
//! | `full` | one outside port per inside port | anything (full cone) |
//! | `restricted` | the same | from any address the host sent to |
//! | `port` | the same (Linux masquerade keeps the port) | answers only; unsolicited segments dropped |
//! | `port-rst` | the same | answers only; the router answers an unsolicited SYN with a reset (OpenWrt's REJECT) |
//! | `symmetric` | a new outside port per connection (`fully-random`) | answers only |
//! | `cgnat` | a home router (`port`) behind a carrier NAT on 100.64.0.0/10 | answers only |
//!
//! A router may also speak UPnP, NAT-PMP or PCP (`crate::gateway`), adding its
//! port maps to the `ports` map of its `nat` table.

use crate::netns::{self, ROUTER, ns, sh};
use std::io;
use std::path::Path;

/// The internet's first three octets.
pub(crate) const NET: &str = "203.0.113";

/// One kind of home router.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Kind {
    Full,
    Restricted,
    Port,
    PortRst,
    Symmetric,
    Cgnat,
}

impl Kind {
    pub(crate) const fn word(self) -> &'static str {
        match self {
            Self::Full => "full",
            Self::Restricted => "restricted",
            Self::Port => "port",
            Self::PortRst => "port-rst",
            Self::Symmetric => "symmetric",
            Self::Cgnat => "cgnat",
        }
    }
}

/// The internet: the router namespace's bridge, with the open segment's address
/// too (`netns::router`).
pub(crate) fn internet(dir: &Path) -> io::Result<()> {
    netns::router(dir)?;
    ns(ROUTER, &["ip", "addr", "add", &format!("{NET}.1/24"), "dev", "br0"]).map(drop)
}

/// A host on the internet at `203.0.113.<last>`; its link is `v<name>`.
pub(crate) fn public(name: &str, last: u8) -> io::Result<String> {
    netns::host(name)?;
    netns::wire(name)?;
    let (v, p) = (format!("v{name}"), format!("p{name}"));
    ns(ROUTER, &["ip", "link", "set", &p, "master", "br0", "up"])?;
    let ip = format!("{NET}.{last}");
    ns(name, &["ip", "addr", "add", &format!("{ip}/24"), "dev", &v])?;
    ns(name, &["ip", "link", "set", &v, "up"])?;
    Ok(ip)
}

/// A veth pair `a_if` in namespace `a` and `b_if` in `b`.
fn link(a: &str, a_if: &str, b: &str, b_if: &str) -> io::Result<()> {
    sh(&["ip", "link", "add", a_if, "type", "veth", "peer", "name", b_if])?;
    sh(&["ip", "link", "set", a_if, "netns", a])?;
    sh(&["ip", "link", "set", b_if, "netns", b])?;
    ns(a, &["ip", "link", "set", a_if, "up"])?;
    ns(b, &["ip", "link", "set", b_if, "up"]).map(drop)
}

/// The carrier NAT `k<name>` of one home: on the internet at
/// `203.0.113.<150 + seg>`, 100.64.0.1/24 inside. Each home has its own, so two
/// carrier homes never need the carrier to hairpin.
fn carrier(dir: &Path, name: &str, seg: u8) -> io::Result<()> {
    let k = format!("k{name}");
    netns::host(&k)?;
    netns::wire(&k)?;
    let (v, p) = (format!("v{k}"), format!("p{k}"));
    ns(ROUTER, &["ip", "link", "set", &p, "master", "br0", "up"])?;
    ns(&k, &["ip", "addr", "add", &format!("{NET}.{}/24", 150 + u16::from(seg)), "dev", &v])?;
    ns(&k, &["ip", "link", "set", &v, "up"])?;
    ns(&k, &["sysctl", "-qw", "net.ipv4.ip_forward=1"])?;
    let rules = format!(
        "table ip nat {{\n chain post {{\n  type nat hook postrouting priority 100;\n  ip saddr 100.64.0.0/10 oifname \"{v}\" masquerade\n }}\n}}\n\
         table ip filter {{\n chain guard {{\n  type filter hook forward priority 0;\n  ct state established,related accept\n  iifname \"{v}\" drop\n }}\n chain inbound {{\n  type filter hook input priority 0;\n  ct state established,related accept\n  iifname \"{v}\" ct state new drop\n }}\n}}\n"
    );
    nft(&k, dir, &rules)
}

fn nft(name: &str, dir: &Path, rules: &str) -> io::Result<()> {
    let file = dir.join(format!("{name}.nft"));
    std::fs::write(&file, rules)?;
    ns(name, &["nft", "-f", &file.to_string_lossy()]).map(drop)
}

/// The rules of a router of `kind` with outside link `wan` (address `wan_ip`)
/// and inside network `192.168.<seg>.0/24` (host at `.2`).
fn rules(kind: Kind, wan: &str, wan_ip: &str, seg: u8) -> String {
    let host = format!("192.168.{seg}.2");
    let masq = if kind == Kind::Symmetric { "masquerade fully-random" } else { "masquerade" };
    let (set, note, pre) = match kind {
        Kind::Full => (String::new(), String::new(), format!("  iifname \"{wan}\" meta l4proto {{ tcp, udp }} th dport 1024-65535 dnat to {host}\n")),
        Kind::Restricted => (
            " set seen {\n  type ipv4_addr\n  flags dynamic, timeout\n  timeout 5m\n }\n".to_string(),
            "add @seen { ip daddr } ".to_string(),
            format!("  iifname \"{wan}\" ip saddr @seen meta l4proto {{ tcp, udp }} th dport 1024-65535 dnat to {host}\n"),
        ),
        _ => (String::new(), String::new(), String::new()),
    };
    // Unsolicited segments to the router itself: dropped, or (port-rst) left to the
    // kernel, which answers with a reset.
    let input = if kind == Kind::PortRst { String::new() } else { format!("  iifname \"{wan}\" ct state new drop\n") };
    format!(
        "table ip nat {{\n map ports {{\n  type inet_service : ipv4_addr . inet_service\n }}\n{set} chain pre {{\n  type nat hook prerouting priority -100;\n  ip daddr {wan_ip} dnat ip to tcp dport map @ports\n{pre} }}\n chain post {{\n  type nat hook postrouting priority 100;\n  ip saddr 192.168.{seg}.0/24 oifname \"{wan}\" {note}{masq}\n }}\n}}\n\
         table ip filter {{\n chain guard {{\n  type filter hook forward priority 0;\n  ct state established,related accept\n  ct status dnat accept\n  iifname \"{wan}\" drop\n }}\n chain inbound {{\n  type filter hook input priority 0;\n  ct state established,related accept\n{input} }}\n}}\n"
    )
}

/// A host `name` alone behind its own router `g<name>` of `kind` (number `seg`
/// among the routers): its address, and the router's outside address.
pub(crate) fn home(dir: &Path, name: &str, kind: Kind, seg: u8) -> io::Result<(String, String)> {
    let g = format!("g{name}");
    netns::host(&g)?;
    let (wan, wan_ip) = if kind == Kind::Cgnat {
        carrier(dir, name, seg)?;
        // The home router is 100.64.0.2 behind its carrier.
        let k = format!("k{name}");
        link(&k, &format!("c{name}"), &g, &format!("w{name}"))?;
        let ip = "100.64.0.2".to_string();
        ns(&k, &["ip", "addr", "add", "100.64.0.1/24", "dev", &format!("c{name}")])?;
        ns(&g, &["ip", "addr", "add", &format!("{ip}/24"), "dev", &format!("w{name}")])?;
        ns(&g, &["ip", "route", "add", "default", "via", "100.64.0.1"])?;
        (format!("w{name}"), ip)
    } else {
        netns::wire(&g)?;
        ns(ROUTER, &["ip", "link", "set", &format!("p{g}"), "master", "br0", "up"])?;
        let ip = format!("{NET}.{}", 100 + seg);
        ns(&g, &["ip", "addr", "add", &format!("{ip}/24"), "dev", &format!("v{g}")])?;
        ns(&g, &["ip", "link", "set", &format!("v{g}"), "up"])?;
        (format!("v{g}"), ip)
    };
    netns::host(name)?;
    link(&g, &format!("l{name}"), name, &format!("v{name}"))?;
    let lan = format!("192.168.{seg}");
    ns(&g, &["ip", "addr", "add", &format!("{lan}.1/24"), "dev", &format!("l{name}")])?;
    ns(name, &["ip", "addr", "add", &format!("{lan}.2/24"), "dev", &format!("v{name}")])?;
    ns(name, &["ip", "route", "add", "default", "via", &format!("{lan}.1")])?;
    ns(&g, &["sysctl", "-qw", "net.ipv4.ip_forward=1"])?;
    nft(&g, dir, &rules(kind, &wan, &wan_ip, seg))?;
    Ok((format!("{lan}.2"), wan_ip))
}

/// Drops every port map of router `g<name>` (the router forgot them, as one
/// that restarts does).
pub(crate) fn forget_ports(name: &str) -> io::Result<()> {
    ns(&format!("g{name}"), &["nft", "flush", "map", "ip", "nat", "ports"]).map(drop)
}
