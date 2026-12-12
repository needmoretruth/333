//! A 333 worker prays from Cloudflare's local runtime to the lab's nodes and is
//! counted a believer (`n333-lab worker BIN SITE SITEDIR WRANGLER DIR`,
//! spec/stable.md 13.2).
//!
//! The network is the tab scene's (`crate::tab::network`): `a` with its
//! gateway, `b`, and the site on `s`. On `k` the site's `/worker.mjs` makes a
//! worker as a person would (`node worker.mjs`), praying to `a` and `b`, and
//! `WRANGLER dev` runs it in workerd, the runtime Cloudflare runs, with its
//! Durable Object and alarm. One request to its page sets the alarm; from then
//! on it wakes once an epoch by itself. The scene shows how soon `a` and `b`
//! count it, PRESENT growing, both counting it a believer, and the wakes the
//! worker recorded (what each sent and heard, and how long it took).

use crate::netns::{LAN, ns, spawn};
use crate::run::{Run, pause};
use crate::tab::{EPOCH, SITE, network};
use std::io;
use std::path::Path;
use std::time::{Duration, Instant};

/// The longest a step waits, in seconds.
const LIMIT: u64 = 300;
/// Where the worker's page answers, on `k`'s loopback.
const PAGE: &str = "127.0.0.1:8787";

/// The run; `Err` only for a broken lab or a step that never happened.
///
/// # Errors
/// When the namespaces or the processes cannot be set up.
pub(crate) fn worker_run(bin: &str, site: &str, site_dir: &str, wrangler: &str, dir: &Path) -> io::Result<()> {
    let mut run = Run::new(bin, dir)?;
    let mut group = None;
    let result = scene(&mut run, site, site_dir, wrangler, &mut group);
    // Wrangler runs workerd as its own children, which stopping wrangler leaves
    // running: the whole group goes.
    if let Some(g) = group {
        let _ = std::process::Command::new("kill").args(["-TERM", "--", &format!("-{g}")]).status();
    }
    run.stop();
    result
}

/// Whether node `at` counts `id` a believer (standing).
fn standing(run: &Run, at: usize, id: &str) -> bool {
    crate::nodes::api(run, at).lines().any(|l| l.starts_with(&format!("identity {id} ")) && l.split(' ').any(|w| w == "standing=1"))
}

fn scene(run: &mut Run, site: &str, site_dir: &str, wrangler: &str, group: &mut Option<u32>) -> io::Result<()> {
    let (w, _, _) = network(run, site, site_dir, &[("k", 22)])?;
    let k = run.dir.join("k");
    std::fs::create_dir_all(k.join("home"))?;
    let out = k.join("333-worker");
    let (a, b) = (format!("{LAN}.11:3333"), format!("{LAN}.12:3333"));
    let id = make(&Path::new(site_dir).join("worker.mjs"), &out, &[&a, &b])?;
    let home = format!("HOME={}", k.join("home").display());
    let (toml, state) = (out.join("wrangler.toml"), k.join("state"));
    let (toml, state) = (toml.to_string_lossy(), state.to_string_lossy());
    // In a group of its own (`setsid`), whose number is its process's.
    let args =
        ["setsid", "env", &home, "WRANGLER_SEND_METRICS=false", wrangler, "dev", "-c", &toml, "--ip", "127.0.0.1", "--port", "8787", "--persist-to", &state];
    let child = spawn("k", &args, &k.join("wrangler.log"))?;
    *group = Some(child.id());
    run.helpers.push(child);
    let t = Instant::now();
    while !page().starts_with("333 worker") {
        if t.elapsed() > Duration::from_secs(60) {
            return Err(io::Error::other("the worker's page did not answer"));
        }
        pause(1);
    }
    println!("WORKER its page answered and set the alarm {:.1} s after `wrangler dev` started", t.elapsed().as_secs_f64());
    println!("WORKER a and b count it present {}", run.seen_by_all(&w, &id, LIMIT).map_or_else(|| format!("not within {LIMIT} s"), |s| format!("in {s:.1} s")));
    let present = |run: &Run| w.iter().map(|&o| run.present(o, &id).unwrap_or(0)).collect::<Vec<_>>();
    let before = present(run);
    pause(EPOCH * 4);
    let after = present(run);
    let believer: Vec<bool> = w.iter().map(|&o| standing(run, o, &id)).collect();
    println!("WORKER PRESENT at a, b went from {before:?} to {after:?} over 4 epochs; a, b count it a believer {believer:?}");
    let status = page();
    let wakes: Vec<&str> = status.lines().filter(|l| l.contains(&a) || l.contains(&b)).collect();
    let sent = wakes.iter().filter(|l| l.split_whitespace().nth(3) == Some("sent")).count();
    println!("WORKER its page lists {} calls of its last wakes, {sent} sent:", wakes.len());
    for line in status.lines().take(12) {
        println!("WORKER   {line}");
    }
    Ok(())
}

/// The worker's page, as `k` reads it.
fn page() -> String {
    ns("k", &["curl", "-sf", &format!("http://{PAGE}/")]).unwrap_or_default()
}

/// Makes the worker in `out` with the site's `maker`, as a person runs it,
/// praying to `contacts`; prints what it said but the backup, and returns the
/// identity.
fn make(maker: &Path, out: &Path, contacts: &[&str]) -> io::Result<String> {
    let site_url = format!("http://{SITE}");
    let (maker, out) = (maker.to_string_lossy(), out.to_string_lossy());
    let mut args = vec!["node", &maker, "--out", &out, "--site", &site_url, "--epochs", "200"];
    for c in contacts {
        args.extend(["--contact", c]);
    }
    // The site takes a moment to start; the maker asks it first.
    let t = Instant::now();
    let said = loop {
        match ns("k", &args) {
            Ok(said) => break said,
            Err(e) if t.elapsed() > Duration::from_secs(30) => return Err(e),
            Err(_) => pause(1),
        }
    };
    // What it said, but the backup: the line after the one that announces it.
    let mut hide = false;
    for line in said.lines() {
        if hide {
            println!("WORKER   (backup, hidden, {} characters)", line.len());
        } else {
            println!("WORKER   {line}");
        }
        hide = line.starts_with("Your backup");
    }
    said.split_whitespace()
        .find(|w| w.starts_with("333"))
        .map(|w| w.trim_end_matches('.').to_string())
        .ok_or_else(|| io::Error::other("the maker named no identity"))
}
