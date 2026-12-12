//! Two phases of the archive run (`archive.rs`).
//!
//! Passing on: node nb joins with no bucket at all, and its archive takes the
//! snapshot of archive A (beside nf, itself taken from the founder's bucket)
//! over 333 alone, checks every file and value, and keeps filling; meanwhile
//! host x floods A's node with fresh identities, and A's served bytes are read
//! every epoch.
//!
//! Onion service: node t listens on loopback only and a relay beside it passes
//! connections on, so every asker reaches t from 127.0.0.1 as through Tor.
//! Fresh identities flood t through the relay; in the same epoch the founder's
//! identity, which t has counted present for many epochs, proves itself
//! through the same relay and asks.

use crate::archive::{EPOCH, Module, lines_of};
use crate::netns::{self, LAN};
use crate::run::{Run, pause};
use std::io;
use std::time::{Instant, SystemTime, UNIX_EPOCH};

/// The relay that stands in for t's onion service.
pub(crate) const RELAY: &str = "10.33.0.21:3334";

/// Epochs a node must have counted an identity present to serve it as
/// established (the engine's `ESTABLISHED`).
const ESTABLISHED: u32 = 24;

/// The "Served to archives" line of node `i`.
fn served(run: &Run, i: usize) -> String {
    let status = run.nano(None, &run.home(i), &["status"]).unwrap_or_default();
    status.lines().find(|l| l.starts_with("Served to archives")).unwrap_or("nothing served").to_string()
}

/// Waits until three seconds into an epoch, so what follows falls in one: a
/// node takes up to a tick (half a second) and the work of the epoch's start
/// to move on to it.
fn align() {
    let now = SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_secs());
    pause((EPOCH + 3 - now % EPOCH) % EPOCH);
}

/// Node nb takes A's snapshot over 333 while x floods A's node (index `a`).
///
/// # Errors
/// When the node or the module cannot be started.
pub(crate) fn from_archive(run: &mut Run, module: &str, invite: &str, base: &[&str], a: usize, modules: &mut Vec<Module>) -> io::Result<()> {
    let (me, genesis, epoch) = (std::env::current_exe()?.to_string_lossy().into_owned(), run.id(0), EPOCH.to_string());
    let nb = run.node("nb", &[base, &["--listen", &format!("{LAN}.20:3333"), "join", invite]].concat())?;
    pause(EPOCH);
    let dir = run.dir.join("third");
    std::fs::create_dir_all(&dir)?;
    let (home, d, trust) = (run.home(nb).to_string_lossy().into_owned(), dir.to_string_lossy().into_owned(), run.id(a));
    let log = run.dir.join("third.log");
    let args = [module, "--full", "--node-home", &home, "--dir", &d, "--every", "1", "--from", "network", "--trust", &trust];
    modules.push(Module { name: "third", child: netns::spawn("nb", &args, &log)?, log: log.clone() });
    let at = format!("{LAN}.19:3333");
    let t = Instant::now();
    for _ in 0..16 {
        let flood = netns::ns("x", &[&me, "ask", &at, &epoch, &genesis, "200"]).unwrap_or_default();
        println!("PASS flood at A: {} | A: {}", flood.trim(), served(run, a));
        if lines_of(&log, "archive full").len() >= 2 {
            break;
        }
        pause(EPOCH / 2);
    }
    let taken = lines_of(&log, "snapshot taken over 333");
    println!("PASSED after {:.0} s: {}", t.elapsed().as_secs_f64(), taken.first().map_or("not taken", String::as_str));
    Ok(())
}

/// Fresh identities flood t through the relay; the founder's identity (beside
/// node `e`) proves itself through the same relay in the same epoch.
///
/// # Errors
/// When a lab process cannot be run.
pub(crate) fn onion(run: &Run, t: usize, e: usize) -> io::Result<()> {
    let (me, genesis, epoch) = (std::env::current_exe()?.to_string_lossy().into_owned(), run.id(0), EPOCH.to_string());
    let founder = run.id(e);
    let since = Instant::now();
    while run.present(t, &founder).unwrap_or(0) <= ESTABLISHED && since.elapsed().as_secs() < 20 * EPOCH {
        pause(EPOCH / 2);
    }
    println!("ONION t counts the founder present in {:?} epochs", run.present(t, &founder));
    for round in 0..2 {
        align();
        let flood = netns::ns("x", &[&me, "ask", RELAY, &epoch, &genesis, "300"])?;
        let home = run.home(e).to_string_lossy().into_owned();
        let established = netns::ns("e", &[&me, "ask", RELAY, &epoch, &genesis, "1", &home])?;
        let fresh = netns::ns("h", &[&me, "ask", RELAY, &epoch, &genesis, "1"])?;
        println!("ONION {round} flood through the relay: {}", flood.trim());
        println!("ONION {round} established through the relay: {}", established.trim());
        println!("ONION {round} one more fresh through the relay: {}", fresh.trim());
        println!("ONION {round} t: {}", served(run, t));
    }
    Ok(())
}
