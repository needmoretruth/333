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

/// Every command of a lab runs with this set, so the nodes it starts log what they
/// send (`wire`).
const LOG_WIRE: (&str, &str) = ("N333_LOG_WIRE", "1");

fn run(cmd: &mut Command) -> io::Result<Output> {
    let out = cmd.env(LOG_WIRE.0, LOG_WIRE.1).output()?;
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

/// Runs a command in namespace `ns` with `input` on its standard input.
///
/// # Errors
/// When it cannot start or exits with failure.
pub(crate) fn ns_input(name: &str, args: &[&str], input: &str) -> io::Result<String> {
    use std::io::Write;
    let mut child = Command::new("ip")
        .args(["netns", "exec", name])
        .args(args)
        .env(LOG_WIRE.0, LOG_WIRE.1)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()?;
    if let Some(mut stdin) = child.stdin.take() {
        stdin.write_all(input.as_bytes())?;
    }
    let out = child.wait_with_output()?;
    let text = String::from_utf8_lossy(&out.stdout).into_owned() + &String::from_utf8_lossy(&out.stderr);
    if out.status.success() { Ok(text) } else { Err(io::Error::other(text.trim().to_string())) }
}

/// Starts a long-running program in namespace `ns` with its output in `log`.
///
/// # Errors
/// When it cannot start.
pub(crate) fn spawn(name: &str, args: &[&str], log: &Path) -> io::Result<Child> {
    let out = std::fs::File::create(log)?;
    let err = out.try_clone()?;
    Command::new("ip").args(["netns", "exec", name]).args(args).env(LOG_WIRE.0, LOG_WIRE.1).stdin(Stdio::null()).stdout(out).stderr(err).spawn()
}

pub(crate) fn host(name: &str) -> io::Result<()> {
    sh(&["ip", "netns", "add", name])?;
    ns(name, &["ip", "link", "set", "lo", "up"]).map(drop)
}

/// A veth pair from `name` (as `v<name>`) into the router namespace (as
/// `p<name>`).
pub(crate) fn wire(name: &str) -> io::Result<()> {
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
    // The nodes ship built-in public addresses: refuse to run anywhere a link to
    // the outside could exist (only `lo` may be there before the lab adds its own).
    let dev = std::fs::read_to_string("/proc/self/net/dev")?;
    let links: Vec<&str> = dev.lines().skip(2).filter_map(|l| Some(l.split_once(':')?.0.trim())).collect();
    if links.iter().any(|l| *l != "lo") {
        return Err(io::Error::other(format!("not isolated (links {links:?}): run inside `unshare -rn --mount`")));
    }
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

/// Gives the lab its own `/etc/hosts` (the built-in names of the program mapped to
/// lab stand-ins) and a `/etc/resolv.conf` that names no reachable server, by bind
/// mounts in the lab's mount namespace, so a name a node resolves can only lead
/// into the lab.
///
/// # Errors
/// When a file cannot be written or mounted.
pub(crate) fn names(dir: &Path, map: &[(&str, &str)]) -> io::Result<()> {
    let mut hosts = String::from("127.0.0.1 localhost\n");
    for (ip, name) in map {
        hosts.push_str(&format!("{ip} {name}\n"));
    }
    let (h, r) = (dir.join("hosts"), dir.join("resolv.conf"));
    std::fs::write(&h, hosts)?;
    std::fs::write(&r, "nameserver 127.0.0.1\n")?;
    sh(&["mount", "--bind", &h.to_string_lossy(), "/etc/hosts"])?;
    // Often a link into the `/run` the lab covered: an older mount refuses a link to nowhere.
    if let Ok(to) = std::fs::read_link("/etc/resolv.conf").map(|l| Path::new("/etc").join(l))
        && !to.exists()
    {
        std::fs::create_dir_all(to.parent().unwrap_or(Path::new("/")))?;
        std::fs::write(&to, "")?;
    }
    sh(&["mount", "--bind", &r.to_string_lossy(), "/etc/resolv.conf"]).map(drop)
}

/// KiB of one smaps `field` (such as `Rss` or `Referenced`) of a process by kind
/// of mapping: [its program file, heap and anonymous memory, stack, everything
/// else].
#[must_use]
pub(crate) fn smaps(pid: u32, program: &str, field: &str) -> Option<[u64; 4]> {
    let text = std::fs::read_to_string(format!("/proc/{pid}/smaps")).ok()?;
    let (mut out, mut kind) = ([0u64; 4], 3);
    for line in text.lines() {
        let mut words = line.split_whitespace();
        let first = words.next().unwrap_or_default();
        if first.contains('-') && !first.ends_with(':') {
            let path = words.nth(4).unwrap_or_default();
            kind = match path {
                p if p == program => 0,
                "" | "[heap]" => 1,
                "[stack]" => 2,
                _ => 3,
            };
            continue;
        }
        if first.strip_suffix(':') == Some(field)
            && let Some(slot) = out.get_mut(kind)
        {
            *slot += words.next().and_then(|w| w.parse::<u64>().ok()).unwrap_or(0);
        }
    }
    Some(out)
}

/// Clears the referenced bits of every page of a process, so a later
/// `Referenced` count shows only what it touched since.
///
/// # Errors
/// When the file cannot be written.
pub(crate) fn clear_refs(pid: u32) -> io::Result<()> {
    std::fs::write(format!("/proc/{pid}/clear_refs"), "1")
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

/// Gives open hosts a face on this machine's LAN address `lan`, one port each,
/// so their records name an address a board on the home Wi-Fi reaches through
/// a door (`crate::door`), while their packets stay on the lab's bridge.
///
/// Each node in `faces` (name, last byte of its lab address, port) holds `lan`
/// on its loopback, looked up after the policy rules; every host in `all`
/// sends a connection to `lan:port` to that port's node over the bridge, and
/// takes answers from `lan` (no reverse path check, as `lan` has no route
/// back). Nothing gets a route out: `lan` is reached only inside the lab.
///
/// # Errors
/// When a command fails.
pub(crate) fn lan_faces(lan: &str, faces: &[(&str, u8, u16)], all: &[&str]) -> io::Result<()> {
    for host in all {
        ns(host, &["sysctl", "-qw", &format!("net.ipv4.conf.v{host}.rp_filter=0")])?;
        for (_, last, port) in faces.iter().filter(|(n, _, _)| n != host) {
            let (port, via) = (port.to_string(), format!("{LAN}.{last}"));
            ns(host, &["ip", "rule", "add", "to", lan, "ipproto", "tcp", "dport", &port, "lookup", &port, "priority", "200"])?;
            ns(host, &["ip", "route", "add", lan, "via", &via, "dev", &format!("v{host}"), "table", &port])?;
        }
    }
    // A node may face the LAN on several ports (one it moved to): its address once.
    let mut names: Vec<&str> = faces.iter().map(|(n, _, _)| *n).collect();
    names.dedup();
    for name in names {
        // Its own address, but only after the rules that send the other
        // faces' ports over the bridge.
        ns(name, &["ip", "addr", "add", &format!("{lan}/32"), "dev", "lo"])?;
        ns(name, &["ip", "rule", "add", "priority", "300", "lookup", "local"])?;
        ns(name, &["ip", "rule", "del", "priority", "0"])?;
    }
    Ok(())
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
    (link_count(name, "tx_bytes"), link_count(name, "rx_bytes"))
}

/// Packets sent and received on the host's link: each carries about 66 bytes of
/// Ethernet, IP and TCP headers, the part of a connection's cost no frame shows.
#[must_use]
pub(crate) fn link_packets(name: &str) -> u64 {
    link_count(name, "tx_packets") + link_count(name, "rx_packets")
}

fn link_count(name: &str, what: &str) -> u64 {
    ns(name, &["cat", &format!("/sys/class/net/v{name}/statistics/{what}")]).ok().and_then(|s| s.trim().parse().ok()).unwrap_or(0)
}

/// (resident KiB now, peak resident KiB, threads) of a process.
#[must_use]
pub(crate) fn memory(pid: u32) -> Option<(u64, u64, u64)> {
    let st = std::fs::read_to_string(format!("/proc/{pid}/status")).ok()?;
    let get = |k: &str| st.lines().find_map(|l| l.strip_prefix(k)?.strip_prefix(':')?.split_whitespace().next()?.parse().ok());
    Some((get("VmRSS")?, get("VmHWM")?, get("Threads")?))
}
