//! The keeping run: `n333-lab keep BIN MODULE DIR COUNT EPOCH EPOCHS`, real
//! `333-nano` nodes and the real `333-mod-archive` in network namespaces (inside
//! `unshare -rn --mount`), on epochs of EPOCH seconds.
//!
//! Node a holds COUNT identities. s1, s2 and s3 keep their past windows
//! (`--history 333`, as 333 Standard sets it); b keeps none, as the bare nano.
//! Node n runs a full archive from the start; after 10 epochs it and its
//! archive are off for 5 epochs (more than a day of the main network, 4.3
//! epochs) and catch up from the others. After EPOCHS epochs node l joins with a
//! new full archive and fills the epochs before it joined: within the
//! attendance window from every node's Recent, before it from the kept windows
//! of s1 to s3. Reports each node's memory and what it keeps on disk, and what
//! each archive sealed (from which epoch, and how many epochs with nobody
//! present: a hole no node could fill).

use crate::archive::{Module, lines_of, start};
use crate::netns::{LAN, memory, open_host, router};
use crate::run::{Run, pause};
use n333_run_std::Home;
use std::io;
use std::path::Path;
use std::time::{Instant, SystemTime, UNIX_EPOCH};

const QUIET: [&str; 3] = ["--no-default-sources", "--no-mainline", "--no-nearby"];

/// The run; `Err` only for a broken lab, not for a failed expectation (printed).
///
/// # Errors
/// When the namespaces or the processes cannot be set up.
pub(crate) fn keep_run(bin: &str, module: &str, dir: &Path, count: usize, epoch: u64, epochs: u64) -> io::Result<()> {
    let mut run = Run::new(bin, dir)?;
    let mut modules = Vec::new();
    let result = scene(&mut run, module, count, epoch, epochs, &mut modules);
    for m in &mut modules {
        let _ = m.child.kill();
        let _ = m.child.wait();
    }
    run.stop();
    result
}

fn now_epoch(epoch: u64) -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_secs()) / epoch
}

/// Waits until epoch `e` has begun.
fn until_epoch(epoch: u64, e: u64) {
    while now_epoch(epoch) < e {
        pause(1);
    }
}

fn scene(run: &mut Run, module: &str, count: usize, epoch: u64, epochs: u64, modules: &mut Vec<Module>) -> io::Result<()> {
    router(&run.dir)?;
    for (name, last) in [("a", 11), ("s1", 12), ("s2", 13), ("s3", 14), ("b", 15), ("n", 16), ("l", 17)] {
        open_host(name, last)?;
    }
    let file = run.dir.join("333.txt");
    std::fs::write(&file, b"333")?;
    let secs = epoch.to_string();
    let base = [&["--epoch-seconds", secs.as_str()][..], &QUIET[..]].concat();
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
    let invite = run.nano(None, &run.home(a), &["invite"])?.trim().to_string();
    for (name, last, history) in [("s1", 12, "333"), ("s2", 13, "333"), ("s3", 14, "333"), ("b", 15, "0"), ("n", 16, "0")] {
        let listen = format!("{LAN}.{last}:3333");
        run.node(name, &[&base[..], &["--listen", &listen, "--history", history, "join", &invite]].concat())?;
    }
    let t = Instant::now();
    while (1..=4).any(|i| crate::many::watched(run, i) < count) && t.elapsed().as_secs() < 30 * epoch.max(20) {
        pause(2);
    }
    let first = now_epoch(epoch);
    println!("WATCHING s1={} b={} at epoch {first} after {:.0} s", crate::many::watched(run, 1), crate::many::watched(run, 4), t.elapsed().as_secs_f64());
    day_off(run, module, modules, epoch, first)?;
    until_epoch(epoch, first + epochs);
    run.memory();
    disk(run);
    let l = run.node("l", &[&base[..], &["--listen", &format!("{LAN}.17:3333"), "join", &invite]].concat())?;
    let joined = now_epoch(epoch);
    println!("JOINED l at epoch {joined}, network from epoch {first}");
    modules.push(start(run, module, "l", "l-full", &run.home(l), &["--full"])?);
    until_epoch(epoch, joined + 12);
    report(run, modules, first);
    Ok(())
}

/// Node n and its archive run 10 epochs, are off for 5 or 6 (more than a day
/// of the main network), and run again from the same files.
fn day_off(run: &mut Run, module: &str, modules: &mut Vec<Module>, epoch: u64, first: u64) -> io::Result<()> {
    let n = 5;
    modules.push(start(run, module, "n", "n-full", &run.home(n), &["--full"])?);
    // A day off for n and its archive, then on again.
    until_epoch(epoch, first + 10);
    let off = now_epoch(epoch);
    run.halt(n)?;
    if let Some(m) = modules.first_mut() {
        let _ = m.child.kill();
        let _ = m.child.wait();
    }
    until_epoch(epoch, off + 6);
    run.resume(n, &[])?;
    let back = now_epoch(epoch);
    println!("OFF n from epoch {off} to {back}");
    // The same archive directory again; the log of its first run kept aside.
    std::fs::rename(run.dir.join("n-full.log"), run.dir.join("n-full-before.log"))?;
    if let Some(m) = modules.first_mut() {
        m.log = run.dir.join("n-full-before.log");
    }
    modules.push(start(run, module, "n", "n-full", &run.home(n), &["--full"])?);
    Ok(())
}

/// What each node keeps on disk: its kept windows (count and bytes), the
/// watch table and values, and the logs.
fn disk(run: &Run) {
    for i in 0..run.nodes.len() {
        let journal = Home::new(run.home(i)).journal();
        let (mut kept, mut kept_bytes, mut other) = (0, 0, Vec::new());
        let mut stack = vec![journal.clone()];
        while let Some(d) = stack.pop() {
            for e in std::fs::read_dir(&d).into_iter().flatten().flatten() {
                let (p, len) = (e.path(), e.metadata().map_or(0, |m| m.len()));
                let name = e.file_name().to_string_lossy().into_owned();
                if p.is_dir() {
                    stack.push(p);
                } else if name.starts_with("history-") {
                    (kept, kept_bytes) = (kept + 1, kept_bytes + len);
                } else if len >= 1024 {
                    other.push(format!("{name}={len}"));
                }
            }
        }
        other.sort();
        println!("DISK {} kept_windows={kept} kept_bytes={kept_bytes} {}", run.name(i), other.join(" "));
    }
}

fn report(run: &Run, modules: &[Module], first: u64) {
    run.memory();
    disk(run);
    println!("NETWORK from epoch {first}");
    for m in modules {
        let (rss, hwm, _) = memory(m.child.id()).unwrap_or_default();
        println!("MODULE {} rss_kib={rss} peak_kib={hwm}", m.name);
        for l in lines_of(&m.log, "") {
            println!("  {}: {l}", m.name);
        }
    }
}
