//! The board run: a 333 nano zero board (an ESP32-S3 on this machine's USB)
//! joins a lab network of real `333-nano` nodes.
//!
//! The board has no way into the lab's namespaces but its cable: the module
//! `333-mod-esp32` runs in a lab host and carries the connections the board asks
//! for (`bridge`), opening only lab addresses. So the board reaches nothing
//! outside the lab, and the lab nothing outside the machine (`netns::router`).
//!
//! Node `a` holds COUNT identities, so the board watches K = COUNT of them (its
//! default is 300); node `b` is an ordinary peer. The module puts `a`'s network
//! and a new identity into the board (`setup`); the run then waits until both
//! nodes count the board present, and prints what each side says of the other
//! for a few epochs: the nodes' status rows naming the board, and the board's
//! own status lines and log (with its heap and time per epoch), then, once the
//! board watches all it may, its time and traffic in three whole epochs.

use crate::many::{add_identities, watched};
use crate::netns::{self, LAN, open_host};
use crate::run::{Run, pause};
use std::io;
use std::path::Path;
use std::time::{Duration, Instant};

/// Epoch length of the lab network, in seconds: long enough for the board to
/// take the leaves of 300 identities over its cable and check them each epoch.
const EPOCH: u64 = 60;

/// What the nodes pass so that no entry source runs, and nothing is sealed: the
/// board does not seal its connections yet.
const QUIET: [&str; 5] = ["--no-default-sources", "--no-mainline", "--no-nearby", "--encrypt", "off"];

/// The run; `Err` only for a broken lab, not for a failed expectation (printed).
///
/// # Errors
/// When the namespaces or the processes cannot be set up.
pub(crate) fn board_run(bin: &str, module: &str, dir: &Path, count: usize, port: Option<&str>) -> io::Result<()> {
    let mut run = Run::new(bin, dir)?;
    let result = scene(&mut run, module, count, port);
    run.stop();
    result
}

fn scene(run: &mut Run, module: &str, count: usize, port: Option<&str>) -> io::Result<()> {
    netns::router(&run.dir)?;
    open_host("a", 11)?;
    open_host("b", 12)?;
    open_host("z", 20)?;
    let file = run.dir.join("333.txt");
    std::fs::write(&file, b"333")?;
    let epoch = EPOCH.to_string();
    let base = [&["--epoch-seconds", epoch.as_str()][..], &QUIET[..]].concat();
    let a = run.node("a", &[&base[..], &["--listen", &format!("{LAN}.11:3333"), "begin", &file.to_string_lossy()]].concat())?;
    pause(2);
    run.halt(a)?;
    add_identities(&run.home(a), count.saturating_sub(1))?;
    run.resume(a, &[])?;
    let t = Instant::now();
    while watched(run, a) < count && t.elapsed() < Duration::from_secs(1200) {
        pause(5);
    }
    println!("SIGNED {} of {count} identities of a after {:.0} s", watched(run, a), t.elapsed().as_secs_f64());
    let invite = run.nano(None, &run.home(a), &["invite"])?.trim().to_string();
    let b = run.node("b", &[&base[..], &["--listen", &format!("{LAN}.12:3333"), "join", &invite]].concat())?;
    let home = run.home(a).to_string_lossy().into_owned();
    let port: Vec<&str> = port.map(|p| vec!["--port", p]).unwrap_or_default();
    let module = [&[module, "--home", &home][..], &port].concat();
    let made = netns::ns("z", &[&module[..], &["setup"]].concat())?;
    println!("$ z 333-mod-esp32 setup\n{}", made.trim_end());
    let id = made.split_whitespace().find(|w| w.starts_with("333") && w.len() > 40).unwrap_or_default().trim_end_matches('.').to_string();
    pause(3);
    let log = run.dir.join("board.log");
    run.helpers.push(netns::spawn("z", &[&module[..], &["bridge", "--every", &epoch]].concat(), &log)?);
    let seen = run.seen_by_all(&[a, b], &id, 10 * EPOCH);
    println!("BOARD {id} counted present by a and b after {seen:?} s");
    for _ in 0..3 {
        pause(EPOCH);
        rows(run, &[a, b], &id);
    }
    report(run, &[a, b], &id, &log, count)
}

/// After the board joined: wait until it watches all it may, then print three
/// whole epochs of it, its log, and what it says of each node.
fn report(run: &Run, nodes: &[usize; 2], id: &str, log: &Path, count: usize) -> io::Result<()> {
    let [a, b] = *nodes;
    let full = full_watch(log, count);
    println!("BOARD watches all it can after {full:?} s more; three epochs of it:");
    pause(3 * EPOCH + EPOCH / 2);
    rows(run, nodes, id);
    let text = std::fs::read_to_string(log)?;
    for line in text.lines().filter(|l| l.contains("zero: epoch")).rev().take(4).collect::<Vec<_>>().into_iter().rev() {
        println!("  {line}");
    }
    println!("BOARD LOG (last 60 lines of {}):", log.display());
    for line in text.lines().rev().take(60).collect::<Vec<_>>().into_iter().rev() {
        println!("  {line}");
    }
    let (ida, idb) = (run.id(a), run.id(b));
    let knows = |who: &str| text.lines().rev().find(|l| l.contains(&format!("identity {who}"))).unwrap_or("(none)").to_string();
    println!("BOARD SEES a: {}\nBOARD SEES b: {}", knows(&ida), knows(&idb));
    Ok(())
}

/// Seconds until the board's status says it watches `count` identities or as
/// many as it may, so that its time per epoch is measured on a whole watch.
fn full_watch(log: &Path, count: usize) -> Option<u64> {
    let t = Instant::now();
    while t.elapsed() < Duration::from_secs(30 * EPOCH) {
        let text = std::fs::read_to_string(log).unwrap_or_default();
        let last = text.lines().rev().find_map(|l| l.split_once("status watched ").map(|(_, w)| w.to_string())).unwrap_or_default();
        let mut n = last.split(" of ").map(|w| w.trim().parse::<usize>().unwrap_or(0));
        if let (Some(have), Some(most)) = (n.next(), n.next())
            && have > 0
            && have >= count.min(most)
        {
            return Some(t.elapsed().as_secs());
        }
        pause(10);
    }
    None
}

/// The status row each node shows for the board.
fn rows(run: &Run, nodes: &[usize], id: &str) {
    for &n in nodes {
        let table = netns::sh(&[&run.bin, "--home", &run.home(n).to_string_lossy(), "status"]).unwrap_or_default();
        let row = table.lines().find(|l| l.starts_with(id)).unwrap_or("(no row)");
        let now = table.lines().next().unwrap_or_default();
        println!("NODE {} [{now}] {row}", run.name(n));
    }
}
