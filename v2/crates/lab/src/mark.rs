//! Marks of names with more 3s (`n333-lab mark BIN DIR`, spec/stable.md 4.4):
//! `a` begins with a name whose hash starts with six 3s (`--threes 6`), `b`
//! joins with a plain one, and `b`'s status shows `a` with its mark. Then the
//! release names a switch: `a` searches ahead, on half a thread, for the name
//! its crossing will make, `b` (no mark) searches nothing; at the switch `a`
//! crosses to the name it found ahead, its step kept, and `b` shows that name
//! with its mark. Two nodes, the fewest the scene needs.
//!
//! With `N333_LAB_LOOK` naming a program, the scene runs it inside the lab at
//! each stage with the stage's name and the homes of `b` and `a`, so a window
//! on those homes can be pictured while the nodes run.

use crate::netns::{self, LAN, open_host};
use crate::run::{Run, pause};
use crate::scene::NO_DEFAULTS;
use crate::switch::{EPOCH, epoch_now, now_id, shown, until};
use n333_wire::{Identity, MARK_STEP};
use std::io;
use std::path::Path;

/// The 3s `a`'s name starts with.
const THREES: &str = "6";

/// Epochs from naming the switch to the switch: time for both nodes to start
/// again and for `a`'s search.
const AHEAD: u64 = 8;

/// The run; `Err` only for a broken lab or a step that never happened.
///
/// # Errors
/// When the namespaces or the processes cannot be set up.
pub(crate) fn mark_run(bin: &str, dir: &Path) -> io::Result<()> {
    let mut run = Run::new(bin, dir)?;
    let result = scene(&mut run);
    run.stop();
    result
}

/// The 3s the hash of the name `text` starts with.
fn threes(text: &str) -> u8 {
    Identity::parse(text).map_or(0, |i| i.threes())
}

/// The mark node `at`'s status table shows for `id` ("6 threes"), if any.
fn mark_at(run: &Run, at: usize, id: &str) -> Option<String> {
    let row = run.row(at, id)?;
    row.split(", ").find_map(|p| p.trim().strip_suffix(" threes")?.rsplit(' ').next().map(|n| format!("{n} threes")))
}

/// The name node `i`'s status says it found ahead of the switch, once ready.
fn found_ahead(run: &Run, i: usize) -> Option<String> {
    let status = netns::sh(&[&run.bin, "--home", &run.home(i).to_string_lossy(), "status"]).ok()?;
    status.lines().find_map(|l| l.split(" goes on as ").nth(1)).and_then(|r| r.split(' ').next()).map(str::to_string)
}

/// Runs the picture program, when one is named, for `stage`.
fn look(run: &Run, stage: &str, b: usize, a: usize) {
    let Ok(program) = std::env::var("N333_LAB_LOOK") else { return };
    let (hb, ha) = (run.home(b), run.home(a));
    match netns::sh(&[&program, stage, &hb.to_string_lossy(), &ha.to_string_lossy()]) {
        Ok(out) => println!("MARK pictures of {stage}: {}", out.trim()),
        Err(e) => println!("MARK pictures of {stage} failed: {e}"),
    }
}

fn scene(run: &mut Run) -> io::Result<()> {
    let epoch = EPOCH.to_string();
    let base = ["--epoch-seconds", epoch.as_str(), NO_DEFAULTS, "--no-nearby"];
    netns::router(&run.dir)?;
    netns::names(&run.dir, &[])?;
    for (name, last) in [("a", 11), ("b", 12)] {
        open_host(name, last)?;
    }
    let file = run.dir.join("333.txt");
    std::fs::write(&file, b"333")?;
    let a = run.node("a", &[&base[..], &["--threes", THREES, "--listen", &format!("{LAN}.11:3333"), "begin", &file.to_string_lossy()]].concat())?;
    let invite = crate::invite::invitation(run, a, false)?;
    let b = run.node("b", &[&base[..], &["--listen", &format!("{LAN}.12:3333"), "join", &invite]].concat())?;
    let (ida, idb) = (run.id(a), run.id(b));
    println!("MARK a {ida}: {} threes; b {idb}: {} threes", threes(&ida), threes(&idb));
    let seen = until(|| run.present(b, &ida).is_some_and(|p| p >= 1) && mark_at(run, b, &ida).is_some());
    println!("MARK b counts a and shows its mark ({:?}) {}", mark_at(run, b, &ida), shown(seen));
    run.nano(None, &run.home(b), &["status"])?;
    look(run, "before", b, a);

    let switch = epoch_now() + AHEAD;
    println!("MARK the release names the switch at epoch {switch} (now {})", epoch_now());
    for i in [a, b] {
        run.halt(i)?;
        let settings = run.home(i).join("settings");
        std::fs::write(&settings, format!("{}switch {switch} 2\n", std::fs::read_to_string(&settings)?))?;
        run.resume(i, &[])?;
    }
    let ready = until(|| found_ahead(run, a).is_some());
    let ahead = found_ahead(run, a).unwrap_or_default();
    println!("MARK a found its name after the switch ahead {}: {ahead} ({} threes)", shown(ready), threes(&ahead));
    println!("MARK b searches nothing (no mark): {}", found_ahead(run, b).is_none());
    run.nano(None, &run.home(a), &["status"])?;
    look(run, "ahead", b, a);

    let wait = (switch + 1).saturating_sub(epoch_now()) * EPOCH;
    println!("MARK waiting {wait} s for the switch");
    pause(wait);
    let crossed = until(|| now_id(run, a) != ida);
    let next = now_id(run, a);
    println!("MARK a crossed {} to {next} ({} threes)", shown(crossed), threes(&next));
    println!("MARK the crossing took the name found ahead: {}", next == ahead);
    println!("MARK the step kept: {} -> {}", threes(&ida) / MARK_STEP, threes(&next) / MARK_STEP);
    let shows = until(|| mark_at(run, b, &next).is_some());
    println!("MARK b shows a's new name with its mark ({:?}) {}", mark_at(run, b, &next), shown(shows));
    run.nano(None, &run.home(b), &["status"])?;
    look(run, "after", b, a);
    pause(1);
    Ok(())
}
