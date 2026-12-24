//! A plugin that moves a node to Tor, put on and taken off in 333 Standard while
//! the node runs (`n333-lab plugin BIN DIR SCRIPT`): `a` begins, `b` joins, and
//! `v` joins directly, on links whose packets are counted as in `crate::toroff`.
//! `SCRIPT STEP HOME BIN DIR` then uses the window in `v`'s namespace, one step at
//! a time: it installs a plugin whose settings say `connection = "tor"`, switches it
//! off, on, and takes it out.
//!
//! From the moment `way` says Tor, everything `v` sends with this machine's own
//! address is counted, through every step: it has to be nothing. And `v`'s prayers
//! at `a` over the whole scene are set beside those of `b`, which nobody touched:
//! a round that was lost to the change is a prayer fewer.

use crate::netns::{self, LAN, open_host};
use crate::run::{Run, pause};
use crate::scene::NO_DEFAULTS;
use crate::toroff::{EPOCH, Watched, counter, kill_all, own_resolver};
use std::io;
use std::os::unix::fs::PermissionsExt;
use std::path::Path;
use std::time::{Duration, Instant};

/// What is done to the plugin, in this order.
const STEPS: [&str; 4] = ["install", "off", "on", "remove"];

/// The run.
///
/// # Errors
/// For a broken lab, and when anything left `v` past Tor or a prayer was lost.
pub(crate) fn plugin_run(bin: &str, dir: &Path, script: &str) -> io::Result<()> {
    let mut run = Run::new(bin, dir)?;
    let result = scene(&mut run, script);
    run.stop();
    let _ = kill_all(&dir.to_string_lossy(), "");
    let wrong = result?;
    println!("PLUGIN: {wrong} things went wrong");
    if wrong == 0 { Ok(()) } else { Err(io::Error::other("the plugin's change let something out, or lost a prayer")) }
}

/// Whether the last line of the home's `way` says Tor.
fn on_tor(home: &Path) -> bool {
    std::fs::read_to_string(home.join("way")).is_ok_and(|t| t.lines().last().is_some_and(|l| l.starts_with("tor ")))
}

/// The links, `v`'s counters and capture, and a stand-in Tor in the place of the
/// computer's own.
fn network(run: &mut Run) -> io::Result<()> {
    netns::router(&run.dir)?;
    netns::names(&run.dir, &[])?;
    std::fs::write(run.dir.join("resolv.conf"), format!("nameserver {LAN}.1\noptions timeout:1 attempts:1\n"))?;
    for (name, last) in [("a", 11), ("b", 12), ("v", 15)] {
        open_host(name, last)?;
        netns::ns(name, &["ip", "route", "add", "default", "via", &format!("{LAN}.1"), "metric", "900"])?;
    }
    counter("v")?;
    let cap = run.dir.join("v.pcap");
    run.helpers.push(netns::spawn("v", &["tcpdump", "-i", "vv", "-nn", "-U", "-Z", "root", "-w", &cap.to_string_lossy()], &run.dir.join("tcpdump.log"))?);
    // The stand-in Tor, in the place of the computer's own.
    let tor = run.dir.join("v-tor");
    let me = std::env::current_exe()?.to_string_lossy().into_owned();
    std::fs::write(&tor, format!("#!/bin/sh\nexec {me} fake-tor {} {LAN}.15 \"$@\"\n", run.dir.display()))?;
    std::fs::set_permissions(&tor, std::fs::Permissions::from_mode(0o755))?;
    own_resolver(run)
}

fn scene(run: &mut Run, script: &str) -> io::Result<usize> {
    network(run)?;
    let file = run.dir.join("333.txt");
    std::fs::write(&file, b"333")?;
    let epoch = EPOCH.to_string();
    let base = ["--epoch-seconds", epoch.as_str(), NO_DEFAULTS, "--no-nearby"];
    let a = run.node("a", &[&base[..], &["--listen", &format!("{LAN}.11:3333"), "begin", &file.to_string_lossy()]].concat())?;
    let invite = crate::invite::invitation(run, a, false)?;
    pause(5);
    let b = run.node("b", &[&base[..], &["--listen", &format!("{LAN}.12:3333"), "join", &invite]].concat())?;
    // Every entry source on, as at home: each is one more thing that could go out.
    let v = run.node("v", &["--epoch-seconds", &epoch, "join", &invite])?;
    let ids = [run.id(b), run.id(v)];
    let seen = run.seen_by_all(&[a], &ids[1], 120);
    println!("PLUGIN v counted by a after {}", seen.map_or_else(|| "more than 120 s".to_string(), |s| format!("{s:.0} s")));
    pause(EPOCH * 2);

    let w = Watched::of("v", run);
    let count = |run: &Run| ids.each_ref().map(|id| run.present(a, id).unwrap_or(0));
    let before = count(run);
    let mut wrong = steps(run, &w, script)?;
    // A prayer that arrives while the next round goes on is counted still.
    pause(EPOCH * 2);
    let after = count(run);
    let [other, own] = [0, 1].map(|i| after.get(i).copied().unwrap_or(0).saturating_sub(before.get(i).copied().unwrap_or(0)));
    println!("PLUGIN prayers at a over the whole scene: b {other}, v {own}");
    // The one of the round now may not be there yet.
    if own + 1 < other {
        wrong += 1;
        println!("PLUGIN: FAILED, v lost {} prayers", other - own);
    }
    Ok(wrong)
}

/// Every step on the plugin, with what left `v` past Tor in each.
fn steps(run: &Run, w: &Watched, script: &str) -> io::Result<usize> {
    let mut wrong = 0;
    for (i, name) in STEPS.iter().enumerate() {
        let mut child =
            netns::spawn("v", &[script, name, &w.home.to_string_lossy(), &run.bin, &run.dir.to_string_lossy()], &run.dir.join(format!("{name}.log")))?;
        let t = Instant::now();
        while i == 0 && !on_tor(&w.home) && t.elapsed() < Duration::from_secs(120) && child.try_wait()?.is_none() {
            std::thread::sleep(Duration::from_millis(5));
        }
        if i == 0 {
            println!("PLUGIN {name}: way says Tor after {:.1} s: {}", t.elapsed().as_secs_f64(), on_tor(&w.home));
            // What it sent directly until now was what its user had chosen.
            let _ = (w.take("datagrams"), w.take("opened"));
        }
        let done = child.wait()?;
        pause(EPOCH);
        let (udp, opened, sockets) = (w.take("datagrams"), w.take("opened"), w.open_sockets());
        let status = w.status(run);
        println!(
            "PLUGIN {name}: {udp} UDP packets, {opened} TCP connections past Tor, {sockets} sockets open to others | {} | script {done}",
            status.lines().next().unwrap_or("(not running)")
        );
        wrong += usize::from(udp + opened + sockets > 0) + usize::from(!done.success()) + usize::from(!on_tor(&w.home));
    }
    Ok(wrong)
}
