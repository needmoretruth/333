//! `n333-lab nat BIN BEFORE DIR`: real `333-nano` nodes behind each kind of home
//! router (`crate::natlab`), first all of build BEFORE, then all of build BIN, in
//! the same namespaces in one run. Two public nodes, then one node behind each
//! router kind with no port forwarding, and three behind port-restricted routers
//! that speak UPnP, NAT-PMP or PCP (`crate::gateway`). For each build it prints
//! which nodes others hold a dialable address for, which connections between
//! nodes behind routers were punched and how fast, and the bytes each node sends
//! and receives per epoch. Last, the UPnP router forgets its port map: the node
//! must stop stating its mapped address. Run inside `unshare -rn --mount`.

use crate::natlab::{self, Kind, NET};
use crate::netns::{self, link_bytes};
use crate::run::{Run, pause};
use std::io;
use std::path::Path;
use std::process::Child;
use std::time::Instant;

/// Epoch length of the lab network, in seconds.
const EPOCH: u64 = 20;

/// The nodes behind routers: name, router kind, the mapping service it speaks.
const HOMES: [(&str, Kind, Option<&str>); 9] = [
    ("nf", Kind::Full, None),
    ("nr", Kind::Restricted, None),
    ("np", Kind::Port, None),
    ("nx", Kind::PortRst, None),
    ("ny", Kind::Symmetric, None),
    ("nc", Kind::Cgnat, None),
    ("nu", Kind::Port, Some("upnp")),
    ("nn", Kind::Port, Some("natpmp")),
    ("nq", Kind::Port, Some("pcp")),
];

/// The NAT lab's commands: `nat`, `holes`, and the helpers they start.
pub(crate) fn command(cmd: &str, rest: &[&str]) -> io::Result<()> {
    match (cmd, rest) {
        ("nat", [bin, before, dir]) => nat_run(bin, before, Path::new(dir)),
        ("holes", [dir]) => crate::holes::run(Path::new(dir)),
        ("holes-rv", [addr]) => crate::holes::rendezvous(addr),
        ("holes-client", [rv, tag]) => crate::holes::client(rv, tag),
        ("gateway", [mode, lan, wan]) => crate::gateway::run(mode, lan, wan),
        _ => Err(io::Error::other("usage: nat BIN BEFORE DIR | holes DIR | holes-rv ADDR | holes-client RV TAG | gateway MODE LAN WAN")),
    }
}

/// The run; `Err` only for a broken lab.
pub(crate) fn nat_run(bin: &str, before: &str, dir: &Path) -> io::Result<()> {
    let _ = std::fs::remove_dir_all(dir);
    std::fs::create_dir_all(dir)?;
    natlab::internet(dir)?;
    natlab::public("a", 11)?;
    natlab::public("b", 12)?;
    let me = std::env::current_exe()?.to_string_lossy().into_owned();
    let mut gateways: Vec<(&str, Child)> = Vec::new();
    for (seg, (name, kind, speaks)) in (1u8..).zip(HOMES) {
        let (_, wan) = natlab::home(dir, name, kind, seg)?;
        if let Some(mode) = speaks {
            let lan = format!("192.168.{seg}.1");
            let g = format!("g{name}");
            gateways.push((name, netns::spawn(&g, &[&me, "gateway", mode, &lan, &wan], &dir.join(format!("{g}.log")))?));
        }
    }
    // BEFORE `-` skips the first build (a quick look at the second alone).
    let first = if before == "-" { Ok(()) } else { phase("before", before, dir, &mut []) };
    let result = first.and_then(|()| phase("after", bin, dir, &mut gateways));
    for (_, g) in &mut gateways {
        let _ = g.kill();
        let _ = g.wait();
    }
    result
}

/// One build's network: made, settled, measured; then, when it has the
/// gateways, the UPnP router forgets its map.
fn phase(label: &str, bin: &str, dir: &Path, gateways: &mut [(&str, Child)]) -> io::Result<()> {
    let mut run = Run::new(bin, &dir.join(label))?;
    let mut result = network(&mut run, label);
    if result.is_ok() && !gateways.is_empty() {
        result = forgotten(&run, gateways);
    }
    run.stop();
    result
}

fn network(run: &mut Run, label: &str) -> io::Result<()> {
    let epoch = EPOCH.to_string();
    let file = run.dir.join("333.txt");
    std::fs::write(&file, b"333")?;
    let base = ["--epoch-seconds", &epoch, crate::scene::NO_DEFAULTS, "--neighbours", "16"];
    let a = run.node("a", &[&base[..], &["--listen", &format!("{NET}.11:3333"), "begin", &file.to_string_lossy()]].concat())?;
    pause(1);
    let invite = run.nano(None, &run.home(a), &["invite"])?.trim().to_string();
    run.node("b", &[&base[..], &["--listen", &format!("{NET}.12:3333"), "join", &invite]].concat())?;
    for (name, _, _) in HOMES {
        run.node(name, &[&base[..], &["join", &invite]].concat())?;
    }
    pause(4 * EPOCH);
    let start: Vec<(u64, u64)> = run.nodes.iter().map(|n| link_bytes(n.name)).collect();
    let t = Instant::now();
    pause(2 * EPOCH);
    let epochs = t.elapsed().as_secs_f64() / EPOCH as f64;
    for (i, (tx0, rx0)) in start.into_iter().enumerate() {
        let (tx, rx) = link_bytes(run.name(i));
        let per = |now: u64, then: u64| now.saturating_sub(then) as f64 / epochs;
        let held = (0..run.nodes.len()).filter(|&w| w != i && reachable(run, w, &run.id(i))).count();
        let own = status(run, i);
        let line = |k: &str| own.lines().find_map(|l| l.strip_prefix(k)).unwrap_or("?").trim().to_string();
        println!(
            "NAT {label} {} dialable_at={held}/{} address={} mapped={} door={} doors_held={} tx_per_epoch={:.0} rx_per_epoch={:.0}",
            run.name(i),
            run.nodes.len() - 1,
            line("address "),
            line("mapped "),
            line("door "),
            line("doors-held "),
            per(tx, tx0),
            per(rx, rx0)
        );
    }
    punches(run, label);
    Ok(())
}

/// The status lines of node `i` from its local API (the `status` command shows
/// them as a table without the router lines).
fn status(run: &Run, i: usize) -> String {
    use std::io::{Read, Write};
    let Ok(mut s) = std::os::unix::net::UnixStream::connect(run.home(i).join("control.sock")) else { return String::new() };
    let mut out = String::new();
    if s.write_all(b"status\n").is_err() || s.read_to_string(&mut out).is_err() {
        return String::new();
    }
    out.split_once('\n').map(|(_, rest)| rest.to_string()).unwrap_or_default()
}

/// Whether node `at` holds a dialable address for identity `id`.
fn reachable(run: &Run, at: usize, id: &str) -> bool {
    status(run, at).lines().any(|l| l.starts_with(&format!("identity {id} ")) && l.contains(" reachable=1"))
}

/// The punches each node logged as dialler, by target: met, failed to meet, no
/// door there, and the median milliseconds of those met.
fn punches(run: &Run, label: &str) {
    let name_of = |short: &str| run.nodes.iter().find(|n| !short.is_empty() && n.id.starts_with(short)).map_or("?", |n| n.name);
    for n in &run.nodes {
        let log = std::fs::read_to_string(n.home.join("log")).unwrap_or_default();
        let mut by: std::collections::BTreeMap<&str, (Vec<u64>, u32, u32)> = std::collections::BTreeMap::new();
        for rest in log.lines().filter_map(|l| l.split_once(" punch ").map(|(_, r)| r)) {
            let target = rest.split_whitespace().next().unwrap_or_default();
            if target == "from" {
                continue;
            }
            let e = by.entry(name_of(target)).or_default();
            if rest.contains(": met at ") {
                e.0.push(rest.split(" in ").last().and_then(|m| m.trim_end_matches(" ms").parse().ok()).unwrap_or(0));
            } else if rest.contains("no door there") {
                e.2 += 1;
            } else {
                e.1 += 1;
            }
        }
        for (who, (mut met, failed, no_door)) in by {
            met.sort_unstable();
            let median = met.get(met.len() / 2).map_or("-".to_string(), |m| format!("{m} ms"));
            println!("PUNCH {label} {} -> {who}: met={} failed={failed} no_door={no_door} median={median}", n.name, met.len());
        }
    }
}

/// The UPnP router forgets its map and stops answering: the node behind it must
/// stop stating the mapped address within one renewal, and the network goes on
/// holding a dialable address for it (its door).
fn forgotten(run: &Run, gateways: &mut [(&str, Child)]) -> io::Result<()> {
    let Some(i) = run.nodes.iter().position(|n| n.name == "nu") else { return Ok(()) };
    for (name, g) in gateways.iter_mut().filter(|(n, _)| *n == "nu") {
        let _ = g.kill();
        let _ = g.wait();
        natlab::forget_ports(name)?;
    }
    let t = Instant::now();
    let mut said = status(run, i);
    while t.elapsed().as_secs() < 3 * EPOCH && !said.lines().any(|l| l == "address -") {
        pause(1);
        said = status(run, i);
    }
    let line = |k: &str| said.lines().find_map(|l| l.strip_prefix(k)).unwrap_or("?").to_string();
    println!("FORGOTTEN nu after {:.0} s: address={} mapped={}", t.elapsed().as_secs_f64(), line("address "), line("mapped "));
    pause(2 * EPOCH);
    let said = status(run, i);
    let door = said.lines().find_map(|l| l.strip_prefix("door ")).unwrap_or("?");
    let held = (0..run.nodes.len()).filter(|&w| w != i && reachable(run, w, &run.id(i))).count();
    println!("FORGOTTEN nu two epochs later: door={door} dialable_at={held}/{}", run.nodes.len() - 1);
    let log = std::fs::read_to_string(run.home(i).join("log")).unwrap_or_default();
    for l in log.lines().filter(|l| l.contains(" router ") || l.contains(" door ")).rev().take(4) {
        println!("FORGOTTEN log {l}");
    }
    Ok(())
}
