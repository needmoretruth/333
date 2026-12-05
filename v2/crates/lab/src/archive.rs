//! The archive run: `n333-lab archive BIN MODULE DIR COUNT`, real `333-nano`
//! nodes and the real `333-mod-archive` in network namespaces (inside
//! `unshare -rn --mount`), with a stand-in S3 bucket.
//!
//! Node a holds COUNT identities; b, c, d watch them and serve; z advertises
//! serving and is then frozen (SIGSTOP). Beside node e three archives run: a
//! half one, a full one uploading to the bucket (the founder's), and a full one
//! uploading to a bucket that pretends to be nearly 20 GB full. From host x a
//! flood of fresh identities asks b while an honest asker on host h asks in the
//! same epoch. Then node f takes the founder's snapshot from the bucket and keeps
//! filling, and two tampered copies on a disk are refused; node nb takes f's
//! archive's snapshot over 333 alone, and node t, reached only through a relay
//! as through an onion service, is flooded while an established archive asks
//! (`pass.rs`).

use crate::netns::{self, LAN, memory, open_host};
use crate::run::{Run, pause};
use std::io;
use std::path::{Path, PathBuf};
use std::process::Child;
use std::time::Instant;

/// Epoch length of the lab network, in seconds.
pub(crate) const EPOCH: u64 = 20;

/// The lab bucket's keys (the stand-in checks them; they open nothing else).
const KEY: &str = "LABKEY0000000000";
const SECRET: &str = "labsecret0000000000000000000000000000000";

/// The stand-in bucket's address.
const S3: &str = "10.33.0.40:9000";

/// The nearly full bucket's address and what it pretends to hold.
const S3_FULL: &str = "10.33.0.40:9001";
const PRETEND: &str = "19999990000";

const QUIET: [&str; 3] = ["--no-default-sources", "--no-mainline", "--no-nearby"];

/// A module process and its log.
pub(crate) struct Module {
    pub(crate) name: &'static str,
    pub(crate) child: Child,
    pub(crate) log: PathBuf,
}

/// The run; `Err` only for a broken lab, not for a failed expectation (printed).
///
/// # Errors
/// When the namespaces or the processes cannot be set up.
pub(crate) fn archive_run(bin: &str, module: &str, dir: &Path, count: usize) -> io::Result<()> {
    let mut run = Run::new(bin, dir)?;
    let mut modules = Vec::new();
    let result = scene(&mut run, module, count, &mut modules);
    for m in &mut modules {
        let _ = m.child.kill();
        let _ = m.child.wait();
    }
    // A frozen node takes no stop and no kill until it runs again.
    for pid in run.nodes.iter().filter_map(|n| n.pid) {
        let _ = netns::sh(&["kill", "-CONT", &pid.to_string()]);
    }
    run.stop();
    result
}

pub(crate) fn lines_of(log: &Path, start: &str) -> Vec<String> {
    std::fs::read_to_string(log).unwrap_or_default().lines().filter(|l| l.starts_with(start)).map(String::from).collect()
}

/// Starts the archive module beside node `home` in namespace `ns`.
pub(crate) fn start(run: &Run, module: &str, ns: &str, name: &'static str, home: &Path, more: &[&str]) -> io::Result<Module> {
    let dir = run.dir.join(name);
    std::fs::create_dir_all(&dir)?;
    std::fs::write(dir.join("s3-key"), format!("{KEY}\n{SECRET}\n"))?;
    let (home, d) = (home.to_string_lossy().into_owned(), dir.to_string_lossy().into_owned());
    let args = [&[module, "--node-home", &home, "--dir", &d, "--every", "1"][..], more].concat();
    let log = run.dir.join(format!("{name}.log"));
    Ok(Module { name, child: netns::spawn(ns, &args, &log)?, log })
}

fn scene(run: &mut Run, module: &str, count: usize, modules: &mut Vec<Module>) -> io::Result<()> {
    netns::router(&run.dir)?;
    for (name, last) in [("a", 11), ("b", 12), ("c", 13), ("d", 14), ("e", 15), ("z", 16), ("x", 17), ("h", 18), ("nf", 19), ("nb", 20), ("t", 21), ("s3", 40)]
    {
        open_host(name, last)?;
    }
    let me = std::env::current_exe()?.to_string_lossy().into_owned();
    let bucket = run.dir.join("bucket").to_string_lossy().into_owned();
    let full_bucket = run.dir.join("bucket-full").to_string_lossy().into_owned();
    run.helpers.push(netns::spawn("s3", &[&me, "fake-s3", S3, &bucket, "lab", KEY, SECRET], &run.dir.join("s3.log"))?);
    run.helpers.push(netns::spawn("s3", &[&me, "fake-s3", S3_FULL, &full_bucket, "lab", KEY, SECRET, PRETEND], &run.dir.join("s3-full.log"))?);
    let file = run.dir.join("333.txt");
    std::fs::write(&file, b"333")?;
    let epoch = EPOCH.to_string();
    let base = [&["--epoch-seconds", epoch.as_str()][..], &QUIET[..]].concat();
    let a = run.node("a", &[&base[..], &["--listen", &format!("{LAN}.11:3333"), "begin", &file.to_string_lossy()]].concat())?;
    pause(2);
    run.halt(a)?;
    crate::many::add_identities(&run.home(a), count.saturating_sub(1))?;
    run.resume(a, &[])?;
    let t = Instant::now();
    while crate::many::watched(run, a) < count && t.elapsed().as_secs() < 1200 {
        pause(5);
    }
    println!("SIGNED {} of {count} after {:.0} s", crate::many::watched(run, a), t.elapsed().as_secs_f64());
    let (invite, genesis) = (run.nano(None, &run.home(a), &["invite"])?.trim().to_string(), run.id(a));
    watchers(run, &base, &invite, count)?;
    run.helpers.push(netns::spawn("t", &[&me, "relay", crate::pass::RELAY, "127.0.0.1:3333"], &run.dir.join("relay.log"))?);
    let e_home = run.home(5);
    let s3 = format!("http://{S3}");
    let s3_full = format!("http://{S3_FULL}");
    modules.push(start(run, module, "e", "half", &e_home, &["--half"])?);
    modules.push(start(run, module, "e", "full", &e_home, &["--full", "--bucket", &s3, "lab", "auto", "--upload"])?);
    modules.push(start(run, module, "e", "full2", &e_home, &["--full", "--bucket", &s3_full, "lab", "auto", "--upload"])?);
    pause(3 * EPOCH);
    flood(run, &me, &genesis)?;
    pause(6 * EPOCH);
    let founder = run.id(5);
    let nf = take_snapshot(run, module, &invite, &base, &founder, modules)?;
    crate::pass::from_archive(run, module, &invite, &base, nf, modules)?;
    crate::pass::onion(run, 6, 5)?;
    report(run, modules);
    Ok(())
}

/// b, c and d watch a's identities and serve; z joins, offers serving, and is
/// frozen; e joins to run the archives; t joins listening on loopback only.
/// Measures the watchers' own traffic.
fn watchers(run: &mut Run, base: &[&str], invite: &str, count: usize) -> io::Result<()> {
    let mut nodes = Vec::new();
    for (name, last) in [("b", 12), ("c", 13), ("d", 14), ("z", 16), ("e", 15), ("t", 0)] {
        let listen = if last == 0 { "127.0.0.1:3333".to_string() } else { format!("{LAN}.{last}:3333") };
        nodes.push(run.node(name, &[base, &["--listen", &listen, "join", invite]].concat())?);
    }
    let t = Instant::now();
    while [1, 2, 3].iter().any(|&i| crate::many::watched(run, i) < count) && t.elapsed().as_secs() < 10 * EPOCH {
        pause(5);
    }
    println!(
        "WATCHING b={} c={} d={} after {:.0} s",
        crate::many::watched(run, 1),
        crate::many::watched(run, 2),
        crate::many::watched(run, 3),
        t.elapsed().as_secs_f64()
    );
    // Each watcher's own traffic before any archive asks, to set serving beside it.
    // Meanwhile z's record (offering serving) spreads; then it stops answering.
    let before: Vec<(u64, u64)> = ["b", "c", "d"].iter().map(|n| netns::link_bytes(n)).collect();
    let t = Instant::now();
    pause(2 * EPOCH);
    let epochs = t.elapsed().as_secs_f64() / EPOCH as f64;
    for (n, (tx0, rx0)) in ["b", "c", "d"].iter().zip(before) {
        let (tx, rx) = netns::link_bytes(n);
        println!("TRAFFIC {n} tx_per_epoch={:.0} rx_per_epoch={:.0} watching={count}", (tx - tx0) as f64 / epochs, (rx - rx0) as f64 / epochs);
    }
    let z = run.nodes.get(4).and_then(|n| n.pid).unwrap_or_default();
    netns::sh(&["kill", "-STOP", &z.to_string()])?;
    println!("FROZEN z (pid {z})");
    Ok(())
}

/// A flood of fresh identities from host x at b, then an honest asker from h in
/// the same epoch; b's served bytes after.
fn flood(run: &Run, me: &str, genesis: &str) -> io::Result<()> {
    let b = format!("{LAN}.12:3333");
    let epoch = EPOCH.to_string();
    let t = Instant::now();
    let flood = netns::ns("x", &[me, "ask", &b, &epoch, genesis, "400"])?;
    let honest = netns::ns("h", &[me, "ask", &b, &epoch, genesis, "1"])?;
    println!("FLOOD from x: {} in {:.1} s", flood.trim(), t.elapsed().as_secs_f64());
    println!("HONEST from h: {}", honest.trim());
    let status = run.nano(None, &run.home(1), &["status"])?;
    for l in status.lines().filter(|l| l.starts_with("Served to archives")) {
        println!("SERVED b {l}");
    }
    Ok(())
}

/// Copies the founder's snapshot to a disk with `name` changed by one byte.
fn tampered(run: &Run, to: &str, name: &str) -> io::Result<String> {
    let (from, to) = (run.dir.join("full"), run.dir.join(to));
    std::fs::create_dir_all(&to)?;
    for e in std::fs::read_dir(&from)?.flatten() {
        let n = e.file_name().to_string_lossy().into_owned();
        if n.ends_with(".zst") || n == "manifest" {
            std::fs::copy(e.path(), to.join(&n))?;
        }
    }
    let mut bytes = std::fs::read(to.join(name))?;
    let mid = bytes.len() / 2;
    if let Some(b) = bytes.get_mut(mid) {
        *b ^= 1;
    }
    std::fs::write(to.join(name), bytes)?;
    Ok(to.to_string_lossy().into_owned())
}

/// Node f joins, refuses two tampered copies on a disk, takes the founder's
/// snapshot from the bucket and keeps filling.
fn take_snapshot(run: &mut Run, module: &str, invite: &str, base: &[&str], founder: &str, modules: &mut Vec<Module>) -> io::Result<usize> {
    let f = run.node("nf", &[base, &["--listen", &format!("{LAN}.19:3333"), "join", invite]].concat())?;
    pause(EPOCH);
    let home = run.home(f).to_string_lossy().into_owned();
    for (copy, name) in [("usb-flipped", "values.zst"), ("usb-badsig", "manifest")] {
        let from = tampered(run, copy, name)?;
        let d = run.dir.join(format!("{copy}-to")).to_string_lossy().into_owned();
        let out = netns::ns("nf", &["timeout", "120", module, "--full", "--node-home", &home, "--dir", &d, "--from", &from, "--trust", founder]);
        println!("TAMPERED {copy}: {}", out.err().map_or_else(|| "taken (wrong)".into(), |e| e.to_string()));
    }
    let s3 = format!("http://{S3}");
    modules.push(start(run, module, "nf", "second", &run.home(f), &["--full", "--from", "bucket", "--trust", founder, "--bucket", &s3, "lab", "auto"])?);
    pause(5 * EPOCH);
    Ok(f)
}

/// Sizes of the files in an archive directory.
fn sizes(dir: &Path) -> Vec<(String, u64)> {
    let mut v: Vec<(String, u64)> = std::fs::read_dir(dir)
        .into_iter()
        .flatten()
        .flatten()
        .filter_map(|e| Some((e.file_name().to_string_lossy().into_owned(), e.metadata().ok()?.len())))
        .filter(|(n, _)| n.ends_with(".zst") || n == "manifest")
        .collect();
    v.sort();
    v
}

/// Whether any archive file, decompressed, holds a lab address.
fn addresses_in(dir: &Path) -> Vec<String> {
    let mut found = Vec::new();
    let mut stack = vec![dir.to_path_buf()];
    while let Some(d) = stack.pop() {
        for e in std::fs::read_dir(&d).into_iter().flatten().flatten() {
            let p = e.path();
            if p.is_dir() {
                stack.push(p);
                continue;
            }
            let path = p.to_string_lossy().into_owned();
            let plain = if path.ends_with(".zst") {
                netns::sh(&["zstd", "-dc", &path]).unwrap_or_default()
            } else {
                String::from_utf8_lossy(&std::fs::read(&p).unwrap_or_default()).into_owned()
            };
            if plain.contains(LAN) || plain.contains(":3333") || plain.contains("192.168.") {
                found.push(path);
            }
        }
    }
    found
}

fn report(run: &Run, modules: &[Module]) {
    for m in modules {
        let (rss, hwm, _) = memory(m.child.id()).unwrap_or_default();
        println!("MODULE {} rss_kib={rss} peak_kib={hwm}", m.name);
        for l in std::fs::read_to_string(&m.log).unwrap_or_default().lines() {
            println!("  {}: {l}", m.name);
        }
    }
    run.memory();
    for name in ["half", "full", "second", "third"] {
        let s = sizes(&run.dir.join(name));
        println!("FILES {name} {}", s.iter().map(|(n, b)| format!("{n}={b}")).collect::<Vec<_>>().join(" "));
    }
    let puts = lines_of(&run.dir.join("s3.log"), "S3 PUT");
    let deletes = lines_of(&run.dir.join("s3.log"), "S3 DELETE").len() + lines_of(&run.dir.join("s3-full.log"), "S3 DELETE").len();
    let sse = puts.iter().filter(|l| !l.contains("sse=none")).count();
    let bad = lines_of(&run.dir.join("s3.log"), "S3").iter().filter(|l| l.contains("auth=bad")).count();
    println!("BUCKET puts={} deletes={deletes} encrypted={sse} bad_signatures={bad}", puts.len());
    println!("BUCKET-FULL puts={}", lines_of(&run.dir.join("s3-full.log"), "S3 PUT").len());
    // Uploads: the node epoch each manifest was put in (the lab's epochs are unix
    // seconds over EPOCH), and the least gap between two. The key's epoch is the
    // last one sealed, which trails the node by a varying amount.
    let at = |l: &str| l.split("at=").nth(1)?.trim().split(' ').next()?.parse::<u64>().ok();
    let epochs: Vec<u64> = puts.iter().filter(|l| l.contains("/manifest ")).filter_map(|l| Some(at(l)? / EPOCH)).collect();
    let gap = epochs.windows(2).filter_map(|w| Some(w.get(1)? - w.first()?)).min();
    println!("UPLOADS at epochs {epochs:?}, least gap {gap:?}");
    for name in ["half", "full", "second", "third", "bucket"] {
        let found = addresses_in(&run.dir.join(name));
        println!("NO-ADDRESS {name} {}", if found.is_empty() { "ok".into() } else { found.join(" ") });
    }
}
