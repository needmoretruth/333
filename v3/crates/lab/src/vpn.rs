//! The VPN lock (`n333-lab vpn BIN DIR [SCRIPT]`): `a` begins and `b` joins
//! on the open segment; `v` sits on the same segment, where its routing table
//! reaches `a` and `b` directly, and has a WireGuard tunnel `wg0` to the
//! router, which forwards it out masqueraded (as a VPN provider does). `v`
//! joins with `vpn wg0` set, so every connection of its node must go through
//! the tunnel. A counter on `v`'s link counts every TCP and UDP packet that
//! leaves it with this machine's own address, other than the tunnel's own (UDP
//! to 51820): the leak. Counted beside it: packets the kernel routes out of the
//! link with the VPN's address (its resets to segments of connections already
//! closed take the system's routing table, which here reaches `a` and `b` on
//! the link), and the kernel's other packets (ICMP, such as answers to the VPN
//! server's packets once the tunnel is gone). A capture of the link (`vv.pcap`
//! in DIR) shows each packet that reached the wire.
//!
//! Phases: the VPN on (`v` is counted by `a` and `b`, no leak), the VPN gone
//! (`wg0` deleted, as `wg-quick down` does: no leak, the node says so), the
//! VPN that looks on (`wg0` up, its far end gone: no leak), the VPN back (made
//! again with a new interface number, as `wg-quick up` does: counted again).
//! Last, the control: `direct yes` with the VPN gone, where the counter must
//! see the node's packets on the link, so a zero above means nothing left.
//!
//! With SCRIPT, `SCRIPT STAGE HOME BIN DIR` runs in `v`'s namespace at each
//! phase to take the pictures of 333 Standard.

use crate::netns::{self, LAN, ROUTER, open_host};
use crate::run::{Run, pause};
use crate::scene::NO_DEFAULTS;
use std::io;
use std::path::Path;
use std::time::{Duration, Instant};

/// Epoch length of the lab network, in seconds.
const EPOCH: u64 = 20;

/// The tunnel's addresses: the router's end and `v`'s.
pub(crate) const TUNNEL: (&str, &str) = ("10.34.0.1", "10.34.0.2");

/// The tunnel's UDP port at the router.
pub(crate) const PORT: &str = "51820";

/// The run; `Err` only for a broken lab or a step that never happened.
///
/// # Errors
/// When the namespaces or the processes cannot be set up.
pub(crate) fn vpn_run(bin: &str, dir: &Path, script: Option<&str>) -> io::Result<()> {
    let mut run = Run::new(bin, dir)?;
    let result = scene(&mut run, script);
    run.stop();
    result
}

/// WireGuard keys (private, public) made by `wg`, kept in files readable by
/// the owner only; nothing prints them.
pub(crate) fn keys(dir: &Path, name: &str) -> io::Result<(String, String)> {
    let private = netns::sh(&["wg", "genkey"])?.trim().to_string();
    let file = dir.join(format!("{name}.key"));
    std::fs::write(&file, format!("{private}\n"))?;
    std::fs::set_permissions(&file, std::os::unix::fs::PermissionsExt::from_mode(0o600))?;
    let public = netns::ns_input(ROUTER, &["wg", "pubkey"], &private)?.trim().to_string();
    Ok((file.to_string_lossy().into_owned(), public))
}

/// The router's end: `wgr`, whose traffic leaves masqueraded.
pub(crate) fn far_end(key: &str, peer: &str) -> io::Result<()> {
    let r = |a: &[&str]| netns::ns(ROUTER, a).map(drop);
    r(&["ip", "link", "add", "wgr", "type", "wireguard"])?;
    r(&["wg", "set", "wgr", "listen-port", PORT, "private-key", key, "peer", peer, "allowed-ips", &format!("{}/32", TUNNEL.1)])?;
    r(&["ip", "addr", "add", &format!("{}/24", TUNNEL.0), "dev", "wgr"])?;
    r(&["ip", "link", "set", "wgr", "up"])?;
    r(&["nft", "add", "rule", "ip", "nat", "out", "ip", "saddr", "10.34.0.0/24", "oifname", "br0", "masquerade"])
}

/// The end of host `at`, made as `wg-quick up` makes it: `wg0` with a default route.
pub(crate) fn near_end(at: &str, key: &str, peer: &str) -> io::Result<()> {
    let v = |a: &[&str]| netns::ns(at, a).map(drop);
    v(&["ip", "link", "add", "wg0", "type", "wireguard"])?;
    let endpoint = format!("{LAN}.1:{PORT}");
    v(&["wg", "set", "wg0", "private-key", key, "peer", peer, "endpoint", &endpoint, "allowed-ips", "0.0.0.0/0", "persistent-keepalive", "5"])?;
    v(&["ip", "addr", "add", &format!("{}/24", TUNNEL.1), "dev", "wg0"])?;
    v(&["ip", "link", "set", "wg0", "up"])?;
    v(&["ip", "route", "add", "default", "dev", "wg0"])
}

/// The counters on `v`'s link: the tunnel's packets, packets with the VPN's
/// address, TCP and UDP with the machine's own (the leak), and every other IP
/// packet. IPv6 is off on the link, so
/// the kernel's own neighbour messages do not show.
fn counter() -> io::Result<()> {
    netns::ns("v", &["sysctl", "-qw", "net.ipv6.conf.vv.disable_ipv6=1"])?;
    let rules = format!(
        "table inet leak {{\n counter leak {{}}\n counter through {{}}\n counter other {{}}\n counter vpnsrc {{}}\n chain out {{\n  type filter hook output priority 0;\n  oifname \"vv\" udp dport {PORT} counter name through accept\n  oifname \"vv\" ip saddr 10.34.0.0/24 counter name vpnsrc accept\n  oifname \"vv\" meta l4proto {{ tcp, udp }} counter name leak accept\n  oifname \"vv\" counter name other\n }}\n}}\n"
    );
    netns::ns_input("v", &["nft", "-f", "-"], &rules).map(drop)
}

/// The packets a named counter saw since it was last read, and resets it.
fn take(name: &str) -> u64 {
    let out = netns::ns("v", &["nft", "reset", "counter", "inet", "leak", name]).unwrap_or_default();
    out.split_whitespace().skip_while(|w| *w != "packets").nth(1).and_then(|n| n.parse().ok()).unwrap_or(u64::MAX)
}

/// The VPN lock's line in `v`'s status.
fn lock_line(run: &Run, home: &Path) -> String {
    let status = netns::sh(&[&run.bin, "--home", &home.to_string_lossy(), "status"]).unwrap_or_default();
    status.lines().find(|l| l.starts_with("VPN lock:")).unwrap_or("(no VPN lock line)").to_string()
}

/// Waits until `v`'s status line says `up`, at most `limit` seconds.
fn until_lock(run: &Run, home: &Path, up: bool, limit: u64) -> Option<f64> {
    let (t, want) = (Instant::now(), if up { " only." } else { " is off" });
    while t.elapsed() < Duration::from_secs(limit) {
        if lock_line(run, home).contains(want) {
            return Some(t.elapsed().as_secs_f64());
        }
        std::thread::sleep(Duration::from_millis(200));
    }
    None
}

fn shots(run: &Run, script: Option<&str>, stage: &str, home: &Path) {
    let Some(s) = script else { return };
    let said = netns::ns("v", &[s, stage, &home.to_string_lossy(), &run.bin, &run.dir.to_string_lossy()]);
    println!("VPN {stage}: pictures {}", said.map_or_else(|e| format!("failed: {e}"), |s| s.trim().to_string()));
}

/// Empties the counters as a phase begins.
fn begin() -> Instant {
    for c in ["leak", "through", "other", "vpnsrc"] {
        take(c);
    }
    Instant::now()
}

/// One phase's record since [`begin`]: the leak, the tunnel's packets and the
/// kernel's other packets.
fn record(phase: &str, from: Instant) {
    let (leak, through, other, vpnsrc) = (take("leak"), take("through"), take("other"), take("vpnsrc"));
    let s = from.elapsed().as_secs();
    println!(
        "VPN {phase}: {leak} TCP and UDP packets left v outside the VPN with its own address over {s} s ({through} went through the tunnel; the kernel routed {vpnsrc} with the VPN's address out of the link and sent {other} other packets)"
    );
}

/// The namespaces, both ends of the tunnel, the counters and the capture;
/// returns `v`'s key file and the router's public key.
fn network(run: &mut Run) -> io::Result<(String, String)> {
    netns::router(&run.dir)?;
    netns::names(&run.dir, &[])?;
    for (name, last) in [("a", 11), ("b", 12), ("v", 15)] {
        open_host(name, last)?;
    }
    let ((rkey, rpub), (vkey, vpub)) = (keys(&run.dir, "r")?, keys(&run.dir, "v")?);
    far_end(&rkey, &vpub)?;
    near_end("v", &vkey, &rpub)?;
    counter()?;
    // Every packet on `v`'s link, to tell what a leak was.
    let cap = run.dir.join("vv.pcap");
    let dump = netns::spawn("v", &["tcpdump", "-i", "vv", "-nn", "-U", "-Z", "root", "-w", &cap.to_string_lossy()], &run.dir.join("tcpdump.log"))?;
    run.helpers.push(dump);
    Ok((vkey, rpub))
}

fn scene(run: &mut Run, script: Option<&str>) -> io::Result<()> {
    let (vkey, rpub) = network(run)?;
    let file = run.dir.join("333.txt");
    std::fs::write(&file, b"333")?;
    let epoch = EPOCH.to_string();
    let base = ["--epoch-seconds", epoch.as_str(), NO_DEFAULTS, "--no-nearby"];
    let a = run.node("a", &[&base[..], &["--listen", &format!("{LAN}.11:3333"), "begin", &file.to_string_lossy()]].concat())?;
    let invite = crate::invite::invitation(run, a, false)?;
    let b = run.node("b", &[&base[..], &["--listen", &format!("{LAN}.12:3333"), "join", &invite]].concat())?;
    // The lock is set before `v` ever runs: nothing of it may leave outside.
    let home = run.dir.join("v");
    run.nano(Some("v"), &home, &["vpn", "wg0"])?;
    let from = begin();
    let v = run.node("v", &[&base[..], &["--listen", &format!("{LAN}.15:3333"), "join", &invite]].concat())?;
    let (id, w) = (run.id(v), [a, b]);
    let seen = run.seen_by_all(&w, &id, 300);
    println!("VPN on: v counted by a and b after {}", seen.map_or_else(|| "more than 300 s".to_string(), |s| format!("{s:.0} s")));
    println!("VPN on: {}", lock_line(run, &home));
    pause(EPOCH);
    shots(run, script, "on", &home);
    record("on (from the start)", from);

    netns::ns("v", &["ip", "link", "del", "wg0"])?;
    let from = begin();
    let shut = until_lock(run, &home, false, 10);
    println!("VPN gone: the node saw it after {}; {}", shut.map_or_else(|| "more than 10 s".into(), |s| format!("{s:.1} s")), lock_line(run, &home));
    pause(EPOCH * 2);
    shots(run, script, "off", &home);
    record("gone", from);
    println!("VPN gone: v's own table {}", run.row(v, &id).unwrap_or_default());

    near_end("v", &vkey, &rpub)?;
    netns::ns(ROUTER, &["ip", "link", "set", "wgr", "down"])?;
    let from = begin();
    until_lock(run, &home, true, 10);
    pause(EPOCH * 2);
    record("looks on (far end gone)", from);

    netns::ns(ROUTER, &["ip", "link", "set", "wgr", "up"])?;
    netns::ns("v", &["ip", "link", "del", "wg0"])?;
    pause(2);
    near_end("v", &vkey, &rpub)?;
    let from = begin();
    let back = until_lock(run, &home, true, 10);
    println!("VPN back: the node saw it after {}; {}", back.map_or_else(|| "more than 10 s".into(), |s| format!("{s:.1} s")), lock_line(run, &home));
    let before: Vec<u32> = w.iter().map(|&i| run.present(i, &id).unwrap_or(0)).collect();
    pause(EPOCH * 3);
    let after: Vec<u32> = w.iter().map(|&i| run.present(i, &id).unwrap_or(0)).collect();
    println!("VPN back: PRESENT of v at a and b went from {before:?} to {after:?} over 3 epochs");
    shots(run, script, "back", &home);
    record("back", from);

    control(run, &home)
}

/// The control: the same node with the lock off and the VPN gone, so the
/// counter shows it sees the node's packets.
fn control(run: &Run, home: &Path) -> io::Result<()> {
    netns::ns("v", &["ip", "link", "del", "wg0"])?;
    let from = begin();
    run.nano(Some("v"), home, &["direct", "yes"])?;
    pause(EPOCH);
    record("control, direct chosen and VPN gone", from);
    Ok(())
}
