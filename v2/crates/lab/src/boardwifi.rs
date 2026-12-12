//! The board run over Wi-Fi, in one command: `n333-lab board-wifi BIN MODULE
//! DIR [COUNT] [WIFI-FILE]`, run on this machine's own network (not inside
//! `unshare`). It waits for the Wi-Fi file if it is not there yet, then takes
//! the board's lock (`~/.cache/dev-board.lock`) for the whole run.
//!
//! It does the parts that must sit on the machine's network, and only those:
//! the outer halves of the doors and the time server on this machine's LAN
//! address ([`crate::door`]), and firewall openings for local addresses to
//! them, which lapse by themselves (runtime rules with a timeout, removed at
//! the end too). Then it starts the lab itself isolated (`unshare -rn
//! --mount`, `board-wifi-in`), which runs the nodes, the doors' inner halves
//! and the board's setup ([`crate::board`]). No node runs outside the lab.

use crate::board::{PORTS, TIME_PORT, Wifi};
use crate::door;
use std::io;
use std::net::{Ipv4Addr, SocketAddr};
use std::path::Path;
use std::process::Command;

/// Where the owner's Wi-Fi is written for the board (name, then password).
pub(crate) const WIFI_FILE: &str = ".config/333/board-wifi";

/// The lock every user of the board holds.
const BOARD_LOCK: &str = ".cache/dev-board.lock";

/// How long the firewall openings last at most, in seconds, if the run is
/// cut short.
const OPEN_FOR: u32 = 3 * 3600;

/// This machine's IPv4 address on its LAN and the LAN itself (`a.b.c.0/24`):
/// the address it would send from toward the internet (asking the kernel's
/// routes sends nothing), on that link.
fn lan_address() -> io::Result<(String, String)> {
    let words = |args: &[&str]| -> io::Result<Vec<String>> {
        let out = Command::new("ip").args(args).output()?;
        Ok(String::from_utf8_lossy(&out.stdout).split_whitespace().map(String::from).collect())
    };
    let after = |w: &[String], key: &str| w.iter().skip_while(|x| *x != key).nth(1).cloned();
    let route = words(&["-4", "route", "get", "1.1.1.1"])?;
    let (Some(dev), Some(src)) = (after(&route, "dev"), after(&route, "src")) else {
        return Err(io::Error::other("no LAN address on this machine"));
    };
    let addr = words(&["-4", "-o", "addr", "show", "dev", &dev])?;
    let cidr = after(&addr, "inet").unwrap_or_default();
    let prefix: u32 = cidr.split_once('/').and_then(|(_, p)| p.parse().ok()).unwrap_or(32).min(32);
    let ip: Ipv4Addr = src.parse().map_err(io::Error::other)?;
    let mask = u32::MAX.checked_shl(32 - prefix).unwrap_or(0);
    Ok((src, format!("{}/{prefix}", Ipv4Addr::from(u32::from(ip) & mask))))
}

/// The firewalld rules that let the LAN `net` reach the doors and the time.
fn rules(net: &str) -> [String; 2] {
    let [first, .., last] = PORTS;
    [
        format!("rule family=ipv4 source address={net} port port={first}-{last} protocol=tcp accept"),
        format!("rule family=ipv4 source address={net} port port={TIME_PORT} protocol=udp accept"),
    ]
}

/// Adds (`on`) or removes the openings, at runtime only; says what failed.
fn firewall(on: bool, net: &str) {
    for rule in rules(net) {
        let flag = if on { format!("--add-rich-rule={rule}") } else { format!("--remove-rich-rule={rule}") };
        let mut args = vec!["-n", "firewall-cmd", flag.as_str()];
        let timeout = format!("--timeout={OPEN_FOR}");
        if on {
            args.push(&timeout);
        }
        let ok = Command::new("sudo").args(&args).output().is_ok_and(|o| o.status.success());
        if !ok && on {
            println!("FIREWALL could not open: {rule}");
        }
    }
}

/// The run. `Err` only for a broken setup (no Wi-Fi file, no LAN address).
///
/// # Errors
/// When the Wi-Fi file or the LAN address is missing, or a door cannot listen.
pub(crate) fn run(bin: &str, module: &str, dir: &Path, count: usize, file: Option<&str>) -> io::Result<()> {
    let home = std::env::var("HOME").map_err(|_| io::Error::other("no HOME"))?;
    let file = file.map_or_else(|| format!("{home}/{WIFI_FILE}"), String::from);
    if !Path::new(&file).exists() {
        println!("WAITING for {file} (line 1: the Wi-Fi's name, line 2: its password)");
        while !Path::new(&file).exists() {
            std::thread::sleep(std::time::Duration::from_secs(5));
        }
        std::thread::sleep(std::time::Duration::from_secs(2));
    }
    // The board is one; whoever flashes or watches it holds this lock.
    let lock = std::fs::File::create(format!("{home}/{BOARD_LOCK}"))?;
    lock.lock()?;
    let text = std::fs::read_to_string(&file).map_err(|e| io::Error::other(format!("{file}: {e} (line 1: the Wi-Fi's name, line 2: its password)")))?;
    let mut lines = text.lines();
    let (name, pass) = (lines.next().unwrap_or_default(), lines.next().unwrap_or_default());
    println!("WIFI {} bytes of name, {} of password", name.len(), pass.len());
    if name.is_empty() {
        return Err(io::Error::other(format!("{file}: the first line names no Wi-Fi")));
    }
    let (lan, net) = lan_address()?;
    std::fs::create_dir_all(dir)?;
    let at = |port: u16| format!("{lan}:{port}").parse::<SocketAddr>().map_err(io::Error::other);
    door::time(at(TIME_PORT)?)?;
    for p in PORTS {
        door::outer(at(p)?, dir)?;
    }
    firewall(true, &net);
    println!("DOORS on {lan} ports {PORTS:?}, time on {TIME_PORT}, open to {net}");
    let lab = std::env::current_exe()?;
    let count = count.to_string();
    let status =
        Command::new("unshare").args(["-rn", "--mount"]).arg(&lab).args(["board-wifi-in", bin, module, &dir.to_string_lossy(), &count, &lan, &file]).status();
    firewall(false, &net);
    println!("FIREWALL openings removed");
    status.map(drop)
}

/// The isolated half: the board run with the board on Wi-Fi.
///
/// # Errors
/// When the lab cannot be set up.
pub(crate) fn inside(bin: &str, module: &str, dir: &Path, count: usize, lan: &str, file: &str) -> io::Result<()> {
    let lab = std::env::current_exe()?.to_string_lossy().into_owned();
    crate::board::board_run(bin, module, dir, count, None, Some(&Wifi { lan, file, lab: &lab }))
}

/// The board commands: `board`, `board-wifi`, `board-wifi-in`, `door-in`.
///
/// # Errors
/// When the arguments do not fit or the run fails.
pub(crate) fn command(cmd: &str, rest: &[&str]) -> io::Result<()> {
    let count = |c: Option<&&str>| c.and_then(|c| c.parse().ok()).unwrap_or(300);
    match (cmd, rest) {
        ("board", [bin, module, dir, more @ ..]) => crate::board::board_run(bin, module, Path::new(dir), count(more.first()), more.get(1).copied(), None),
        ("board-cross", [bin, module, dir, more @ ..]) => crate::boardcross::board_cross_run(bin, module, Path::new(dir), more.first().copied()),
        ("board-wifi", [bin, module, dir, more @ ..]) => run(bin, module, Path::new(dir), count(more.first()), more.get(1).copied()),
        ("board-wifi-in", [bin, module, dir, n, lan, file]) => inside(bin, module, Path::new(dir), count(Some(n)), lan, file),
        ("door-in", [dir, port, to]) => match (port.parse(), to.parse()) {
            (Ok(p), Ok(t)) => door::inner(Path::new(dir), p, t),
            _ => Err(io::Error::other("door-in DIR PORT IP:PORT")),
        },
        _ => Err(io::Error::other("board BIN MODULE DIR [COUNT] [PORT] | board-cross BIN MODULE DIR [PORT] | board-wifi BIN MODULE DIR [COUNT] [WIFI-FILE]")),
    }
}
