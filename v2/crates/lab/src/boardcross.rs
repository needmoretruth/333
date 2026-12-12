//! The board's crossing run: a 333 nano zero board on this machine's USB
//! crosses to the next suite with the lab network (spec/stable.md 12.4).
//!
//! Nodes `a` and `b` run a build that names a switch a few epochs ahead. The
//! module sets the board up as it does any (`setup`); since the node names a
//! switch, the computer makes the board's new document and crossing then and
//! puts them in with the new name's chain and address records, and the board
//! starts again under the switch. The run waits until both nodes count the
//! board, then past the switch, and prints when both count it under its new
//! name, whether its old name is let go, and the board's own lines about it.
//! The board signs nothing at the switch: it takes what its computer made.

use crate::board::{rows, tail};
use crate::netns::{self, LAN, open_host};
use crate::run::{Run, pause};
use std::io;
use std::path::Path;
use std::time::{SystemTime, UNIX_EPOCH};

/// Epoch length of the lab network, in seconds, as the board run's.
const EPOCH: u64 = 60;

/// Epochs from the start to the switch: the board is set up and counted in them.
const LEAD: u64 = 5;

/// What the nodes pass so that no entry source runs.
const QUIET: [&str; 3] = ["--no-default-sources", "--no-mainline", "--no-nearby"];

fn epoch_now() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_secs()) / EPOCH
}

/// The run; `Err` only for a broken lab, not for a failed expectation (printed).
///
/// # Errors
/// When the namespaces or the processes cannot be set up.
pub(crate) fn board_cross_run(bin: &str, module: &str, dir: &Path, port: Option<&str>) -> io::Result<()> {
    let mut run = Run::new(bin, dir)?;
    let result = scene(&mut run, module, port);
    run.stop();
    result
}

/// The name after "goes on as" in the module's words.
fn goes_on_as(said: &str) -> Option<String> {
    said.lines().find_map(|l| l.split_once("goes on as ")).and_then(|(_, rest)| rest.split_whitespace().next()).map(str::to_string)
}

fn scene(run: &mut Run, module: &str, port: Option<&str>) -> io::Result<()> {
    netns::router(&run.dir)?;
    for (name, last) in [("a", 11), ("b", 12), ("z", 20)] {
        open_host(name, last)?;
    }
    let file = run.dir.join("333.txt");
    std::fs::write(&file, b"333")?;
    let switch = epoch_now() + LEAD;
    // The release names the switch from the start, on both nodes.
    for name in ["a", "b"] {
        std::fs::create_dir_all(run.dir.join(name))?;
        std::fs::write(run.dir.join(name).join("settings"), format!("switch {switch} 2\n"))?;
    }
    let epoch = EPOCH.to_string();
    let base = [&["--epoch-seconds", epoch.as_str()][..], &QUIET[..]].concat();
    let a = run.node("a", &[&base[..], &["--listen", &format!("{LAN}.11:3333"), "begin", &file.to_string_lossy()]].concat())?;
    let invite = run.nano(None, &run.home(a), &["invite"])?.trim().to_string();
    let b = run.node("b", &[&base[..], &["--listen", &format!("{LAN}.12:3333"), "join", &invite]].concat())?;
    let home = run.home(a).to_string_lossy().into_owned();
    let port_args: Vec<&str> = port.map(|p| vec!["--port", p]).unwrap_or_default();
    let module = [&[module, "--home", &home][..], &port_args].concat();
    let made = netns::ns("z", &[&module[..], &["setup", "--watch", "8", "--via", "cable"]].concat())?;
    println!("$ z 333-mod-esp32 setup --via cable\n{}", made.trim_end());
    let id = made.split_whitespace().find(|w| w.starts_with("333") && w.len() > 40).unwrap_or_default().trim_end_matches('.').to_string();
    let Some(new) = goes_on_as(&made) else {
        println!("BOARD-CROSS the module made no crossing for the board");
        return Ok(());
    };
    pause(3);
    let log = run.dir.join("board.log");
    run.helpers.push(netns::spawn("z", &[&module[..], &["bridge", "--every", &epoch]].concat(), &log)?);
    println!("BOARD-CROSS {id} counted by a and b after {:?} s; the switch at epoch {switch}", run.seen_by_all(&[a, b], &id, (LEAD - 1) * EPOCH));
    rows(run, &[a, b], &id);
    pause((switch + 1).saturating_sub(epoch_now()) * EPOCH);
    let seen = run.seen_by_all(&[a, b], &new, 3 * EPOCH);
    println!("BOARD-CROSS under its new name {new}, counted by a and b {seen:?} s into the epoch after the switch");
    pause(EPOCH);
    rows(run, &[a, b], &new);
    let gone = [a, b].iter().all(|&n| run.present(n, &id).is_none());
    println!("BOARD-CROSS the old name let go by a and b: {gone}");
    let text = std::fs::read_to_string(&log)?;
    for line in text.lines().filter(|l| l.contains("crossed to") || l.contains("crossing")) {
        println!("  {line}");
    }
    tail(&log, 30)?;
    again(run, &module, port, &[a, b], &new)
}

/// The board starts again by its reset line: it comes up under the new name
/// it kept in its settings, and both nodes count it once more under that name.
fn again(run: &mut Run, module: &[&str], port: Option<&str>, nodes: &[usize], new: &str) -> io::Result<()> {
    if let Some(mut bridge) = run.helpers.pop() {
        let _ = bridge.kill();
        let _ = bridge.wait();
    }
    let dev = match port {
        Some(p) => p.to_string(),
        None => std::fs::read_dir("/dev/serial/by-id")?
            .filter_map(|e| Some(e.ok()?.path().to_string_lossy().into_owned()))
            .find(|p| p.contains("Espressif"))
            .ok_or(io::ErrorKind::NotFound)?,
    };
    let before: Vec<u32> = nodes.iter().map(|&n| run.present(n, new).unwrap_or(0)).collect();
    let reset = std::process::Command::new("espflash").args(["reset", "--port", &dev]).output()?;
    println!("BOARD-CROSS reset by the reset line: {}", reset.status.success());
    let log = run.dir.join("board-again.log");
    run.helpers.push(netns::spawn("z", &[module, &["bridge", "--every", &EPOCH.to_string()]].concat(), &log)?);
    let t = std::time::Instant::now();
    let mut counted = false;
    while !counted && t.elapsed().as_secs() < 2 * EPOCH + 10 {
        pause(2);
        counted = nodes.iter().zip(&before).all(|(&n, &b)| run.present(n, new).is_some_and(|p| p > b));
    }
    let text = std::fs::read_to_string(&log)?;
    let started = text.lines().find(|l| l.contains("zero: node ")).unwrap_or("(no start line)");
    println!("BOARD-CROSS after the reset: {started}");
    println!("BOARD-CROSS counted again under {new} after the reset: {counted} ({:.1} s)", t.elapsed().as_secs_f64());
    Ok(())
}
