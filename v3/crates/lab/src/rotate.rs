//! The leaked-key run (`n333-lab rotate BIN DIR`): watchers `a`, `b`, `c`, the
//! owner `o` and a thief `t` running a copy of `o`'s home on another host. With
//! the owner stopped, the thief alone keeps `o` counted (the leak). The owner
//! types its backup into `333-nano rotate` and starts again: the run times how
//! long until every watcher holds the rotation, shows the owner's new chain
//! counted, then the thief alone no longer counted. Last `333-nano retire`:
//! the identity leaves every watcher's table. It reports the bytes of rotation
//! records each node received and how many each keeps.
//!
//! `n333-lab rotate BIN DIR OLD`: `a` and `o` are made by the release before
//! bridges (`OLD`), so `o`'s document is of version 1, and all then run `BIN`.
//! `rotate` moves `o` to a new name its backup's recovery key signs for
//! (spec/stable.md 12.4): the watchers follow the old name to it, and the
//! thief, which runs the old name, falls quiet.

use crate::netns::{self, LAN, link_bytes, open_host};
use crate::run::{Run, pause};
use crate::scene::NO_DEFAULTS;
use n333_wire::Kind;
use std::io;
use std::path::Path;
use std::time::{Duration, Instant};

/// Epoch length of the lab network, in seconds.
const EPOCH: u64 = 20;

/// The longest a step waits, in seconds.
const LIMIT: u64 = 300;

/// The run; `Err` only for a broken lab or a step that never happened.
///
/// # Errors
/// When the namespaces or the processes cannot be set up.
pub(crate) fn rotate_run(bin: &str, dir: &Path, old: Option<&str>) -> io::Result<()> {
    let mut run = Run::new(old.unwrap_or(bin), dir)?;
    let result = scene(&mut run, bin);
    run.stop();
    result
}

/// Copies directory `from` to `to` (a thief's copy of a home), leaving out
/// what belongs to the running process.
pub(crate) fn copy_home(from: &Path, to: &Path) -> io::Result<()> {
    std::fs::create_dir_all(to)?;
    for e in std::fs::read_dir(from)?.flatten() {
        let name = e.file_name();
        if name == "control.sock" || name == "log" {
            continue;
        }
        if e.file_type()?.is_dir() {
            copy_home(&e.path(), &to.join(&name))?;
        } else {
            std::fs::copy(e.path(), to.join(&name))?;
        }
    }
    Ok(())
}

/// Records that move or retire an identity (recoveries, kind 110, and the
/// moves of a document of version 1, kind 111; inside Items and Found frames)
/// node `i` logged sending: how many and their bytes.
fn rotations_sent(run: &Run, i: usize) -> (u64, u64) {
    let log = std::fs::read_to_string(run.home(i).join("log")).unwrap_or_default();
    let keys = [Kind::Recovery, Kind::Crossing].map(|k| format!("r{}=", k.number()));
    log.lines()
        .filter(|l| l.contains("wire sent:"))
        .flat_map(|l| {
            l.split_whitespace().filter_map(|w| keys.iter().find_map(|k| w.strip_prefix(k.as_str()))).filter_map(|r| r.split_once('/')).collect::<Vec<_>>()
        })
        .fold((0, 0), |(n, b), (c, s)| (n + c.parse::<u64>().unwrap_or(0), b + s.parse::<u64>().unwrap_or(0)))
}

impl Run {
    /// The PRESENT count of `id` at each of `watchers`.
    fn presents(&self, watchers: &[usize], id: &str) -> Vec<u32> {
        watchers.iter().map(|&w| self.present(w, id).unwrap_or(0)).collect()
    }

    /// Seconds until `check` holds at every one of `watchers`.
    fn until_all(&self, watchers: &[usize], check: impl Fn(usize) -> bool) -> Option<f64> {
        let t = Instant::now();
        while t.elapsed() < Duration::from_secs(LIMIT) {
            if watchers.iter().all(|&w| check(w)) {
                return Some(t.elapsed().as_secs_f64());
            }
            std::thread::sleep(Duration::from_millis(500));
        }
        None
    }

    /// How the PRESENT counts of `id` at `watchers` grow over `epochs` epochs.
    fn counted_over(&self, watchers: &[usize], id: &str, epochs: u64, what: &str) -> Vec<u32> {
        let before = self.presents(watchers, id);
        pause(EPOCH * epochs);
        let after = self.presents(watchers, id);
        let grown: Vec<u32> = after.iter().zip(&before).map(|(a, b)| a.saturating_sub(*b)).collect();
        println!("ROTATE {what}: PRESENT grew by {grown:?} at a, b, c over {epochs} epochs");
        grown
    }

    /// The size of the rotation log of each of `watchers`.
    fn kept(&self, watchers: &[usize]) -> Vec<u64> {
        watchers.iter().map(|&w| std::fs::metadata(self.home(w).join("journal").join("rotation.log")).map_or(0, |m| m.len())).collect()
    }
}

fn shown(t: Option<f64>) -> String {
    t.map_or_else(|| format!("not within {LIMIT} s"), |s| format!("{s:.1} s"))
}

/// The network: `a` begins, `b`, `c` and `o` join by `a`'s invitation; when
/// the run started on another release than `bin`, `a` and `o` are made by it
/// and every node then runs `bin`.
fn network(run: &mut Run, bin: &str) -> io::Result<(Vec<usize>, usize)> {
    netns::router(&run.dir)?;
    netns::names(&run.dir, &[])?;
    for (name, last) in [("a", 11), ("b", 12), ("c", 13), ("o", 14), ("t", 15)] {
        open_host(name, last)?;
    }
    let file = run.dir.join("333.txt");
    std::fs::write(&file, b"333")?;
    let epoch = EPOCH.to_string();
    let base = ["--epoch-seconds", &epoch, NO_DEFAULTS, "--no-nearby"];
    let a = run.node("a", &[&base[..], &["--listen", &format!("{LAN}.11:3333"), "begin", &file.to_string_lossy()]].concat())?;
    let invite = crate::invite::invitation(run, a, false)?;
    let o = run.node("o", &[&base[..], &["--listen", &format!("{LAN}.14:3333"), "join", &invite]].concat())?;
    if run.bin != bin {
        let _ = run.seen_by_all(&[a], &run.id(o), LIMIT);
        for i in [a, o] {
            run.halt(i)?;
        }
        run.bin = bin.to_string();
        for i in [a, o] {
            run.resume(i, &[])?;
        }
    }
    let mut watchers = vec![a];
    for (name, last) in [("b", 12), ("c", 13)] {
        watchers.push(run.node(name, &[&base[..], &["--listen", &format!("{LAN}.{last}:3333"), "join", &invite]].concat())?);
    }
    Ok((watchers, o))
}

/// Rotation records sent by every node but `skip` so far (`skip`'s log starts
/// again each time it starts).
fn sent_except(run: &Run, skip: usize) -> (u64, u64) {
    (0..run.nodes.len()).filter(|i| *i != skip).map(|i| rotations_sent(run, i)).fold((0, 0), |(n, b), (c, s)| (n + c, b + s))
}

/// Frames and bytes from `before` (of the others) to now, with all `o` logged
/// since it last started.
fn phase(run: &Run, o: usize, before: (u64, u64)) -> (u64, u64) {
    let (now, own) = (sent_except(run, o), rotations_sent(run, o));
    (now.0.saturating_sub(before.0) + own.0, now.1.saturating_sub(before.1) + own.1)
}

fn scene(run: &mut Run, bin: &str) -> io::Result<()> {
    let (w, o) = network(run, bin)?;
    let id = run.id(o);
    println!("ROTATE owner counted by a, b, c after {}", shown(run.seen_by_all(&w, &id, LIMIT)));
    pause(EPOCH);

    // The leak: the thief starts a copy of the owner's home; the owner stops.
    run.halt(o)?;
    let thief = run.dir.join("t");
    copy_home(&run.home(o), &thief)?;
    // The thief's host has its own address.
    let settings = std::fs::read_to_string(thief.join("settings"))?;
    std::fs::write(thief.join("settings"), settings.replace(&format!("{LAN}.14:"), &format!("{LAN}.15:")))?;
    let t = run.adopt("t", &id)?;
    run.counted_over(&w, &id, 3, "thief alone, before the rotation");
    let backup = run.nodes.get(o).map(|n| n.backup.clone()).unwrap_or_default();
    let now = rotation(run, &w, (o, t), &id, &backup)?;
    retirement(run, &w, (o, t), &now, &backup)?;
    for i in [w.first().copied().unwrap_or(0), o, t] {
        run.nano(None, &run.home(i), &["status"])?;
    }
    Ok(())
}

/// The owner (stopped) rotates with the backup and starts again; then the
/// owner stops and the thief runs alone. Returns the name the owner runs now
/// (a new one for a document of version 1).
fn rotation(run: &mut Run, w: &[usize], (o, t): (usize, usize), id: &str, backup: &str) -> io::Result<String> {
    let before = sent_except(run, o);
    let rx: Vec<u64> = w.iter().map(|&i| link_bytes(run.name(i)).1).collect();
    run.nano_input("o", &run.home(o), &["rotate"], &format!("{backup}\n"))?;
    let started = Instant::now();
    run.resume(o, &[])?;
    let now = crate::nodes::rows_local(run, o).into_iter().next().unwrap_or_else(|| id.to_string());
    let rotated = |i: usize| match now == id {
        true => run.row(i, id).is_some_and(|r| r.contains("new key since epoch")),
        false => crate::switch::followed(run, i, id) == now,
    };
    if now != id {
        println!("ROTATE the owner moved to a new name {} (was {})", &now[..12.min(now.len())], &id[..12.min(id.len())]);
    }
    println!("ROTATE every watcher holds the rotation {} after the owner started again", shown(run.until_all(w, rotated)));
    println!("ROTATE the thief's node holds it {}", shown(run.until_all(&[t], rotated)));
    run.counted_over(w, &now, 2, "owner's new key");
    run.halt(o)?;
    let grown = run.counted_over(w, id, 3, "thief alone, after the rotation");
    // The old name left the watchers' tables after a move to a new name.
    let gone = now != id && w.iter().all(|&i| run.row(i, id).is_none());
    println!("ROTATE thief counted after the rotation: {}", if grown.iter().all(|g| *g == 0) || gone { "no" } else { "YES" });
    let (frames, bytes) = phase(run, o, before);
    let rx: Vec<u64> = w.iter().zip(&rx).map(|(&i, b)| link_bytes(run.name(i)).1.saturating_sub(*b)).collect();
    println!(
        "ROTATE rotation: {frames} records (kind 110, 111), {bytes} bytes sent in all, {:.0} per receiving node (a, b, c, t) over {:.0} s; the watchers' links received {rx:?} bytes of everything meanwhile",
        bytes as f64 / 4.0,
        started.elapsed().as_secs_f64()
    );
    println!("ROTATE rotation.log bytes at a, b, c: {:?}", run.kept(w));
    Ok(now)
}

/// The owner's running node retires the identity.
fn retirement(run: &mut Run, w: &[usize], (o, t): (usize, usize), id: &str, backup: &str) -> io::Result<()> {
    run.resume(o, &[])?;
    pause(EPOCH);
    let before = sent_except(run, o);
    let typed = Instant::now();
    run.nano_input("o", &run.home(o), &["retire"], &format!("{backup}\n"))?;
    // `retire` stops the node, writes the record and starts it again.
    println!("ROTATE retire took {:.1} s (stop, sign, start)", typed.elapsed().as_secs_f64());
    println!("ROTATE the identity left every watcher's table {} after retire", shown(run.until_all(w, |i| run.row(i, id).is_none())));
    println!("ROTATE ... and the thief's table {}", shown(run.until_all(&[t], |i| run.row(i, id).is_none())));
    pause(EPOCH * 2);
    let (frames, bytes) = phase(run, o, before);
    println!("ROTATE retirement: {frames} records (kind 110, 111), {bytes} bytes sent in all, {:.0} per receiving node", bytes as f64 / 4.0);
    println!("ROTATE rotation.log bytes at a, b, c: {:?}", run.kept(w));
    Ok(())
}
