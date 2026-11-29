//! Network namespaces for a lab run: one router namespace with a bridge for the
//! open segment and one private segment per host behind its NAT. Run inside
//! `unshare -rn --mount`: the outer namespace has no link to any outside network,
//! so nothing a node sends can leave the machine.

use std::io;
use std::path::Path;
use std::process::{Child, Command, Output, Stdio};

/// The router namespace.
pub(crate) const ROUTER: &str = "r";

/// The open segment (a bridge in the router namespace).
pub(crate) const LAN: &str = "10.33.0";

fn run(cmd: &mut Command) -> io::Result<Output> {
    let out = cmd.output()?;
    if out.status.success() { Ok(out) } else { Err(io::Error::other(format!("{cmd:?}: {}", String::from_utf8_lossy(&out.stderr).trim()))) }
}

/// Runs a command in the outer namespace.
///
/// # Errors
/// When it cannot start or exits with failure.
pub(crate) fn sh(args: &[&str]) -> io::Result<String> {
    let (first, rest) = args.split_first().ok_or_else(|| io::Error::other("empty command"))?;
    run(Command::new(first).args(rest)).map(|o| String::from_utf8_lossy(&o.stdout).into_owned())
}

/// Runs a command in namespace `ns`.
///
/// # Errors
/// When it cannot start or exits with failure.
pub(crate) fn ns(name: &str, args: &[&str]) -> io::Result<String> {
    let mut all = vec!["ip", "netns", "exec", name];
    all.extend_from_slice(args);
    sh(&all)
}

/// Starts a long-running program in namespace `ns` with its output in `log`.
///
/// # Errors
/// When it cannot start.
pub(crate) fn spawn(name: &str, args: &[&str], log: &Path) -> io::Result<Child> {
    let out = std::fs::File::create(log)?;
    let err = out.try_clone()?;
    Command::new("ip").args(["netns", "exec", name]).args(args).stdin(Stdio::null()).stdout(out).stderr(err).spawn()
}

fn host(name: &str) -> io::Result<()> {
    sh(&["ip", "netns", "add", name])?;
    ns(name, &["ip", "link", "set", "lo", "up"]).map(drop)
}

/// A veth pair from `name` (as `v<name>`) into the router namespace (as
/// `p<name>`).
fn wire(name: &str) -> io::Result<()> {
    let (v, p) = (format!("v{name}"), format!("p{name}"));
    sh(&["ip", "link", "add", &v, "type", "veth", "peer", "name", &p])?;
    sh(&["ip", "link", "set", &v, "netns", name])?;
    sh(&["ip", "link", "set", &p, "netns", ROUTER]).map(drop)
}

/// The router namespace with the bridge of the open segment and NAT for the
/// private segments.
///
/// # Errors
/// When a command fails.
pub(crate) fn router(dir: &Path) -> io::Result<()> {
    sh(&["mount", "-t", "tmpfs", "none", "/run"])?;
    std::fs::create_dir_all("/run/netns")?;
    host(ROUTER)?;
    ns(ROUTER, &["ip", "link", "add", "br0", "type", "bridge"])?;
    ns(ROUTER, &["ip", "addr", "add", &format!("{LAN}.1/24"), "dev", "br0"])?;
    ns(ROUTER, &["ip", "link", "set", "br0", "up"])?;
    ns(ROUTER, &["sysctl", "-qw", "net.ipv4.ip_forward=1"])?;
    // Private segments go out masqueraded; nothing from the open segment gets in
    // unless it answers a connection from inside.
    let rules = "table ip nat {\n chain out {\n  type nat hook postrouting priority 100;\n  ip saddr 192.168.0.0/16 oifname \"br0\" masquerade\n }\n}\n\
                 table ip filter {\n chain guard {\n  type filter hook forward priority 0;\n  ct state established,related accept\n  iifname \"br0\" drop\n }\n}\n";
    let file = dir.join("nat.nft");
    std::fs::write(&file, rules)?;
    ns(ROUTER, &["nft", "-f", &file.to_string_lossy()]).map(drop)
}

/// A host on the open segment at `10.33.0.<last>`.
///
/// # Errors
/// When a command fails.
pub(crate) fn open_host(name: &str, last: u8) -> io::Result<String> {
    host(name)?;
    wire(name)?;
    let (v, p) = (format!("v{name}"), format!("p{name}"));
    ns(ROUTER, &["ip", "link", "set", &p, "master", "br0", "up"])?;
    let ip = format!("{LAN}.{last}");
    ns(name, &["ip", "addr", "add", &format!("{ip}/24"), "dev", &v])?;
    ns(name, &["ip", "link", "set", &v, "up"])?;
    Ok(ip)
}

/// A host alone behind the router's NAT on `192.168.<segment>.2`.
///
/// # Errors
/// When a command fails.
pub(crate) fn nat_host(name: &str, segment: u8) -> io::Result<String> {
    host(name)?;
    wire(name)?;
    let (v, p) = (format!("v{name}"), format!("p{name}"));
    let net = format!("192.168.{segment}");
    ns(ROUTER, &["ip", "addr", "add", &format!("{net}.1/24"), "dev", &p])?;
    ns(ROUTER, &["ip", "link", "set", &p, "up"])?;
    ns(name, &["ip", "addr", "add", &format!("{net}.2/24"), "dev", &v])?;
    ns(name, &["ip", "link", "set", &v, "up"])?;
    ns(name, &["ip", "route", "add", "default", "via", &format!("{net}.1")])?;
    Ok(format!("{net}.2"))
}

/// Bytes (sent, received) on the host's link.
#[must_use]
pub(crate) fn link_bytes(name: &str) -> (u64, u64) {
    let read =
        |what: &str| ns(name, &["cat", &format!("/sys/class/net/v{name}/statistics/{what}_bytes")]).ok().and_then(|s| s.trim().parse().ok()).unwrap_or(0);
    (read("tx"), read("rx"))
}

/// (resident KiB now, peak resident KiB, threads) of a process.
#[must_use]
pub(crate) fn memory(pid: u32) -> Option<(u64, u64, u64)> {
    let st = std::fs::read_to_string(format!("/proc/{pid}/status")).ok()?;
    let get = |k: &str| st.lines().find_map(|l| l.strip_prefix(k)?.strip_prefix(':')?.split_whitespace().next()?.parse().ok());
    Some((get("VmRSS")?, get("VmHWM")?, get("Threads")?))
}
