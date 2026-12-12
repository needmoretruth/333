//! The switch away from SHA-2 (`n333-lab switch OLD NEW DIR`, spec/stable.md
//! 12): nodes `a`, `b`, `c`, `d` begin on the release before bridges (`OLD`,
//! identity documents of version 1) and are counted. One at a time each is
//! stopped and started again on `NEW` with a switch some epochs ahead; `e`
//! joins on `NEW` with a document of version 2. Each `NEW` node states bridges
//! for its old identity before the switch. At the switch every node crosses
//! its identity to suite 2 (SHA-3 chains, SLH-DSA-SHAKE) with one bridge, and
//! the run shows every identity still counted by every other under the same
//! name, with the bytes and time each step took.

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

/// The PRESENT count of every identity at every other node: `[at][of]`.
fn table(run: &Run, n: usize) -> Vec<Vec<u32>> {
    (0..n).map(|at| (0..n).map(|of| if at == of { 0 } else { run.present(at, &run.id(of)).unwrap_or(0) }).collect()).collect()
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

/// Names the switch far enough ahead that every node is on the new release
/// and has stated its bridges before it, and swaps the nodes to `new` one at a
/// time, an epoch apart. Returns the switch's epoch.
fn swap(run: &mut Run, all: &[usize], new: &str) -> io::Result<u64> {
    let switch = epoch_now() + 8;
    println!("SWITCH the new release names the switch at epoch {switch} (now {})", epoch_now());
    run.bin = new.to_string();
    for &i in all {
        run.halt(i)?;
        let settings = run.home(i).join("settings");
        let text = std::fs::read_to_string(&settings)?;
        std::fs::write(&settings, format!("{text}switch {switch} 2\n"))?;
        run.resume(i, &[])?;
        println!("SWITCH {} runs the new release at epoch {}", run.name(i), epoch_now());
        pause(EPOCH);
    }
    Ok(switch)
}

fn scene(run: &mut Run, new: &str) -> io::Result<()> {
    let epoch = EPOCH.to_string();
    let base = ["--epoch-seconds", epoch.as_str(), NO_DEFAULTS, "--no-nearby"];
    let mut all = network(run, &base)?;
    let first = *all.first().ok_or_else(|| io::Error::other("no nodes"))?;
    let ids: Vec<String> = all.iter().map(|&i| run.id(i)).collect();
    let counted = || (0..4).all(|at| ids.iter().enumerate().all(|(of, id)| at == of || run.present(at, id).is_some_and(|p| p >= 1)));
    println!("SWITCH old release: every node counts every other after {}", shown(until(counted)));
    println!("SWITCH bytes sent per node per epoch on the old release: {:?}", per_epoch(run, &all, 3));
    let before = table(run, 4);
    println!("SWITCH PRESENT on the old release [at][of]: {before:?}");

    let switch = swap(run, &all, new)?;
    let invite = crate::invite::invitation(run, first, false)?;
    let e = run.node("e", &[&base[..], &["--listen", &format!("{LAN}.15:3333"), "join", &invite]].concat())?;
    std::fs::write(run.home(e).join("settings"), format!("{}switch {switch} 2\n", std::fs::read_to_string(run.home(e).join("settings"))?))?;
    run.halt(e)?;
    run.resume(e, &[])?;
    all.push(e);
    let held = |i: usize| (0..5).filter(|&j| j != i).all(|j| run.row(i, &run.id(j)).is_some());
    println!("SWITCH every node holds the other four {}", shown(until(|| all.iter().all(|&i| held(i)))));
    let bridges: Vec<(u64, u64)> = all.iter().map(|&i| sent(run, i, Kind::Bridge)).collect();
    println!("SWITCH bridge records (kind 110) sent before the switch, (count, bytes) per node: {bridges:?}");

    let wait = (switch + 1).saturating_sub(epoch_now()) * EPOCH;
    println!("SWITCH waiting {wait} s for the switch");
    pause(wait);
    let crossed = || all.iter().all(|&i| logged(run, i, "crossed to suite 2") >= 1);
    println!("SWITCH every node crossed its own identity {} after the switch began", shown(until(crossed)));
    let after_switch = table(run, 5);
    let bytes = per_epoch(run, &all, 4);
    let after = table(run, 5);
    println!("SWITCH PRESENT at the switch [at][of]: {after_switch:?}");
    println!("SWITCH PRESENT four epochs later [at][of]: {after:?}");
    let grew = after.iter().zip(&after_switch).enumerate().all(|(at, (now, then))| now.iter().zip(then).enumerate().all(|(of, (n, t))| at == of || n > t));
    println!("SWITCH every identity still counted by every other under its name: {}", if grew { "yes" } else { "NO" });
    let crossings: Vec<(u64, u64)> = all.iter().map(|&i| sent(run, i, Kind::Crossing)).collect();
    println!("SWITCH crossings (kind 111) sent, (count, bytes) per node: {crossings:?}");
    println!("SWITCH bytes sent per node per epoch after the switch (four epochs, e included): {bytes:?}");
    for i in [first, e] {
        run.nano(None, &run.home(i), &["status"])?;
    }
    let same: Vec<bool> = ids.iter().zip(&all).map(|(id, &i)| run.id(i) == *id).collect();
    println!("SWITCH names unchanged: {same:?}; impostor refusals logged: {}", all.iter().map(|&i| logged(run, i, "second document")).sum::<usize>());
    Ok(())
}
