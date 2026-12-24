//! `n333-lab defaults BIN DIR [NODES]`: what the two numbers of a node's set-up
//! that its user can turn, `neighbours` and `watch`, do for the network and cost
//! the node. One network of real `333-nano` processes runs with each choice in
//! turn, all of them restarted between two:
//!
//! - every node with 4, 8, 16 and 32 neighbours, watching everybody;
//! - every fourth node with 32 and the others with 8 (only the strong ones raise it);
//! - every node with 8 neighbours, watching a quarter and a half of the network.
//!
//! Per choice, over [`ROUNDS`] epochs: how far into the epoch the last leaf of a
//! watched node reached the last node, how many nodes took a node's leaf from its
//! own hand, the bytes a node sends in an epoch, its memory; then every third
//! node is cut off at an epoch's start, and the same is asked of those left.

use crate::netns::{self, LAN, link_bytes, open_host};
use crate::run::{Run, pause};
use n333_run_std::Home;
use std::io;
use std::path::Path;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

/// Epoch length of the lab network, in seconds.
const EPOCH: u64 = 64;
/// Epochs measured for each choice.
const ROUNDS: u32 = 3;

/// Unix time with its fraction.
fn now() -> f64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map_or(0.0, |d| d.as_secs_f64())
}

/// Waits for the next epoch to begin; its number.
fn next_epoch() -> u64 {
    let at = now();
    let len = EPOCH as f64;
    let next = (at / len).floor() + 1.0;
    std::thread::sleep(Duration::from_secs_f64((next * len - at).max(0.0)));
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss, reason = "an epoch number")]
    {
        next as u64
    }
}

/// The nodes `status` watches, how many of them pray now by it, and how many took
/// its own leaf.
fn held(run: &Run, i: usize, gone: &[String]) -> (usize, usize, usize) {
    let socket = Home::new(run.home(i)).control();
    let text = n333_modkit::os::request(&socket, "status", Duration::from_secs(5)).unwrap_or_default();
    let ids = || text.lines().filter_map(|l| l.strip_prefix("identity ")).filter(|l| !gone.iter().any(|g| l.starts_with(g.as_str())));
    let took = text.lines().find_map(|l| l.strip_prefix("took-leaf ")?.trim().parse().ok()).unwrap_or(0);
    (ids().count(), ids().filter(|l| l.split(' ').any(|w| w == "praying=1")).count(), took)
}

fn mean(v: &[f64]) -> f64 {
    v.iter().sum::<f64>() / v.len().max(1) as f64
}

/// One epoch from its start: the seconds until each node of `on` held the leaf of
/// everybody it watches (`gone` left out), or the epoch's length.
fn follow(run: &Run, on: &[usize], gone: &[String]) -> Vec<f64> {
    let start = now();
    let mut at = vec![EPOCH as f64; on.len()];
    let mut left: Vec<usize> = (0..on.len()).collect();
    while !left.is_empty() && now() - start < EPOCH as f64 - 3.0 {
        left.retain(|k| {
            let (all, praying, _) = on.get(*k).map_or((1, 0, 0), |i| held(run, *i, gone));
            let whole = all > 1 && praying == all;
            if whole && let Some(a) = at.get_mut(*k) {
                *a = now() - start;
            }
            !whole
        });
        std::thread::sleep(Duration::from_millis(250));
    }
    at
}

fn line(name: &str, at: &[f64], lens: f64) -> String {
    let mut s = at.to_vec();
    s.sort_by(f64::total_cmp);
    let of = |p: usize| s.get((s.len() * p / 100).min(s.len().saturating_sub(1))).copied().unwrap_or(0.0) / lens * 100.0;
    let never = at.iter().filter(|a| **a >= lens).count();
    format!("{name}: whole at {:.0}% of the epoch (median), {:.0}% (95th), {:.0}% (last), not whole {never} of {}", of(50), of(95), of(100), at.len())
}

/// Restarts every node with what `choice` gives node `i`.
fn restart(run: &mut Run, choice: impl Fn(usize) -> (usize, usize)) -> io::Result<()> {
    let n = run.nodes.len();
    for i in 0..n {
        run.halt(i)?;
        let home = Home::new(run.home(i));
        let mut s = home.settings()?;
        (s.neighbours, s.watch) = choice(i);
        home.save_settings(&s)?;
    }
    for i in 0..n {
        run.resume(i, &[])?;
    }
    Ok(())
}

fn measure(run: &mut Run, name: &str) -> io::Result<()> {
    let all: Vec<usize> = (0..run.nodes.len()).collect();
    // One whole epoch after the restart, so every node ran at the start of the next.
    next_epoch();
    next_epoch();
    let sent: Vec<(u64, u64)> = run.nodes.iter().map(|n| link_bytes(n.name)).collect();
    let (mut at, mut took) = (Vec::new(), Vec::new());
    for _ in 0..ROUNDS {
        at.extend(follow(run, &all, &[]));
        let left = EPOCH as f64 - now() % EPOCH as f64;
        std::thread::sleep(Duration::from_secs_f64((left - 2.0).max(0.0)));
        took.extend(all.iter().map(|i| held(run, *i, &[]).2 as f64));
        next_epoch();
    }
    let bytes: Vec<f64> = run.nodes.iter().zip(&sent).map(|(n, s)| link_bytes(n.name).0.saturating_sub(s.0) as f64 / f64::from(ROUNDS)).collect();
    let rss: Vec<f64> = run.nodes.iter().filter_map(|n| netns::memory(n.pid?)).map(|m| m.0 as f64).collect();
    println!("CHOICE {}", line(name, &at, EPOCH as f64));
    let most = bytes.iter().copied().fold(0.0, f64::max);
    println!("COST {name}: handed to {:.1} nodes, sends {:.1} KB an epoch (most {:.1}), rss {:.0} KB", mean(&took), mean(&bytes) / 1e3, most / 1e3, mean(&rss));
    // Every third node goes at once, at an epoch's start.
    next_epoch();
    let (cut, on): (Vec<usize>, Vec<usize>) = all.iter().partition(|i| *i % 3 == 1);
    for i in &cut {
        netns::sh(&["ip", "netns", "exec", run.name(*i), "ip", "link", "set", &format!("v{}", run.name(*i)), "down"])?;
    }
    let gone: Vec<String> = cut.iter().map(|i| run.id(*i)).collect();
    println!("CUT {}", line(name, &follow(run, &on, &gone), EPOCH as f64));
    next_epoch();
    println!("CUT+1 {}", line(name, &follow(run, &on, &gone), EPOCH as f64));
    for i in &cut {
        netns::sh(&["ip", "netns", "exec", run.name(*i), "ip", "link", "set", &format!("v{}", run.name(*i)), "up"])?;
    }
    Ok(())
}

/// The run; `Err` only for a broken lab.
///
/// # Errors
/// When the namespaces or the processes cannot be set up.
pub(crate) fn defaults_run(bin: &str, dir: &Path, nodes: usize) -> io::Result<()> {
    let mut run = Run::new(bin, dir)?;
    let result = scene(&mut run, nodes);
    run.stop();
    result
}

fn scene(run: &mut Run, nodes: usize) -> io::Result<()> {
    netns::router(&run.dir)?;
    let file = run.dir.join("333.txt");
    std::fs::write(&file, b"333")?;
    let epoch = EPOCH.to_string();
    let base = ["--epoch-seconds", &epoch, "--no-default-sources", "--no-mainline", "--no-nearby"];
    let mut invite = String::new();
    for i in 0..nodes {
        // One name per namespace, for as long as the lab runs.
        let name: &'static str = Box::leak(format!("n{i}").into_boxed_str());
        let last = u8::try_from(40 + i).map_err(io::Error::other)?;
        open_host(name, last)?;
        let listen = format!("{LAN}.{last}:3333");
        let own = ["--listen", listen.as_str()];
        if i == 0 {
            run.node(name, &[&base[..], &own, &["begin", &file.to_string_lossy()]].concat())?;
            pause(2);
            invite = run.nano(None, &run.home(0), &["invite"])?.trim().to_string();
        } else {
            run.node(name, &[&base[..], &own, &["join", &invite]].concat())?;
        }
    }
    let t = std::time::Instant::now();
    while (0..nodes).any(|i| held(run, i, &[]).0 < nodes) && t.elapsed() < Duration::from_secs(8 * EPOCH) {
        pause(2);
    }
    println!("NETWORK of {nodes}, everybody knows everybody after {:.0} s", t.elapsed().as_secs_f64());
    for n in [4, 8, 16, 32] {
        restart(run, |_| (n, 3_000))?;
        measure(run, &format!("neighbours {n}"))?;
    }
    restart(run, |i| (if i % 4 == 0 { 32 } else { 8 }, 3_000))?;
    measure(run, "neighbours 32 on every fourth, 8 elsewhere")?;
    for k in [nodes / 4, nodes / 2] {
        restart(run, |_| (8, k))?;
        measure(run, &format!("watch {k} of {nodes}"))?;
    }
    Ok(())
}
