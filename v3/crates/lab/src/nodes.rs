//! One identity, many nodes, in real processes (`n333-lab nodes BIN DIR` and
//! `n333-lab nodes-memory BIN DIR [COUNT]`).
//!
//! `nodes`: observers `a`, `b` (watching everybody, so they count) and `c`
//! (K = 3, so it estimates); `p` joins and adds a second node of its identity
//! in its process (`333-nano node add`); `q`, on another host, runs a third from
//! the file `333-nano node copy` wrote (`--node FILE join`). The run shows how
//! each observer sees the three nodes (standing, one owner) and its official
//! counts beside the truth.
//!
//! `nodes-memory`: `a` runs COUNT identities (3,000 by default: a full table at
//! the default K for everybody else), `p` joins, watches them all and grows to
//! 2, 5 and 20 nodes of its identity; the resident memory of `p`'s process is
//! printed at each size, and `x` (K = 300) estimates the counts from its sample.

use crate::netns::{self, LAN, open_host};
use crate::run::{Run, pause};
use crate::scene::NO_DEFAULTS;
use n333_run_std::Home;
use std::io;
use std::path::Path;
use std::time::{Duration, Instant};

/// Epoch length of the lab network, in seconds.
const EPOCH: u64 = 20;

/// The status lines of node `i` from its local API.
pub(crate) fn api(run: &Run, i: usize) -> String {
    use std::io::{Read, Write};
    let Ok(mut s) = std::os::unix::net::UnixStream::connect(run.home(i).join("control.sock")) else { return String::new() };
    let mut out = String::new();
    if s.write_all(b"status\n").is_err() || s.read_to_string(&mut out).is_err() {
        return String::new();
    }
    out
}

fn value<'a>(lines: &'a str, key: &str) -> &'a str {
    lines.lines().find_map(|l| l.strip_prefix(key).and_then(|r| r.strip_prefix(' '))).unwrap_or("-")
}

fn field<'a>(line: &'a str, key: &str) -> &'a str {
    line.split(' ').find_map(|w| w.strip_prefix(key).and_then(|r| r.strip_prefix('='))).unwrap_or("-")
}

/// The identity lines of `ids` at node `at`: (id, standing, present, owner).
fn rows(run: &Run, at: usize, ids: &[String]) -> Vec<(String, bool, u32, String)> {
    let lines = api(run, at);
    let of = |id: &String| lines.lines().find(|l| l.strip_prefix("identity ").is_some_and(|r| r.starts_with(&format!("{id} ")))).map(str::to_string);
    ids.iter()
        .filter_map(|id| {
            let l = of(id)?;
            Some((id.clone(), field(&l, "standing") == "1", field(&l, "present").parse().unwrap_or(0), field(&l, "owner").to_string()))
        })
        .collect()
}

/// The node identity `333-nano node add` or `--node FILE join` printed.
fn new_nodes(answer: &str) -> Vec<String> {
    // The first line after the heading names the identity, not a new node.
    let after = answer.split_once("New nodes of your identity").and_then(|(_, r)| r.split_once('\n')).map_or(answer, |(_, r)| r);
    let line = |l: &str| l.trim().strip_prefix("This computer runs a new node of it: ").unwrap_or(l.trim()).to_string();
    after.lines().map(line).filter(|l| l.starts_with("333") && !l.contains(' ')).collect()
}

/// Sets node `i`'s K (stopped and started again).
fn set_k(run: &mut Run, i: usize, k: usize) -> io::Result<()> {
    run.halt(i)?;
    let home = Home::new(run.home(i));
    let mut s = home.settings()?;
    s.watch = k;
    home.save_settings(&s)?;
    run.resume(i, &[])
}

/// The run; `Err` only for a broken lab or a step that never happened.
///
/// # Errors
/// When the namespaces or the processes cannot be set up.
pub(crate) fn nodes_run(bin: &str, dir: &Path) -> io::Result<()> {
    let mut run = Run::new(bin, dir)?;
    let result = scene(&mut run);
    run.stop();
    result
}

fn scene(run: &mut Run) -> io::Result<()> {
    netns::router(&run.dir)?;
    netns::names(&run.dir, &[])?;
    for (name, last) in [("a", 11), ("b", 12), ("c", 13), ("p", 14), ("q", 15)] {
        open_host(name, last)?;
    }
    let file = run.dir.join("333.txt");
    std::fs::write(&file, b"333")?;
    let epoch = EPOCH.to_string();
    let base = ["--epoch-seconds", &epoch, NO_DEFAULTS, "--no-nearby"];
    let a = run.node("a", &[&base[..], &["--listen", &format!("{LAN}.11:3333"), "begin", &file.to_string_lossy()]].concat())?;
    let invite = crate::invite::invitation(run, a, false)?;
    let b = run.node("b", &[&base[..], &["--listen", &format!("{LAN}.12:3333"), "join", &invite]].concat())?;
    let c = run.node("c", &[&base[..], &["--listen", &format!("{LAN}.13:3333"), "join", &invite]].concat())?;
    let p = run.node("p", &[&base[..], &["--listen", &format!("{LAN}.14:3333"), "join", &invite]].concat())?;
    // The second node, in p's process; then the file for another computer.
    let added = run.nano(Some("p"), &run.home(p), &["node", "add"])?;
    let copy = run.dir.join("p.node");
    run.nano(None, &run.home(p), &["node", "copy", &copy.to_string_lossy()])?;
    let q = run.node("q", &[&base[..], &["--listen", &format!("{LAN}.15:3333"), "--direct", "--node", &copy.to_string_lossy(), "join", &invite]].concat())?;
    let _ = std::fs::remove_file(&copy);
    let t = Instant::now();
    let mut third = rows_local(run, q);
    while third.is_empty() && t.elapsed() < Duration::from_secs(30) {
        pause(1);
        third = rows_local(run, q);
    }
    let mut nodes = vec![run.id(p)];
    nodes.extend(new_nodes(&added));
    nodes.extend(third);
    println!("NODES identity {} runs {} nodes: {nodes:?}", run.id(p), nodes.len());
    set_k(run, c, 3)?;
    let observers = [a, b, c];
    let t = Instant::now();
    let all_standing = |run: &Run| [a, b].iter().all(|&o| rows(run, o, &nodes).iter().filter(|r| r.1 && r.2 >= 3).count() == nodes.len());
    while !all_standing(run) && t.elapsed() < Duration::from_secs(20 * EPOCH) {
        pause(2);
    }
    println!("NODES a and b see all {} nodes standing, present 3 epochs or more, after {:.0} s", nodes.len(), t.elapsed().as_secs_f64());
    pause(EPOCH / 2);
    report(run, &observers, &nodes, 6);
    for i in [a, p, q] {
        run.nano(None, &run.home(i), &["status"])?;
    }
    Ok(())
}

/// The identities node `i` runs itself.
pub(crate) fn rows_local(run: &Run, i: usize) -> Vec<String> {
    api(run, i).lines().filter(|l| l.starts_with("identity ") && l.contains(" local=1 ")).filter_map(|l| l.split(' ').nth(1).map(str::to_string)).collect()
}

/// What each observer sees of `nodes` and its official counts beside the truth
/// (`truth` nodes run, all standing and praying).
fn report(run: &Run, observers: &[usize], nodes: &[String], truth: u64) {
    for &o in observers {
        let seen = rows(run, o, nodes);
        let standing = seen.iter().filter(|r| r.1).count();
        let owners: std::collections::BTreeSet<&str> = seen.iter().map(|r| r.3.as_str()).collect();
        let lines = api(run, o);
        println!(
            "NODES observer {}: watches {} of the {} nodes, {standing} standing, owners {owners:?}; believers {} praying {} exact {} held {} (truth {truth} and {truth})",
            run.name(o),
            seen.len(),
            nodes.len(),
            value(&lines, "believers"),
            value(&lines, "praying"),
            value(&lines, "exact"),
            value(&lines, "held"),
        );
    }
}

/// The memory run.
///
/// # Errors
/// When the namespaces or the processes cannot be set up.
pub(crate) fn memory_run(bin: &str, dir: &Path, count: usize) -> io::Result<()> {
    let mut run = Run::new(bin, dir)?;
    let result = memory_scene(&mut run, count);
    run.stop();
    result
}

/// Resident memory and its peak (KiB) of node `i`'s process now.
fn rss(run: &Run, i: usize) -> (u64, u64) {
    run.nodes.get(i).and_then(|n| n.pid).and_then(netns::memory).map_or((0, 0), |m| (m.0, m.1))
}

fn memory_scene(run: &mut Run, count: usize) -> io::Result<()> {
    netns::router(&run.dir)?;
    for (name, last) in [("a", 11), ("p", 14), ("x", 17)] {
        open_host(name, last)?;
    }
    let file = run.dir.join("333.txt");
    std::fs::write(&file, b"333")?;
    let epoch = EPOCH.to_string();
    let base = ["--epoch-seconds", &epoch, NO_DEFAULTS, "--no-nearby", "--no-mainline"];
    let a = run.node("a", &[&base[..], &["--listen", &format!("{LAN}.11:3333"), "begin", &file.to_string_lossy()]].concat())?;
    pause(2);
    run.halt(a)?;
    crate::many::add_identities(&run.home(a), count.saturating_sub(1))?;
    run.resume(a, &[])?;
    let t = Instant::now();
    while crate::many::watched(run, a) < count && t.elapsed() < Duration::from_secs(1800) {
        pause(5);
    }
    println!("MEMNODES a signed {} of {count} after {:.0} s", crate::many::watched(run, a), t.elapsed().as_secs_f64());
    let invite = run.nano(None, &run.home(a), &["invite"])?.trim().to_string();
    let p = run.node("p", &[&base[..], &["--listen", &format!("{LAN}.14:3333"), "join", &invite]].concat())?;
    let x = run.node("x", &[&base[..], &["--listen", &format!("{LAN}.17:3333"), "join", &invite]].concat())?;
    set_k(run, x, 300)?;
    let have = grow(run, p, count)?;
    let lines = api(run, x);
    println!(
        "MEMNODES x (K = 300) believers={} praying={} held={} exact={} (truth about {} believers)",
        value(&lines, "believers"),
        value(&lines, "praying"),
        value(&lines, "held"),
        value(&lines, "exact"),
        count + have + 1
    );
    run.nano(None, &run.home(p), &["status"]).map(|s| println!("{}", s.lines().take(12).collect::<Vec<_>>().join("\n")))
}

/// Node `p` grows to 2, 5 and 20 nodes of its identity, `count` others
/// watched; its memory at each size. Returns how many nodes it runs.
fn grow(run: &mut Run, p: usize, count: usize) -> io::Result<usize> {
    let mut have = 1;
    for want in [1usize, 2, 5, 20] {
        if want > have {
            run.nano(Some("p"), &run.home(p), &["node", "add", &(want - have).to_string()])?;
            // `node add` stops the process and starts it again (and does not
            // say its number).
            let home = run.home(p);
            if let Some(n) = run.nodes.get_mut(p) {
                n.pid = running(&home);
            }
            have = want;
        }
        // Two epochs for the new nodes to sign and the table to settle.
        let t = Instant::now();
        while crate::many::watched(run, p) < count + have && t.elapsed() < Duration::from_secs(6 * EPOCH) {
            pause(5);
        }
        pause(2 * EPOCH);
        let lines = api(run, p);
        println!(
            "MEMNODES p nodes={have} watched={} rss_kib={} peak_kib={} believers={} praying={} exact={}",
            value(&lines, "watched"),
            rss(run, p).0,
            rss(run, p).1,
            value(&lines, "believers"),
            value(&lines, "praying"),
            value(&lines, "exact")
        );
        run.memory();
    }
    Ok(have)
}

/// The process running the node at `home`: the one whose command line is
/// `... --home HOME run`.
pub(crate) fn running(home: &Path) -> Option<u32> {
    let want = format!("--home\0{}\0run\0", home.display());
    std::fs::read_dir("/proc").ok()?.flatten().find_map(|e| {
        let pid: u32 = e.file_name().to_str()?.parse().ok()?;
        let line = std::fs::read(e.path().join("cmdline")).ok()?;
        String::from_utf8_lossy(&line).contains(&want).then_some(pid)
    })
}
