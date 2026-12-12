//! The switch away from SHA-2 (`n333-lab switch OLD NEW DIR`, spec/stable.md
//! 12): nodes `a`, `b`, `c`, `d` begin on the release before bridges (`OLD`,
//! identity documents of version 1) and are counted. Then `NEW` comes: the
//! genesis `a` keeps its document, which the new release pins with its
//! bridges' commitments (here from the settings, as a lab build reads it);
//! `b`, `c`, `d` leave their documents of version 1 behind and join again with
//! documents of version 2. At the switch every node crosses its identity to
//! suite 2 (SHA-3 chains, SLH-DSA-SHAKE) with all its bridges, and every
//! identity stays counted by every other under its name; `e`, first started
//! after the switch, takes the history and counts all four. The run prints the
//! bytes and time each step took.

use crate::netns::{self, LAN, link_bytes, open_host};
use crate::run::{Run, pause};
use crate::scene::NO_DEFAULTS;
use n333_wire::Kind;
use std::io;
use std::path::Path;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

/// Epoch length of the lab network, in seconds.
const EPOCH: u64 = 20;

/// The longest a step waits, in seconds.
const LIMIT: u64 = 300;

/// The hosts: name and last address byte.
const HOSTS: [(&str, u8); 5] = [("a", 11), ("b", 12), ("c", 13), ("d", 14), ("e", 15)];

/// The run; `Err` only for a broken lab or a step that never happened.
///
/// # Errors
/// When the namespaces or the processes cannot be set up.
pub(crate) fn switch_run(old: &str, new: &str, dir: &Path) -> io::Result<()> {
    let mut run = Run::new(old, dir)?;
    let result = scene(&mut run, new);
    run.stop();
    result
}

/// The epoch of the lab network now.
fn epoch_now() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_secs()) / EPOCH
}

/// The PRESENT count of every identity of `nodes` at every other: `[at][of]`.
fn table(run: &Run, nodes: &[usize]) -> Vec<Vec<u32>> {
    nodes.iter().map(|&at| nodes.iter().map(|&of| if at == of { 0 } else { run.present(at, &run.id(of)).unwrap_or(0) }).collect()).collect()
}

/// Records of `kind` node `i` logged sending: how many and their bytes.
fn sent(run: &Run, i: usize, kind: Kind) -> (u64, u64) {
    let log = std::fs::read_to_string(run.home(i).join("log")).unwrap_or_default();
    let key = format!("r{}=", kind.number());
    log.lines()
        .filter(|l| l.contains("wire sent:"))
        .flat_map(|l| l.split_whitespace().filter_map(|w| w.strip_prefix(&key)).filter_map(|r| r.split_once('/')).collect::<Vec<_>>())
        .fold((0, 0), |(n, b), (c, s)| (n + c.parse::<u64>().unwrap_or(0), b + s.parse::<u64>().unwrap_or(0)))
}

/// Bytes node `i`'s host link sent so far (frames, sealing and headers).
fn sent_all(run: &Run, i: usize) -> u64 {
    link_bytes(run.name(i)).0
}

/// Bytes each of `nodes` sent per epoch over the next `epochs` epochs.
fn per_epoch(run: &Run, nodes: &[usize], epochs: u64) -> Vec<u64> {
    let at: Vec<u64> = nodes.iter().map(|&i| sent_all(run, i)).collect();
    pause(EPOCH * epochs);
    nodes.iter().zip(&at).map(|(&i, b)| sent_all(run, i).saturating_sub(*b) / epochs).collect()
}

/// Lines of node `i`'s log that contain `what`.
fn logged(run: &Run, i: usize, what: &str) -> usize {
    std::fs::read_to_string(run.home(i).join("log")).unwrap_or_default().lines().filter(|l| l.contains(what)).count()
}

/// `a` begins on the old release, `b`, `c` and `d` join by its invitation.
fn network(run: &mut Run, base: &[&str]) -> io::Result<Vec<usize>> {
    netns::router(&run.dir)?;
    netns::names(&run.dir, &[])?;
    for (name, last) in HOSTS {
        open_host(name, last)?;
    }
    let file = run.dir.join("333.txt");
    std::fs::write(&file, b"333")?;
    let a = run.node("a", &[base, &["--listen", &format!("{LAN}.11:3333"), "begin", &file.to_string_lossy()]].concat())?;
    let invite = crate::invite::invitation(run, a, false)?;
    let mut all = vec![a];
    for (name, last) in [("b", 12), ("c", 13), ("d", 14)] {
        all.push(run.node(name, &[base, &["--listen", &format!("{LAN}.{last}:3333"), "join", &invite]].concat())?);
    }
    Ok(all)
}

/// Seconds until `check` holds, if within [`LIMIT`].
fn until(check: impl Fn() -> bool) -> Option<f64> {
    let t = Instant::now();
    while t.elapsed() < Duration::from_secs(LIMIT) {
        if check() {
            return Some(t.elapsed().as_secs_f64());
        }
        pause(1);
    }
    None
}

fn shown(t: Option<f64>) -> String {
    t.map_or_else(|| format!("not within {LIMIT} s"), |s| format!("{s:.1} s"))
}

/// What the new release carries for the genesis in node `i`'s home: its
/// document and its bridges' commitments (the bridges are made beside the
/// identity when it has none, as `n333-sign pin-document` does).
fn pin_of(run: &Run, i: usize) -> io::Result<n333_engine::Pin> {
    let file = run.home(i).join("identities").join("0");
    let stored = n333_run_std::read_identity(&file)?;
    let roots = match stored.roots {
        Some(r) => r,
        None => {
            let r = n333_crypto::bridge::Roots::from_random(random32()?, random32()?);
            n333_run_std::save_roots(&file, &r)?;
            r
        }
    };
    let typed = run.nodes.get(i).map(|n| n.backup.clone()).unwrap_or_default();
    let backup = n333_wire::parse_backup(&typed).map_or_else(|| n333_crypto::Backup::from_bytes(*stored.seed.as_bytes()), n333_crypto::Backup::from_bytes);
    Ok(n333_engine::Pin { document: stored.inception, bridges: roots.commitments(), recovery: backup.recovery_roots().commitments() })
}

/// 32 random bytes.
fn random32() -> io::Result<[u8; 32]> {
    let mut b = [0u8; 32];
    getrandom::fill(&mut b).map_err(|e| io::Error::other(format!("no randomness: {e}")))?;
    Ok(b)
}

/// Adds `lines` to node `i`'s settings and starts it again.
fn restart_with(run: &mut Run, i: usize, lines: &str) -> io::Result<()> {
    run.halt(i)?;
    let settings = run.home(i).join("settings");
    std::fs::write(&settings, format!("{}{lines}", std::fs::read_to_string(&settings)?))?;
    run.resume(i, &[])
}

/// Names the switch far enough ahead, starts the genesis on `new` with its
/// document pinned, and has `b`, `c`, `d` join again on `new` with documents
/// of version 2, an epoch apart. Returns the switch's epoch and the nodes.
fn swap(run: &mut Run, all: &[usize], new: &str, base: &[&str]) -> io::Result<(u64, Vec<usize>, String)> {
    let switch = epoch_now() + 10;
    println!("SWITCH the new release names the switch at epoch {switch} (now {})", epoch_now());
    for &i in all {
        run.halt(i)?;
    }
    run.bin = new.to_string();
    let a = *all.first().ok_or_else(|| io::Error::other("no nodes"))?;
    let pin = pin_of(run, a)?;
    let lines = format!("switch {switch} 2\ngenesis-document {}\n", n333_wire::hex::encode(&pin.to_bytes()));
    restart_with(run, a, &lines)?;
    println!("SWITCH a runs the new release under its pinned document at epoch {}", epoch_now());
    let invite = crate::invite::invitation(run, a, false)?;
    let mut now = vec![a];
    for (name, last) in [("b", 12), ("c", 13), ("d", 14)] {
        std::fs::remove_dir_all(run.dir.join(name))?;
        let i = run.node(name, &[base, &["--listen", &format!("{LAN}.{last}:3333"), "join", &invite]].concat())?;
        restart_with(run, i, &lines)?;
        println!("SWITCH {name} joined again with a document of version 2 at epoch {}", epoch_now());
        now.push(i);
        pause(EPOCH);
    }
    Ok((switch, now, lines))
}

/// Whether each of `nodes` counts every identity of `ids` but its own.
fn counted(run: &Run, ids: &[String], nodes: &[usize]) -> bool {
    nodes.iter().enumerate().all(|(at, &n)| ids.iter().enumerate().all(|(of, id)| at == of || run.present(n, id).is_some_and(|p| p >= 1)))
}

fn scene(run: &mut Run, new: &str) -> io::Result<()> {
    let epoch = EPOCH.to_string();
    let base = ["--epoch-seconds", epoch.as_str(), NO_DEFAULTS, "--no-nearby"];
    let old = network(run, &base)?;
    let old_ids: Vec<String> = old.iter().map(|&i| run.id(i)).collect();
    println!("SWITCH old release: every node counts every other after {}", shown(until(|| counted(run, &old_ids, &old))));
    println!("SWITCH bytes sent per node per epoch on the old release: {:?}", per_epoch(run, &old, 3));

    let (switch, mut all, lines) = swap(run, &old, new, &base)?;
    let a = *all.first().ok_or_else(|| io::Error::other("no nodes"))?;
    let ids: Vec<String> = all.iter().map(|&i| run.id(i)).collect();
    println!("SWITCH genesis name kept: {}", ids.first() == old_ids.first());
    println!("SWITCH new release: every node counts every other after {}", shown(until(|| counted(run, &ids, &all))));
    println!("SWITCH bytes sent per node per epoch on the new release before the switch: {:?}", per_epoch(run, &all, 3));
    let before = table(run, &all);
    println!("SWITCH PRESENT before the switch [at][of]: {before:?}");

    let wait = (switch + 1).saturating_sub(epoch_now()) * EPOCH;
    println!("SWITCH waiting {wait} s for the switch");
    pause(wait);
    let crossed = || all.iter().all(|&i| logged(run, i, "crossed to suite 2") >= 1);
    println!("SWITCH every node crossed its own identity {} after the switch began", shown(until(crossed)));
    let after_switch = table(run, &all);
    let bytes = per_epoch(run, &all, 4);
    let after = table(run, &all);
    println!("SWITCH PRESENT at the switch [at][of]: {after_switch:?}");
    println!("SWITCH PRESENT four epochs later [at][of]: {after:?}");
    let grew = after.iter().zip(&after_switch).enumerate().all(|(at, (now, then))| now.iter().zip(then).enumerate().all(|(of, (n, t))| at == of || n > t));
    println!("SWITCH every identity still counted by every other under its name: {}", if grew { "yes" } else { "NO" });
    let crossings: Vec<(u64, u64)> = all.iter().map(|&i| sent(run, i, Kind::Crossing)).collect();
    println!("SWITCH crossings (kind 111) sent, (count, bytes) per node: {crossings:?}");
    println!("SWITCH bytes sent per node per epoch after the switch: {bytes:?}");

    // A node first started after the switch.
    let invite = crate::invite::invitation(run, a, false)?;
    let e = run.node("e", &[&base[..], &["--listen", &format!("{LAN}.15:3333"), "join", &invite]].concat())?;
    restart_with(run, e, &lines)?;
    let at_e = || ids.iter().all(|id| run.present(e, id).is_some_and(|p| p >= 1));
    println!("SWITCH e, started after the switch, counts all four {}", shown(until(at_e)));
    all.push(e);
    for i in [a, e] {
        run.nano(None, &run.home(i), &["status"])?;
    }
    let same: Vec<bool> = ids.iter().zip(&all).map(|(id, &i)| run.id(i) == *id).collect();
    println!("SWITCH names unchanged: {same:?}; documents refused logged: {}", all.iter().map(|&i| logged(run, i, "second document")).sum::<usize>());
    Ok(())
}
