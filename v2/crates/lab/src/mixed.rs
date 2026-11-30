//! The mixed run: one network of real `333-nano` nodes in all three encryption
//! modes, joined by invitation, two of them through `333-mod-tor` over the lab's
//! stand-in Tor (`crate::faketor`). `n333-lab mixed BIN DIR` runs it as listed;
//! `n333-lab mixed BIN DIR off` (or `on`) runs the same network with every node
//! in that mode: `off` is the plain baseline, `on` the cost of sealing alone. It
//! measures how long after the last node starts every node counts every node
//! present, what each node's status says about its connections (an `only` node
//! must show no plain one), memory, and the bytes on each host's link and the
//! connections it made per epoch once the network settled.

use crate::invite::{invitation, sign_module, tor_home};
use crate::netns::{self, LAN, link_bytes, link_packets, open_host};
use crate::run::{Run, pause};
use crate::scene::NO_DEFAULTS;
use std::io;
use std::path::Path;
use std::time::{Duration, Instant};

/// Epoch length of the lab network, in seconds.
const EPOCH: u64 = 20;

/// The longest the run waits for every node to count every node.
const LIMIT: u64 = 600;

/// One node: namespace, last byte of its address, mode, inviter (an earlier
/// row), whether it runs behind Tor.
type Row = (&'static str, u8, &'static str, Option<usize>, bool);

/// The network: the genesis seals; two plain nodes, two sealed-only nodes, a
/// sealing node invited by a plain one, and two Tor nodes (one sealed-only).
const NODES: [Row; 8] = [
    ("g", 11, "on", None, false),
    ("p1", 12, "off", Some(0), false),
    ("p2", 13, "off", Some(1), false),
    ("o1", 14, "only", Some(0), false),
    ("o2", 15, "only", Some(3), false),
    ("n1", 16, "on", Some(1), false),
    ("ta", 21, "on", Some(0), true),
    ("tb", 22, "only", Some(6), true),
];

/// The PRESENT column of every row of node `at`'s status, by identity text.
fn present_column(run: &Run, at: usize) -> Vec<(String, u32)> {
    let table = netns::sh(&[&run.bin, "--home", &run.home(at).to_string_lossy(), "status"]).unwrap_or_default();
    table
        .lines()
        .filter(|l| l.starts_with("333"))
        .filter_map(|l| {
            let mut w = l.split_whitespace();
            let id = w.next()?.to_string();
            Some((id, w.nth(1)?.parse().ok()?))
        })
        .collect()
}

/// Pairs (watcher, identity) not yet counted present.
fn missing(run: &Run) -> Vec<(usize, usize)> {
    let mut out = Vec::new();
    for at in 0..run.nodes.len() {
        let col = present_column(run, at);
        for of in 0..run.nodes.len() {
            if !col.iter().any(|(id, p)| *id == run.id(of) && *p >= 1) {
                out.push((at, of));
            }
        }
    }
    out
}

/// The run; `Err` only for a broken lab.
///
/// # Errors
/// When the namespaces or the processes cannot be set up.
pub(crate) fn mixed_run(bin: &str, dir: &Path, all: Option<&str>) -> io::Result<()> {
    let mut run = Run::new(bin, dir)?;
    let result = scene(&mut run, all);
    run.stop();
    result
}

fn scene(run: &mut Run, all: Option<&str>) -> io::Result<()> {
    let case = all.map_or_else(|| "mixed".to_string(), |m| format!("all-{m}"));
    netns::router(&run.dir)?;
    netns::names(&run.dir, &[])?;
    for (name, last, ..) in NODES {
        open_host(name, last)?;
    }
    let file = run.dir.join("333.txt");
    std::fs::write(&file, b"333")?;
    let file = file.to_string_lossy().into_owned();
    let (module, key) = sign_module(run)?;
    let epoch = EPOCH.to_string();
    for (name, last, mode, inviter, tor) in NODES {
        let addr = format!("{LAN}.{last}:3333");
        let mode = all.unwrap_or(mode);
        let mut args = vec![NO_DEFAULTS, "--no-nearby", "--epoch-seconds", &epoch, "--encrypt", mode, "--listen", &addr];
        if tor {
            tor_home(run, name, &format!("{LAN}.{last}"), &key)?;
            args.extend(["--with", &module]);
        }
        let invite = match inviter {
            Some(i) => Some(invitation(run, i, NODES.get(i).is_some_and(|r| r.4))?),
            None => None,
        };
        match &invite {
            Some(inv) => args.extend(["join", inv]),
            None => args.extend(["begin", &file]),
        }
        run.node(name, &args)?;
    }
    let t = Instant::now();
    let mut left = missing(run);
    while !left.is_empty() && t.elapsed() < Duration::from_secs(LIMIT) {
        pause(2);
        let now = missing(run);
        if now != left {
            let names: Vec<String> = now.iter().map(|(a, o)| format!("{}:{}", run.name(*a), run.name(*o))).collect();
            println!("MIX {case}: at {:.0} s still missing {}", t.elapsed().as_secs_f64(), names.join(" "));
        }
        left = now;
    }
    match left.as_slice() {
        [] => println!("MIX {case}: every node counts every node present {:.0} s after the last start", t.elapsed().as_secs_f64()),
        some => {
            let names: Vec<String> = some.iter().map(|(a, o)| format!("{}:{}", run.name(*a), run.name(*o))).collect();
            println!("MIX {case}: not within {LIMIT} s; missing (watcher:identity) {}", names.join(" "));
        }
    }
    report(run, &case, all);
    Ok(())
}

/// The connections node `i` made and took so far, sealed and plain, and its
/// status line about them.
fn connections(run: &Run, i: usize) -> (u64, String) {
    let status = netns::sh(&[&run.bin, "--home", &run.home(i).to_string_lossy(), "status"]).unwrap_or_default();
    let line = status.lines().find(|l| l.starts_with("Encryption")).unwrap_or("(no encryption line)").to_string();
    let numbers: Vec<u64> = line.split([' ', ':', ',', '.']).filter_map(|w| w.parse().ok()).collect();
    (numbers.iter().sum(), line)
}

/// After three epochs to settle, over five: each node's bytes on its link and
/// connections per epoch, its encryption line, and memory.
fn report(run: &Run, case: &str, all: Option<&str>) {
    const SPAN: u64 = 5;
    pause(3 * EPOCH);
    let name_of = |i: usize| NODES.get(i).map_or("-", |r| r.0);
    let before: Vec<((u64, u64), u64, u64)> = (0..NODES.len()).map(|i| (link_bytes(name_of(i)), link_packets(name_of(i)), connections(run, i).0)).collect();
    pause(SPAN * EPOCH);
    let mut total = 0;
    for (i, (name, _, mode, ..)) in NODES.iter().enumerate() {
        let (tx, rx) = link_bytes(name);
        let ((tx0, rx0), p0, c0) = before.get(i).copied().unwrap_or_default();
        let (c, line) = connections(run, i);
        let per_epoch = (tx + rx).saturating_sub(tx0 + rx0) / SPAN;
        let packets = link_packets(name).saturating_sub(p0) / SPAN;
        total += per_epoch;
        let conns = c.saturating_sub(c0) as f64 / SPAN as f64;
        let (full, resumed) = crate::wire::handshakes(run, i, SPAN as usize);
        println!(
            "MIX {case} {name} ({}): {line} link bytes per epoch {per_epoch}, packets per epoch {packets}, connections per epoch {conns:.1}, handshakes full {full} resumed {resumed}",
            all.unwrap_or(mode)
        );
    }
    println!("MIX {case}: link bytes per epoch, all hosts {total}");
    run.memory();
}
