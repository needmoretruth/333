//! The switch away from SHA-2 (`n333-lab switch OLD NEW DIR`, spec/stable.md
//! 12): nodes `a`, `b`, `c` begin on the release before bridges (`OLD`,
//! identity documents of version 1) and are counted. Then `NEW`, which names
//! the switch, reaches them one by one: each moves its document of version 1
//! to one with bridges under a new name, and the others move what they held.
//! At the switch every node crosses its identity to suite 2 (SHA-3 chains,
//! SLH-DSA-SHAKE) with all its bridges under a new name again, and every
//! identity stays counted by every other; `e`, first started after the
//! switch, knows the new names only and counts all three. The run prints the
//! bytes and time each step took, and the longest each node's loop was held:
//! the crossings are made ahead and every record signed on a thread of their
//! own, at the chain height the network runs (20), so no loop stops at the
//! switch, nor when `c` moves to another address after it. Three nodes are as
//! many as it takes: one still on the old release while the others move.

use crate::netns::{self, LAN, link_bytes, open_host};
use crate::run::{Run, pause};
use crate::scene::NO_DEFAULTS;
use n333_wire::Kind;
use std::io;
use std::path::Path;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

/// Epoch length of the lab network, in seconds.
pub(crate) const EPOCH: u64 = 20;

/// The longest a step waits, in seconds.
const LIMIT: u64 = 300;

/// The hosts: name and last address byte.
const HOSTS: [(&str, u8); 4] = [("a", 11), ("b", 12), ("c", 13), ("e", 15)];

/// The last address byte the last node moves to after the switch.
const MOVED: u8 = 16;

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

/// Seconds since 1970 now.
fn unix_now() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_secs())
}

/// Pauses until epoch `e` of the lab network began, and a second more, so
/// every node logged the epoch before.
pub(crate) fn pause_until(e: u64) {
    pause((e * EPOCH + 1).saturating_sub(unix_now()));
}

/// The epoch of the lab network now.
pub(crate) fn epoch_now() -> u64 {
    unix_now() / EPOCH
}

/// The PRESENT count each of `nodes` shows for each of `ids` (the nodes'
/// names, in their order): `[at][of]`.
fn table(run: &Run, nodes: &[usize], ids: &[String]) -> Vec<Vec<u32>> {
    nodes
        .iter()
        .enumerate()
        .map(|(at, &n)| ids.iter().enumerate().map(|(of, id)| if at == of { 0 } else { run.present(n, id).unwrap_or(0) }).collect())
        .collect()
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
pub(crate) fn logged(run: &Run, i: usize, what: &str) -> usize {
    std::fs::read_to_string(run.home(i).join("log")).unwrap_or_default().lines().filter(|l| l.contains(what)).count()
}

/// `a` begins on the old release, `b` and `c` join by its invitation.
pub(crate) fn network(run: &mut Run, base: &[&str]) -> io::Result<Vec<usize>> {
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
    for (name, last) in [("b", 12), ("c", 13)] {
        all.push(run.node(name, &[base, &["--listen", &format!("{LAN}.{last}:3333"), "join", &invite]].concat())?);
    }
    Ok(all)
}

/// Seconds until `check` holds, if within [`LIMIT`].
pub(crate) fn until(check: impl Fn() -> bool) -> Option<f64> {
    let t = Instant::now();
    while t.elapsed() < Duration::from_secs(LIMIT) {
        if check() {
            return Some(t.elapsed().as_secs_f64());
        }
        pause(1);
    }
    None
}

pub(crate) fn shown(t: Option<f64>) -> String {
    t.map_or_else(|| format!("not within {LIMIT} s"), |s| format!("{s:.1} s"))
}

/// The name node `i` runs on now: its first name followed through the
/// crossings its log shows (each node logs its own crossing as it takes it).
pub(crate) fn now_id(run: &Run, i: usize) -> String {
    followed(run, i, &run.id(i))
}

/// The name `id`, run by node `i`, goes by now: followed through the moves and
/// crossings node `i` logged since it last started.
pub(crate) fn followed(run: &Run, i: usize, id: &str) -> String {
    let log = std::fs::read_to_string(run.home(i).join("log")).unwrap_or_default();
    let mut id = id.to_string();
    // One move before the switch and one crossing at it.
    for _ in 0..4 {
        let from = format!("{id} crossed to suite ");
        let Some(next) = log.lines().find_map(|l| l.split_once(&from).and_then(|(_, rest)| rest.split_once(" as ")).map(|(_, to)| to.trim().to_string()))
        else {
            break;
        };
        id = next;
    }
    id
}

/// The names `nodes` run on now.
pub(crate) fn now_ids(run: &Run, nodes: &[usize]) -> Vec<String> {
    nodes.iter().map(|&i| now_id(run, i)).collect()
}

/// Names the switch far enough ahead and starts `NEW` on each node, an epoch
/// apart, the switch in its settings (as the release carries it). Returns the
/// switch's epoch, the settings line and the unix second each node started
/// on `NEW`.
fn swap(run: &mut Run, all: &[usize], new: &str) -> io::Result<(u64, String, Vec<u64>)> {
    let switch = epoch_now() + 14;
    println!("SWITCH the new release names the switch at epoch {switch} (now {})", epoch_now());
    for &i in all {
        run.halt(i)?;
    }
    run.bin = new.to_string();
    let lines = format!("switch {switch} 2\n");
    let mut since = Vec::new();
    for &i in all {
        let settings = run.home(i).join("settings");
        std::fs::write(&settings, format!("{}{lines}", std::fs::read_to_string(&settings)?))?;
        since.push(SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_secs()));
        run.resume(i, &[])?;
        println!("SWITCH {} runs the new release at epoch {}", run.name(i), epoch_now());
        pause(EPOCH);
    }
    Ok((switch, lines, since))
}

/// Whether each of `nodes` counts every identity of `ids` but its own.
pub(crate) fn counted(run: &Run, ids: &[String], nodes: &[usize]) -> bool {
    nodes.iter().enumerate().all(|(at, &n)| ids.iter().enumerate().all(|(of, id)| at == of || run.present(n, id).is_some_and(|p| p >= 1)))
}

/// Whether no node of `nodes` lists any of `ids`.
pub(crate) fn forgotten(run: &Run, ids: &[String], nodes: &[usize]) -> bool {
    nodes.iter().all(|&n| ids.iter().all(|id| run.present(n, id).is_none()))
}

fn scene(run: &mut Run, new: &str) -> io::Result<()> {
    let epoch = EPOCH.to_string();
    let base = ["--epoch-seconds", epoch.as_str(), NO_DEFAULTS, "--no-nearby"];
    let all = network(run, &base)?;
    let first: Vec<String> = all.iter().map(|&i| run.id(i)).collect();
    println!("SWITCH old release: every node counts every other after {}", shown(until(|| counted(run, &first, &all))));
    println!("SWITCH bytes sent per node per epoch on the old release: {:?}", per_epoch(run, &all, 3));
    let old = table(run, &all, &first);
    println!("SWITCH PRESENT on the old release [at][of]: {old:?}");

    let (switch, lines, since) = swap(run, &all, new)?;
    let moved = || now_ids(run, &all).iter().zip(&first).all(|(n, f)| n != f);
    println!("SWITCH every node moved its document of version 1 under a new name {} after the last one started", shown(until(moved)));
    let ids = now_ids(run, &all);
    println!("SWITCH names before the switch: {:?}", first.iter().zip(&ids).map(|(f, n)| format!("{} -> {}", short(f), short(n))).collect::<Vec<_>>());
    println!("SWITCH new release: every node counts every other under the new names after {}", shown(until(|| counted(run, &ids, &all))));
    println!("SWITCH the first names let go everywhere {}", shown(until(|| forgotten(run, &first, &all))));
    println!("SWITCH bytes sent per node per epoch on the new release before the switch: {:?}", per_epoch(run, &all, 3));
    let before = table(run, &all, &ids);
    println!("SWITCH PRESENT before the switch [at][of]: {before:?}");
    println!("SWITCH attendance carried over the move: {}", grew(&old, &before));

    println!("SWITCH waiting {} s for the switch", (switch * EPOCH).saturating_sub(unix_now()));
    pause_until(switch);
    let at_switch: Vec<u64> = all.iter().map(|&i| sent_all(run, i)).collect();
    pause(EPOCH);
    let crossed = || now_ids(run, &all).iter().zip(&ids).all(|(n, b)| n != b);
    println!("SWITCH every node crossed its own identity {} after the switch began", shown(until(crossed)));
    let next = now_ids(run, &all);
    let settled = until(|| counted(run, &next, &all) && forgotten(run, &ids, &all));
    println!("SWITCH every node moved every crossing {} later", shown(settled));
    let after_switch = table(run, &all, &next);
    // Whole epochs: the crossings go in E and E + 1, and a window that began
    // as they settled took a part of them that changed from run to run.
    pause_until(switch + 2);
    let crossing: Vec<u64> = all.iter().zip(&at_switch).map(|(&i, b)| sent_all(run, i).saturating_sub(*b) / 2).collect();
    let bytes = per_epoch(run, &all, 3);
    let after = table(run, &all, &next);
    println!("SWITCH PRESENT at the switch [at][of]: {after_switch:?}");
    println!("SWITCH PRESENT at E + 5 [at][of]: {after:?}");
    println!("SWITCH attendance carried over the crossing: {}; still growing: {}", grew(&before, &after_switch), grew(&after_switch, &after));
    let crossings: Vec<(u64, u64)> = all.iter().map(|&i| sent(run, i, Kind::Crossing)).collect();
    println!("SWITCH crossings (kind 111) sent, (count, bytes) per node: {crossings:?}");
    println!("SWITCH bytes sent per node per epoch in the crossings' epochs E and E + 1: {crossing:?}");
    println!("SWITCH bytes sent per node per epoch after them, E + 2 to E + 4: {bytes:?}");
    let took: Vec<usize> = all.iter().map(|&i| ids.iter().filter(|id| logged(run, i, &format!("{id} crossed to suite 2")) > 0).count()).collect();
    println!("SWITCH crossings taken in their window, per node, of {}: {took:?}", ids.len());
    readdress(run, &all, &next)?;
    late(run, &base, &all, &[first, ids].concat(), &next, &lines)?;
    holds(run, &all, switch);
    let other = |i: usize, from: u64| logged_since(run, i, from, "not the identity") + logged_since(run, i, from, "goes by its new name");
    let stale: Vec<usize> = all.iter().zip(&since).map(|(&i, &from)| other(i, from)).collect();
    println!("SWITCH dials on the new release that met another name than the one dialled and failed, per node: {stale:?}");
    Ok(())
}

/// Lines of node `i`'s log from unix second `from` on that contain `what`.
fn logged_since(run: &Run, i: usize, from: u64, what: &str) -> usize {
    let log = log_of(run, i);
    let at = |l: &str| l.split_whitespace().next().and_then(|t| t.parse::<u64>().ok()).unwrap_or(0);
    log.lines().filter(|l| at(l) >= from && l.contains(what)).count()
}

/// After the switch the last node moves to another address: it stops, its
/// host takes the address, and it starts again listening there, so its first
/// record in suite 2 states a new address (a signature of five seconds, on
/// its own thread). The others go on counting it at the new address.
fn readdress(run: &mut Run, all: &[usize], next: &[String]) -> io::Result<()> {
    let (Some(&c), Some(id)) = (all.last(), next.last()) else { return Ok(()) };
    let host = run.name(c).to_string();
    let to = format!("{LAN}.{MOVED}:3333");
    netns::ns(&host, &["ip", "addr", "add", &format!("{LAN}.{MOVED}/24"), "dev", &format!("v{host}")])?;
    run.halt(c)?;
    // A start begins the log anew: what it held so far stays beside it.
    std::fs::rename(run.home(c).join("log"), run.home(c).join(BEFORE))?;
    let settings = run.home(c).join("settings");
    let lines: Vec<String> =
        std::fs::read_to_string(&settings)?.lines().map(|l| if l.starts_with("listen ") { format!("listen {to}") } else { l.to_string() }).collect();
    std::fs::write(&settings, lines.join("\n") + "\n")?;
    run.resume(c, &[])?;
    let others: Vec<usize> = all.iter().copied().filter(|&i| i != c).collect();
    let then: Vec<u32> = others.iter().map(|&i| run.present(i, id).unwrap_or(0)).collect();
    let on = || others.iter().zip(&then).all(|(&i, t)| run.present(i, id).is_some_and(|p| p >= t + 2));
    println!("SWITCH {host} moved to {to} after the switch; the others count it two more epochs there after {}", shown(until(on)));
    Ok(())
}

/// The chain height the scene ran at and the longest each node's loop was
/// held, around the switch and in the whole run.
fn holds(run: &Run, all: &[usize], switch: u64) {
    let settings = all.first().and_then(|&a| std::fs::read_to_string(run.home(a).join("settings")).ok()).unwrap_or_default();
    let height = settings.lines().find_map(|l| l.strip_prefix("height ")).unwrap_or("20 (default)").to_string();
    let around: Vec<u64> = all.iter().map(|&i| held(run, i, switch.saturating_sub(2), switch + 2).0).collect();
    let anywhere: Vec<(u64, String)> = all.iter().map(|&i| held(run, i, 0, u64::MAX)).collect();
    println!(
        "SWITCH chain height {height}; the loop held at most, per node, from two epochs before the switch to two after: {around:?} ms; in the whole run, and by what: {anywhere:?} ms"
    );
}

/// The longest node `i`'s loop was held in one input in epochs `from` to
/// `to`, in milliseconds, and what woke it then, from the lines its log has
/// each epoch.
fn held(run: &Run, i: usize, from: u64, to: u64) -> (u64, String) {
    let log = log_of(run, i);
    let each = log.lines().filter_map(|l| l.split_once("loop held at most ")?.1.split_once(" ms in epoch "));
    let numbers = each.filter_map(|(ms, rest)| {
        let (e, by) = rest.split_once(" by ").unwrap_or((rest, ""));
        Some((ms.parse::<u64>().ok()?, e.trim().parse::<u64>().ok()?, by.to_string()))
    });
    numbers.filter(|(_, e, _)| (from..=to).contains(e)).map(|(ms, _, by)| (ms, by)).max().unwrap_or_default()
}

/// Where a node's log from before its move to another address is kept.
const BEFORE: &str = "log.before";

/// Node `i`'s whole log on the new release, from before a move too.
fn log_of(run: &Run, i: usize) -> String {
    let read = |name: &str| std::fs::read_to_string(run.home(i).join(name)).unwrap_or_default();
    read(BEFORE) + &read("log")
}

/// A node first started after the switch: it knows the new names only.
fn late(run: &mut Run, base: &[&str], all: &[usize], old: &[String], next: &[String], lines: &str) -> io::Result<()> {
    let a = *all.first().ok_or_else(|| io::Error::other("no nodes"))?;
    let invite = crate::invite::invitation(run, a, false)?;
    // Its release names the switch from the start, as a release that names
    // one does: its identity is made in the new suite.
    std::fs::create_dir_all(run.dir.join("e"))?;
    std::fs::write(run.dir.join("e").join("settings"), lines)?;
    let e = run.node("e", &[base, &["--listen", &format!("{LAN}.15:3333"), "join", &invite]].concat())?;
    let at_e = || next.iter().all(|id| run.present(e, id).is_some_and(|p| p >= 1));
    println!("SWITCH e, started after the switch, counts all three {}", shown(until(at_e)));
    println!("SWITCH e lists no old name: {}", forgotten(run, old, &[e]));
    for i in [a, e] {
        run.nano(None, &run.home(i), &["status"])?;
    }
    let refused: usize = all.iter().chain([&e]).map(|&i| logged(run, i, "second document")).sum();
    println!("SWITCH names after the switch: {:?}; second documents refused: {refused}", next.iter().map(|n| short(n)).collect::<Vec<_>>());
    Ok(())
}

/// The first characters of a name, for the printout.
pub(crate) fn short(id: &str) -> &str {
    id.get(..12).unwrap_or(id)
}

/// Whether every count in `now` (`[at][of]`, but one's own) is at least the
/// one in `then`: attendance kept.
fn grew(then: &[Vec<u32>], now: &[Vec<u32>]) -> bool {
    now.iter().zip(then).enumerate().all(|(at, (n, t))| n.iter().zip(t).enumerate().all(|(of, (n, t))| at == of || n >= t))
}
