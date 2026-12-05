//! The answers run: what a reply to a newcomer actually needs, measured on the
//! wire, for the answer shares of `n333_engine` (answer.rs, spec/stable.md 7
//! "Answers"). One `333-nano` holds COUNT identities; a newcomer that watches
//! 3,000 (a PC) joins it and fills its watch from it alone, then one that
//! watches 300 (a board's K). For each it prints the bytes it received until
//! its watch was full, per identity, per epoch while filling (where the shares
//! cap it), and per epoch once full. Same isolation as the other scenes.

use crate::many::{add_identities, watched};
use crate::netns::{self, LAN, open_host};
use crate::run::{Run, pause};
use n333_run_std::{Home, Settings};
use std::io;
use std::path::Path;
use std::time::{Duration, Instant};

/// Epoch length of the lab network, in seconds: the shares are per epoch, so
/// the filling shows epoch by epoch.
const EPOCH: u64 = 20;

/// What the nodes pass so that no entry source runs.
const QUIET: [&str; 3] = ["--no-default-sources", "--no-mainline", "--no-nearby"];

/// The run; `Err` only for a broken lab.
///
/// # Errors
/// When the namespaces or the processes cannot be set up.
pub(crate) fn answers_run(bin: &str, dir: &Path, count: usize) -> io::Result<()> {
    let mut run = Run::new(bin, dir)?;
    let result = scene(&mut run, count);
    run.stop();
    result
}

fn scene(run: &mut Run, count: usize) -> io::Result<()> {
    netns::router(&run.dir)?;
    open_host("a", 11)?;
    open_host("b", 12)?;
    open_host("c", 13)?;
    let file = run.dir.join("333.txt");
    std::fs::write(&file, b"333")?;
    let epoch = EPOCH.to_string();
    let base = [&["--epoch-seconds", epoch.as_str()][..], &QUIET[..]].concat();
    let a = run.node("a", &[&base[..], &["--listen", &format!("{LAN}.11:3333"), "begin", &file.to_string_lossy()]].concat())?;
    pause(2);
    run.halt(a)?;
    add_identities(&run.home(a), count.saturating_sub(1))?;
    run.resume(a, &[])?;
    let t = Instant::now();
    while watched(run, a) < count && t.elapsed() < Duration::from_secs(3600) {
        pause(10);
    }
    println!("SIGNED {} of {count} after {:.0} s", watched(run, a), t.elapsed().as_secs_f64());
    let invite = run.nano(None, &run.home(a), &["invite"])?.trim().to_string();
    for (name, last, watch) in [("b", 12u8, 3000usize), ("c", 13, 300)] {
        // The newcomer's K, set before it joins (join keeps the settings it finds).
        let home = Home::new(run.dir.join(name));
        home.save_settings(&Settings { watch, ..Settings::default() })?;
        let rx0 = netns::link_bytes(name).1;
        let i = run.node(name, &[&base[..], &["--listen", &format!("{LAN}.{last}:3333"), "join", &invite]].concat())?;
        fill(run, i, name, watch.min(count + 1), rx0);
    }
    Ok(())
}

/// Watches node `i` fill its watch of `want` identities, then three more epochs.
fn fill(run: &Run, i: usize, name: &str, want: usize, rx0: u64) {
    let t = Instant::now();
    let mut last = rx0;
    let mut have = 0;
    while have < want && t.elapsed() < Duration::from_secs(3600) {
        pause(EPOCH);
        let rx = netns::link_bytes(name).1;
        have = watched(run, i);
        println!("FILL {name} at {:.0} s: received {} bytes this epoch, watches {have} of {want}", t.elapsed().as_secs_f64(), rx - last);
        last = rx;
    }
    let (secs, total) = (t.elapsed().as_secs_f64(), last - rx0);
    let per = total / want.max(1) as u64;
    println!("FILLED {name} K={want}: {total} bytes in {secs:.0} s ({:.1} epochs), {per} bytes per identity", secs / EPOCH as f64);
    let (rx1, t) = (netns::link_bytes(name).1, Instant::now());
    pause(3 * EPOCH);
    let steady = (netns::link_bytes(name).1 - rx1) as f64 * EPOCH as f64 / t.elapsed().as_secs_f64();
    println!("STEADY {name} K={want}: {steady:.0} bytes received per epoch once full");
}
