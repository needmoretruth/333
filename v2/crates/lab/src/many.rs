//! The many-identities run: one real `333-nano` process holding many identities
//! (a thousand by default) in a network-namespace lab, with one ordinary peer
//! joined to it. It measures what the process costs once every identity has
//! signed its address: resident memory, the pages it touches (working set),
//! private dirty pages, and how much it reads from its journal each epoch. Both
//! nodes run in the encryption mode given (default `on`), to compare the modes.

use crate::netns::{self, LAN, open_host};
use crate::run::{Run, pause};
use n333_crypto::Seed;
use n333_engine::{Journal, Local};
use n333_run_std::Home;
use n333_store_fs::FsJournal;
use std::io;
use std::path::Path;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

/// Epoch length of the lab network, in seconds.
const EPOCH: u64 = 20;

/// Batch height of the added identities: 1,024 epochs of 20 seconds outlast the
/// run, and the trees build in microseconds (height 20 takes about a second each).
const HEIGHT: u8 = 10;

/// What the nodes pass so that no entry source runs: the peer joins by invitation.
const QUIET: [&str; 3] = ["--no-default-sources", "--no-mainline", "--no-nearby"];

/// Starts node `name` with `args` (a `begin`), gives it `count` identities in
/// all and waits until it watches them or `limit` passes; says how long that took.
///
/// # Errors
/// When the node cannot be started, stopped or given the identities.
pub(crate) fn holder(run: &mut Run, name: &'static str, args: &[&str], count: usize, limit: Duration) -> io::Result<usize> {
    let a = run.node(name, args)?;
    pause(2);
    run.halt(a)?;
    add_identities(&run.home(a), count.saturating_sub(1))?;
    run.resume(a, &[])?;
    let t = Instant::now();
    while watched(run, a) < count && t.elapsed() < limit {
        pause(5);
    }
    println!("SIGNED {} of {count} identities of {name} after {:.0} s", watched(run, a), t.elapsed().as_secs_f64());
    Ok(a)
}

/// Adds `count` identities to the stopped node at `home`, made in its current
/// epoch: their seeds and documents
/// in the home, their presence-chain checkpoints in its journal.
pub(crate) fn add_identities(home: &Path, count: usize) -> io::Result<()> {
    let home = Home::new(home.to_path_buf());
    let mut journal = FsJournal::open(&home.journal())?;
    let now = SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_secs());
    // The node's own epoch length: identities made in a later epoch than the
    // network's are not yet valid, and the node never signs for them.
    let epoch = now / u64::from(home.settings()?.net.max(1));
    for _ in 0..count {
        let mut seed = [0u8; 32];
        getrandom::fill(&mut seed).map_err(|e| io::Error::other(e.to_string()))?;
        let (local, marks) = Local::create(Seed::from_bytes(seed), epoch, HEIGHT).ok_or_else(|| io::Error::other("identity"))?;
        home.save_identity(local.seed(), &local.inception, local.roots())?;
        journal.put(&Local::chain_key(&local.id, 0), &marks);
    }
    Ok(())
}

/// Identities node `i` watches now, from its status table.
pub(crate) fn watched(run: &Run, i: usize) -> usize {
    let home = run.home(i).to_string_lossy().into_owned();
    netns::sh(&[&run.bin, "--home", &home, "status"]).map_or(0, |t| t.lines().filter(|l| l.starts_with("333")).count())
}

/// (bytes read through system calls, bytes read from the disk, read calls) of a
/// process so far.
fn reads(pid: u32) -> (u64, u64, u64) {
    let io = std::fs::read_to_string(format!("/proc/{pid}/io")).unwrap_or_default();
    let get = |k: &str| io.lines().find_map(|l| l.strip_prefix(k)?.trim().parse().ok()).unwrap_or(0);
    (get("rchar:"), get("read_bytes:"), get("syscr:"))
}

/// The run; `Err` only for a broken lab, not for a failed expectation (printed).
///
/// # Errors
/// When the namespaces or the processes cannot be set up.
pub(crate) fn many_run(bin: &str, dir: &Path, count: usize, encrypt: &str, serve: bool) -> io::Result<()> {
    let mut run = Run::new(bin, dir)?;
    let result = scene(&mut run, count, encrypt, serve);
    run.stop();
    result
}

fn scene(run: &mut Run, count: usize, encrypt: &str, serve: bool) -> io::Result<()> {
    netns::router(&run.dir)?;
    open_host("a", 11)?;
    open_host("b", 12)?;
    open_host("x", 17)?;
    let file = run.dir.join("333.txt");
    std::fs::write(&file, b"333")?;
    let epoch = EPOCH.to_string();
    let base = [&["--epoch-seconds", epoch.as_str(), "--encrypt", encrypt][..], &QUIET[..]].concat();
    let a = run.node("a", &[&base[..], &["--listen", &format!("{LAN}.11:3333"), "begin", &file.to_string_lossy()]].concat())?;
    pause(2);
    run.halt(a)?;
    let t = Instant::now();
    add_identities(&run.home(a), count.saturating_sub(1))?;
    let home = Home::new(run.home(a));
    let mut settings = home.settings()?;
    settings.serve = serve;
    home.save_settings(&settings)?;
    println!("ADDED {} identities in {:.1} s", count.saturating_sub(1), t.elapsed().as_secs_f64());
    run.resume(a, &[])?;
    // Every identity signs its address once (a third of a second each).
    let t = Instant::now();
    while watched(run, a) < count && t.elapsed() < Duration::from_secs(1200) {
        pause(5);
    }
    println!("SIGNED {} of {count} after {:.0} s", watched(run, a), t.elapsed().as_secs_f64());
    // The peak so far is the signing's alone, before any peer syncs.
    run.memory();
    let invite = run.nano(None, &run.home(a), &["invite"])?.trim().to_string();
    let b = run.node("b", &[&base[..], &["--listen", &format!("{LAN}.12:3333"), "join", &invite]].concat())?;
    let seen = run.seen_by_all(&[a], &run.id(b), 4 * EPOCH);
    println!("JOINED b counted present by a after {seen:?} s; b watches {}", watched(run, b));
    pause(2 * EPOCH);
    run.memory();
    print_reads(run);
    run.working_set(1, 3 * EPOCH)?;
    run.memory();
    crate::wire::report(run, 0, 6);
    asked_samples(run, a, serve)?;
    greedy_flood(run, &base, b)?;
    run.nano(None, &run.home(b), &["status"]).map(drop)
}

/// What each node reads per epoch, over two epochs each.
fn print_reads(run: &Run) {
    for n in &run.nodes {
        let Some(pid) = n.pid else { continue };
        let before = reads(pid);
        let t = Instant::now();
        pause(2 * EPOCH);
        let after = reads(pid);
        let per = |x: u64, y: u64| (x.saturating_sub(y)) as f64 * EPOCH as f64 / t.elapsed().as_secs_f64();
        println!(
            "READS {} rchar_per_epoch={:.0} disk_read_bytes_per_epoch={:.0} read_calls_per_epoch={:.0}",
            n.name,
            per(after.0, before.0),
            per(after.1, before.1),
            per(after.2, before.2)
        );
    }
}

/// Two more samples, five epochs apart: memory that keeps growing shows here
/// (the newcomer is still filling its watch at the first two). Node `a` is
/// asked for what it observed in each epoch (four pages from b's host), so a
/// serving node is measured while it serves; one that does not refuses. Then
/// three epochs of a flood of fresh identities from host x. a's bytes sent per
/// epoch are printed for both.
fn asked_samples(run: &Run, a: usize, serve: bool) -> io::Result<()> {
    let (me, at, genesis) = (std::env::current_exe()?.to_string_lossy().into_owned(), format!("{LAN}.11:3333"), run.id(a));
    let per_epoch = |tx0: u64, t: Instant| (netns::link_bytes("a").0.saturating_sub(tx0)) as f64 * EPOCH as f64 / t.elapsed().as_secs_f64();
    for _ in 0..2 {
        let (tx0, t) = (netns::link_bytes("a").0, Instant::now());
        for _ in 0..5 {
            let asked = netns::ns("b", &[&me, "ask", &at, &EPOCH.to_string(), &genesis, "4"]).unwrap_or_default();
            print!("{asked}");
            pause(EPOCH);
        }
        println!("TRAFFIC a asked serve={serve} tx_per_epoch={:.0}", per_epoch(tx0, t));
        run.memory();
    }
    let (tx0, t) = (netns::link_bytes("a").0, Instant::now());
    for _ in 0..3 {
        let flood = netns::ns("x", &[&me, "ask", &at, &EPOCH.to_string(), &genesis, "400"]).unwrap_or_default();
        print!("FLOOD {flood}");
        pause(EPOCH / 2);
    }
    println!("TRAFFIC a flood serve={serve} tx_per_epoch={:.0}", per_epoch(tx0, t));
    let status = run.nano(None, &run.home(a), &["status"])?;
    println!("SERVE {serve} {}", status.lines().find(|l| l.starts_with("Served to archives")).unwrap_or("nothing served"));
    Ok(())
}

/// At an epoch's start, when node b (which watches every identity of a) still
/// lacks most leaves of the epoch, 400 greedy strangers from host x ask b for
/// everything a stranger can ask for, while a newcomer on host n joins by b's
/// invitation. Prints b's bytes sent per epoch meanwhile, what the strangers got,
/// and when b counted the newcomer.
fn greedy_flood(run: &mut Run, base: &[&str], b: usize) -> io::Result<()> {
    open_host("n", 13)?;
    let (me, at, genesis) = (std::env::current_exe()?.to_string_lossy().into_owned(), format!("{LAN}.12:3333"), run.id(0));
    let now = SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_secs());
    pause(EPOCH - now % EPOCH);
    let (tx0, t) = (netns::link_bytes("b").0, Instant::now());
    let flood = std::thread::spawn(move || netns::ns("x", &[&me, "greedy", &at, &EPOCH.to_string(), &genesis, "400"]).unwrap_or_default());
    let invite = run.nano(None, &run.home(b), &["invite"])?.trim().to_string();
    let n = run.node("n", &[base, &["--listen", &format!("{LAN}.13:3333"), "join", &invite]].concat())?;
    let seen = run.seen_by_all(&[b], &run.id(n), 4 * EPOCH);
    let got = flood.join().unwrap_or_default();
    let secs = t.elapsed().as_secs_f64();
    let tx = netns::link_bytes("b").0.saturating_sub(tx0);
    print!("GREEDY at b: {got}");
    println!("GREEDY b tx_per_epoch={:.0} over {secs:.0} s; newcomer counted present by b after {seen:?} s", tx as f64 * EPOCH as f64 / secs);
    Ok(())
}
