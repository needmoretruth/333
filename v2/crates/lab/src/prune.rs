//! The growing-files run (`n333-lab prune BIN DIR [COUNT] [ROUNDS]`): node `a`
//! holds COUNT identities (default 3,000, a PC's K) and peer `b` watches them.
//! `a` signs every address, then signs them all again ROUNDS times (default 2)
//! by switching its encryption mode, which changes what its records state. Every
//! epoch the run prints the size of each file the two nodes write; a node's
//! logs must stay flat once compacted while every re-signing comes in. Last `a`
//! stops and newcomer `n` joins by `b`'s invitation: it must get every
//! identity's newest address from `b` alone.

use crate::many::{add_identities, watched};
use crate::netns::{self, LAN, open_host};
use crate::run::{Run, pause};
use n333_engine::{Journal, Log};
use n333_msg::{Address, open_signed};
use n333_store_fs::FsJournal;
use n333_wire::Identity;
use std::collections::BTreeMap;
use std::io;
use std::path::Path;
use std::time::{Duration, Instant};

/// Epoch length of the lab network, in seconds.
const EPOCH: u64 = 20;

/// What the nodes pass so that no entry source runs: the peer joins by invitation.
const QUIET: [&str; 3] = ["--no-default-sources", "--no-mainline", "--no-nearby"];

/// The logs of a journal, as the run names them.
const LOGS: [&str; 5] = ["address", "inception", "batch", "equivocation", "rotation"];

/// Bytes of the files under `dir`, all levels down.
fn tree_bytes(dir: &Path) -> u64 {
    std::fs::read_dir(dir)
        .into_iter()
        .flatten()
        .flatten()
        .map(|e| if e.path().is_dir() { tree_bytes(&e.path()) } else { e.metadata().map_or(0, |m| m.len()) })
        .sum()
}

/// One node's files: each log, the leaf logs together, the values, the node's
/// own log file, and everything in its home.
fn sizes(home: &Path) -> String {
    let j = home.join("journal");
    let size = |p: &Path| std::fs::metadata(p).map_or(0, |m| m.len());
    let mut out: Vec<String> = LOGS.iter().map(|l| format!("{l}={}", size(&j.join(format!("{l}.log"))))).collect();
    let leaves: u64 = std::fs::read_dir(&j)
        .into_iter()
        .flatten()
        .flatten()
        .filter(|e| e.file_name().to_string_lossy().starts_with("leaves-"))
        .map(|e| e.metadata().map_or(0, |m| m.len()))
        .sum();
    out.push(format!("leaves={leaves}"));
    out.push(format!("values={}", tree_bytes(&j.join("values"))));
    out.push(format!("log={}", size(&home.join("log"))));
    out.push(format!("home={}", tree_bytes(home)));
    out.join(" ")
}

/// Node `i`'s invitation, once it answers (a node holding thousands of
/// identities takes a while to load them).
fn invitation(run: &Run, i: usize) -> io::Result<String> {
    let t = Instant::now();
    loop {
        match run.nano(None, &run.home(i), &["invite"]) {
            Ok(text) => return Ok(text.trim().to_string()),
            Err(e) if t.elapsed() > Duration::from_secs(600) => return Err(e),
            Err(_) => pause(5),
        }
    }
}

/// Address records (kind 102) node `i` stored since it last started.
fn addresses_stored(run: &Run, i: usize) -> usize {
    std::fs::read_to_string(run.home(i).join("log")).unwrap_or_default().lines().filter(|l| l.ends_with("record stored, kind 102")).count()
}

/// Prints every node's file sizes each epoch until `done` holds or `limit`
/// seconds pass; whether it held.
fn sample_until(run: &Run, started: Instant, limit: u64, done: impl Fn() -> bool) -> bool {
    let t = Instant::now();
    loop {
        for (i, n) in run.nodes.iter().enumerate() {
            if n.pid.is_some_and(|p| Path::new(&format!("/proc/{p}")).exists()) {
                println!("SIZES t={:.0} {} {}", started.elapsed().as_secs_f64(), run.name(i), sizes(&run.home(i)));
            }
        }
        if done() {
            return true;
        }
        if t.elapsed() > Duration::from_secs(limit) {
            return false;
        }
        pause(EPOCH);
    }
}

/// `prune BIN DIR [COUNT] [ROUNDS]`.
///
/// # Errors
/// As [`prune_run`].
pub(crate) fn prune_cmd(bin: &str, dir: &Path, rest: &[&str]) -> io::Result<()> {
    let n: Vec<usize> = rest.iter().filter_map(|x| x.parse().ok()).collect();
    prune_run(bin, dir, n.first().copied().unwrap_or(3_000), n.get(1).copied().unwrap_or(2))
}

/// The run; `Err` only for a broken lab, not for a failed expectation (printed).
///
/// # Errors
/// When the namespaces or the processes cannot be set up.
pub(crate) fn prune_run(bin: &str, dir: &Path, count: usize, rounds: usize) -> io::Result<()> {
    let mut run = Run::new(bin, dir)?;
    let result = scene(&mut run, count, rounds);
    run.stop();
    result
}

fn scene(run: &mut Run, count: usize, rounds: usize) -> io::Result<()> {
    netns::router(&run.dir)?;
    for (name, last) in [("a", 11), ("b", 12), ("n", 13)] {
        open_host(name, last)?;
    }
    let file = run.dir.join("333.txt");
    std::fs::write(&file, b"333")?;
    let epoch = EPOCH.to_string();
    let base = [&["--epoch-seconds", epoch.as_str()][..], &QUIET[..]].concat();
    let a = run.node("a", &[&base[..], &["--listen", &format!("{LAN}.11:3333"), "begin", &file.to_string_lossy()]].concat())?;
    // b joins while a holds one identity: a node busy signing thousands of
    // records takes no newcomer.
    let invite = invitation(run, a)?;
    let b = run.node("b", &[&base[..], &["--listen", &format!("{LAN}.12:3333"), "join", &invite]].concat())?;
    let started = Instant::now();
    let joined = sample_until(run, started, 30 * EPOCH, || watched(run, b) >= 2);
    println!("JOINED b watches {} ({joined})", watched(run, b));
    run.halt(a)?;
    add_identities(&run.home(a), count.saturating_sub(1))?;
    run.resume(a, &[])?;
    // At most two signatures a tick: a generous limit.
    let limit = 60 + count as u64;
    let signed = sample_until(run, started, limit, || addresses_stored(run, a) >= count);
    println!(
        "ROUND 0 a signed {} addresses ({signed}) after {:.0} s; b watches {}",
        addresses_stored(run, a),
        started.elapsed().as_secs_f64(),
        watched(run, b)
    );
    for round in 1..=rounds {
        // Another mode states another key: every address is signed again.
        let mode = if round % 2 == 1 { "off" } else { "on" };
        // a's log counts every record it ever stored: this round's come on top.
        let before = addresses_stored(run, a);
        run.halt(a)?;
        run.resume(a, &["--encrypt", mode])?;
        let t = Instant::now();
        let signed = sample_until(run, started, limit, || addresses_stored(run, a) >= before + count);
        println!(
            "ROUND {round} a signed {} addresses again ({signed}) in {:.0} s; b stored {} addresses so far",
            addresses_stored(run, a).saturating_sub(before),
            t.elapsed().as_secs_f64(),
            addresses_stored(run, b)
        );
    }
    sample_until(run, started, 2 * EPOCH, || false);
    late(run, (a, b), &base, started, rounds)
}

/// `a` stops, and newcomer `n` joins by `b`'s invitation: whatever it gets, it
/// gets from `b`. Prints whether it holds the record `b` holds of each identity.
fn late(run: &mut Run, (a, b): (usize, usize), base: &[&str], started: Instant, rounds: usize) -> io::Result<()> {
    let held = watched(run, b);
    println!("BEFORE b stored {} address records in all; without compaction its address.log would hold them all", addresses_stored(run, b));
    run.halt(a)?;
    let invite = invitation(run, b)?;
    let n = run.node("n", &[base, &["--listen", &format!("{LAN}.13:3333"), "join", &invite]].concat())?;
    let t = Instant::now();
    let got = sample_until(run, started, 20 * EPOCH, || watched(run, n) >= held);
    println!("LATE n watches {} of b's {held} after {:.0} s ({got})", watched(run, n), t.elapsed().as_secs_f64());
    run.halt(n)?;
    run.halt(b)?;
    let (at_b, at_n) = (addresses(&run.home(b))?, addresses(&run.home(n))?);
    let same = at_b.iter().filter(|(id, e)| at_n.get(*id) == Some(*e)).count();
    let newest = at_b.values().filter(|(_, keyed)| *keyed == (rounds.is_multiple_of(2))).count();
    println!("NEWEST b holds {} addresses, {newest} of them of the last round; n holds the same record as b for {same}", at_b.len());
    Ok(())
}

/// The address records in the journal of the stopped node at `home`: each
/// identity's epoch, and whether its record names a key (the round's mode).
fn addresses(home: &Path) -> io::Result<BTreeMap<Identity, (u64, bool)>> {
    let j = FsJournal::open(&home.join("journal"))?;
    let mut out = BTreeMap::new();
    for at in j.positions(Log::Address) {
        let Some(o) = j.read(Log::Address, at).and_then(|b| open_signed::<Address>(&b).ok()) else { continue };
        if let Some(id) = o.body.identity() {
            let e = out.entry(id).or_insert((0, false));
            if o.body.epoch >= e.0 {
                *e = (o.body.epoch, o.body.key.is_some());
            }
        }
    }
    Ok(out)
}
