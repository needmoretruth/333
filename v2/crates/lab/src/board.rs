//! The board run: a 333 nano zero board (an ESP32-S3 on this machine's USB)
//! joins a lab network of real `333-nano` nodes.
//!
//! Over the cable (`board`), the module `333-mod-esp32` runs in a lab host and
//! carries the connections the board asks for (`bridge`), opening only lab
//! addresses. Over Wi-Fi (`board-wifi`, [`crate::boardwifi`]) the board dials
//! the lab itself: the lab nodes face this machine's LAN address
//! ([`netns::lan_faces`]) and a door on that address lets the board in
//! ([`crate::door`]); the cable then only powers the board and shows its log.
//! Either way the board reaches nothing outside the lab, and the lab nothing
//! outside the machine (`netns::router`).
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

/// What the nodes pass so that no entry source runs. They seal as `333-nano`
/// does by default, and so does the board.
const QUIET: [&str; 3] = ["--no-default-sources", "--no-mainline", "--no-nearby"];

/// A board run over Wi-Fi: this machine's LAN address, the file naming the
/// Wi-Fi (name, then password), and the lab program for the door's inner half.
pub(crate) struct Wifi<'a> {
    pub lan: &'a str,
    pub file: &'a str,
    pub lab: &'a str,
}

/// The ports the lab nodes face the LAN on (a, b, and b once it moved), and the
/// time's.
pub(crate) const PORTS: [u16; 3] = [3401, 3402, 3403];
pub(crate) const TIME_PORT: u16 = 3123;

/// The run; `Err` only for a broken lab, not for a failed expectation (printed).
///
/// # Errors
/// When the namespaces or the processes cannot be set up.
pub(crate) fn board_run(bin: &str, module: &str, dir: &Path, count: usize, port: Option<&str>, wifi: Option<&Wifi<'_>>) -> io::Result<()> {
    let mut run = Run::new(bin, dir)?;
    let result = scene(&mut run, module, count, port, wifi);
    run.stop();
    result
}

fn scene(run: &mut Run, module: &str, count: usize, port: Option<&str>, wifi: Option<&Wifi<'_>>) -> io::Result<()> {
    netns::router(&run.dir)?;
    open_host("a", 11)?;
    open_host("b", 12)?;
    open_host("z", 20)?;
    let [pa, pb, moved] = PORTS;
    if let Some(w) = wifi {
        netns::lan_faces(w.lan, &[("a", 11, pa), ("b", 12, pb), ("b", 12, moved)], &["a", "b", "z"])?;
    }
    let listen = |last: u8, port: u16| wifi.map_or_else(|| format!("{LAN}.{last}:3333"), |w| format!("{}:{port}", w.lan));
    let file = run.dir.join("333.txt");
    std::fs::write(&file, b"333")?;
    let epoch = EPOCH.to_string();
    let base = [&["--epoch-seconds", epoch.as_str()][..], &QUIET[..]].concat();
    let a = run.node("a", &[&base[..], &["--listen", &listen(11, pa), "begin", &file.to_string_lossy()]].concat())?;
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
    let b = run.node("b", &[&base[..], &["--listen", &listen(12, pb), "join", &invite]].concat())?;
    let home = run.home(a).to_string_lossy().into_owned();
    let port: Vec<&str> = port.map(|p| vec!["--port", p]).unwrap_or_default();
    let module = [&[module, "--home", &home][..], &port].concat();
    let id = set_up(&module, count, wifi.is_some())?;
    pause(3);
    let log = run.dir.join("board.log");
    if let Some(w) = wifi {
        on_wifi(run, &module, w, &log)?;
    } else {
        run.helpers.push(netns::spawn("z", &[&module[..], &["bridge", "--every", &epoch]].concat(), &log)?);
    }
    let seen = run.seen_by_all(&[a, b], &id, 10 * EPOCH);
    println!("BOARD {id} counted present by a and b after {seen:?} s");
    if seen.is_none() {
        return tail(&log, 40).map(drop);
    }
    for _ in 0..3 {
        pause(EPOCH);
        rows(run, &[a, b], &id);
    }
    report(run, &[a, b], &id, &log, count)?;
    if let Some(w) = wifi {
        follow(run, w, [a, b], &id, &log)?;
        reconnect(run, &module, &[a, b], &id)?;
    }
    Ok(())
}

/// Over Wi-Fi: node b moves to another port without a new address record (it
/// signs a where record, `n333_engine` moved.rs). The board, which takes no
/// connections and so is pushed nothing, finds the move only by asking a
/// holder of b's key once b's old address fails, and then dials the new one.
/// Prints what the board's log says from the move on, and when it first
/// connected to b's new address.
fn follow(run: &mut Run, w: &Wifi<'_>, nodes: [usize; 2], id: &str, log: &Path) -> io::Result<()> {
    let [_, old, new] = PORTS;
    let b = nodes[1];
    let (from, to) = (format!("{}:{old}", w.lan), format!("{}:{new}", w.lan));
    run.halt(b)?;
    let home = n333_run_std::Home::new(run.home(b));
    let mut settings = home.settings()?;
    settings.listen = Some(to.clone());
    home.save_settings(&settings)?;
    let start = std::fs::read_to_string(log)?.len();
    run.resume(b, &[])?;
    println!("MOVE b from {from} to {to}");
    let t = Instant::now();
    let mut followed = None;
    while followed.is_none() && t.elapsed() < Duration::from_secs(8 * EPOCH) {
        pause(5);
        let text = std::fs::read_to_string(log).unwrap_or_default();
        followed = text.get(start..).is_some_and(|l| l.contains(&format!("to {to}: sealed"))).then(|| t.elapsed().as_secs());
    }
    let text = std::fs::read_to_string(log)?;
    let after = text.get(start..).unwrap_or_default();
    let wheres = after.lines().filter(|l| l.contains("kind 109") || l.contains("Stored { kind: 109")).count();
    let (to_old, to_new) = (after.matches(&format!("to {from}:")).count(), after.matches(&format!("to {to}:")).count());
    println!(
        "MOVE board connected to b's new address after {followed:?} s; since the move: {to_old} connections to the old address, {to_new} to the new, {wheres} where lines"
    );
    for line in after.lines().filter(|l| l.contains(&from) || l.contains(&to) || l.contains("109") || l.contains("Where")).take(30) {
        println!("  {line}");
    }
    pause(2 * EPOCH);
    rows(run, &nodes, id);
    Ok(())
}

/// Over Wi-Fi: the board leaves its Wi-Fi for a minute (`leave-wifi`); the run
/// shows when it is back, and what the nodes and the board say after.
fn reconnect(run: &mut Run, module: &[&str], nodes: &[usize; 2], id: &str) -> io::Result<()> {
    // The port has one reader: stop the log, ask, and read on into another.
    if let Some(mut log) = run.helpers.pop() {
        let _ = log.kill();
        let _ = log.wait();
    }
    let said = netns::ns("z", &[module, &["leave-wifi"]].concat())?;
    println!(
        "$ z 333-mod-esp32 leave-wifi
{}",
        said.trim_end()
    );
    let after = run.dir.join("board-after.log");
    run.helpers.push(netns::spawn("z", &[module, &["log"]].concat(), &after)?);
    let t = Instant::now();
    let mut back = None;
    while back.is_none() && t.elapsed() < Duration::from_secs(300) {
        pause(5);
        let text = std::fs::read_to_string(&after).unwrap_or_default();
        back = text.contains("joined Wi-Fi").then(|| t.elapsed().as_secs());
    }
    println!("BOARD back on Wi-Fi after {back:?} s (asked to stay away 60 s)");
    pause(2 * EPOCH);
    rows(run, nodes, id);
    let text = std::fs::read_to_string(&after)?;
    let sealed = text.lines().filter(|l| l.contains(": sealed")).count();
    println!("BOARD after the drop: {sealed} connections sealed");
    for line in text.lines().filter(|l| l.contains("zero: epoch") || l.contains("Wi-Fi")) {
        println!("  {line}");
    }
    Ok(())
}

/// Puts `a`'s network and a new identity into the board, to watch `count` and
/// to connect over Wi-Fi or the cable; returns the board's identity.
fn set_up(module: &[&str], count: usize, wifi: bool) -> io::Result<String> {
    let watch = count.to_string();
    let via = if wifi { "wifi" } else { "cable" };
    let made = netns::ns("z", &[module, &["setup", "--watch", &watch, "--via", via]].concat())?;
    println!("$ z 333-mod-esp32 setup --via {via}\n{}", made.trim_end());
    Ok(made.split_whitespace().find(|w| w.starts_with("333") && w.len() > 40).unwrap_or_default().trim_end_matches('.').to_string())
}

/// Puts the Wi-Fi and the lab's time server into the board set up (it restarts
/// and dials the lab over Wi-Fi), opens the doors' inner halves, and reads the
/// board's log off the cable, sending it nothing.
fn on_wifi(run: &mut Run, module: &[&str], w: &Wifi<'_>, log: &Path) -> io::Result<()> {
    let time = format!("{}:{TIME_PORT}", w.lan);
    let put = netns::ns("z", &[module, &["wifi", "--from", w.file, "--time", &time]].concat())?;
    println!("$ z 333-mod-esp32 wifi --from FILE --time {time}\n{}", put.trim_end());
    let sockets = run.dir.to_string_lossy().into_owned();
    for p in PORTS {
        let (port, to) = (p.to_string(), format!("{}:{p}", w.lan));
        let door = run.dir.join(format!("door-{p}.log"));
        run.helpers.push(netns::spawn("z", &[w.lab, "door-in", &sockets, &port, &to], &door)?);
    }
    run.helpers.push(netns::spawn("z", &[module, &["log"]].concat(), log)?);
    Ok(())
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
    tail(log, 60)?;
    let (ida, idb) = (run.id(a), run.id(b));
    let knows = |who: &str| text.lines().rev().find(|l| l.contains(&format!("identity {who}"))).unwrap_or("(none)").to_string();
    println!("BOARD SEES a: {}\nBOARD SEES b: {}", knows(&ida), knows(&idb));
    Ok(())
}

/// Prints the last `n` lines of the board's log, and returns it whole.
fn tail(log: &Path, n: usize) -> io::Result<String> {
    let text = std::fs::read_to_string(log)?;
    println!("BOARD LOG (last {n} lines of {}):", log.display());
    for line in text.lines().rev().take(n).collect::<Vec<_>>().into_iter().rev() {
        println!("  {line}");
    }
    Ok(text)
}

/// Seconds until the board's status says it watches `count` identities or as
/// many as it may, so that its time per epoch is measured on a whole watch.
fn full_watch(log: &Path, count: usize) -> Option<u64> {
    let t = Instant::now();
    while t.elapsed() < Duration::from_secs(30 * EPOCH) {
        let text = std::fs::read_to_string(log).unwrap_or_default();
        // `status watched X of Y` from the bridge, `watched X of Y,` in the
        // board's line at each epoch.
        let last =
            text.lines().rev().find_map(|l| l.split_once("watched ").map(|(_, w)| w.split(',').next().unwrap_or_default().to_string())).unwrap_or_default();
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
