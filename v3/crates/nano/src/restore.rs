//! `333-nano restore`: runs the identity of a lost node folder again from its
//! backup alone (spec/stable.md 4.3).
//!
//! The home starts with no identity. A node runs in the background without one
//! and watches the network like any newcomer until it holds every document the
//! backup committed to (`n333_engine::Sought`): the identity's nodes, under the
//! names their crossings made. Then the backup moves each of them to a new key
//! generation, exactly as `333-nano rotate` does, and the home runs them all:
//! a copy of the lost folder holds the old seed and falls quiet as nodes hear
//! of the move. A document of version 1 moves by the backup's recovery key to
//! a new name the backup alone makes, and the others carry what they saw of
//! the old name over to it (spec/stable.md 12.4).
//!
//! The user types the backup, or the name when its backup is still saved on this
//! computer, and it is kept here from then on (`crate::keep`).

use crate::catalog::say;
use crate::keep::Keeper;
use crate::{io_error, life, recover};
use n333_crypto::Backup;
use n333_engine::{Owner, Sought};
use n333_modkit::kept::Place;
use n333_rules::epoch_at;
use n333_run_std::{Home, open, save_roots, unix_now, write_identity};
use n333_wire::{Identity, Inception};
use std::time::{Duration, Instant};

/// How long the node looks at most: a newcomer fills its watch from its first
/// contacts within moments of reaching them (spec/stable.md 7.5, Answers).
const LIMIT: Duration = Duration::from_secs(600);

/// How long what it found stays the same before it is taken as all: the other
/// nodes and the newest records of the identity come with the same
/// reconciliations, seconds apart.
const SETTLE: Duration = Duration::from_secs(30);

/// The file in the home that ends the look while it goes on: whoever started it (the
/// window of 333 Standard) writes it, and the home stays as it was.
const STOP: &str = "restore.stop";

/// `restore`: `added` is what adding the `--with` modules said.
pub(crate) fn restore(home: &Home, added: String, keep: Option<Place>) -> Result<String, String> {
    let keeper = Keeper::of(home);
    let backup = keeper.ask()?;
    let sought = Sought::of(&backup);
    let found = look(home, &sought)?;
    if found.is_empty() {
        return Err(say("restore.not_found", &[]));
    }
    let (name, done) = write(home, &backup, &sought, found)?;
    let kept = keeper.settle(&backup, &name.text(), keep);
    Ok(format!("{done}\n{kept}{added}{}", crate::direct::held_line(home)))
}

/// `restore --from FILE`: the same without the network, for a home kept without one
/// (spec/offline.md): `document HEX GENERATION` lines name the documents, as a
/// node with a network knew them. Only those the backup made are taken.
pub(crate) fn from_file(home: &Home, file: &std::path::Path, keep: Option<Place>) -> Result<String, String> {
    let found = documents(&std::fs::read_to_string(file).map_err(|e| io_error(file, &e))?);
    let keeper = Keeper::of(home);
    let backup = keeper.ask()?;
    let sought = Sought::of(&backup);
    if found.is_empty() || found.iter().any(|(d, _)| sought.owner(d).is_none()) {
        let name = found.first().map(|(d, _)| d.identity().text()).unwrap_or_default();
        return Err(say("backup.other", &[&name]));
    }
    let (name, done) = write(home, &backup, &sought, found)?;
    Ok(format!("{done}\n{}", keeper.settle(&backup, &name.text(), keep)))
}

/// Runs a node without an identity until it holds the documents `sought`
/// names and they stayed the same for [`SETTLE`], then stops it.
fn look(home: &Home, sought: &Sought) -> Result<Vec<(Inception, u8)>, String> {
    let until = unix_now() + LIMIT.as_secs();
    let halt = home.dir.join(STOP);
    let _ = std::fs::remove_file(&halt);
    life::spawn(home, &["seek", &until.to_string()])?;
    n333_modkit::outln!("{}", say("restore.looking", &[]));
    let request = format!("seek {}", sought.to_text());
    let (started, mut changed) = (Instant::now(), Instant::now());
    let mut found: Vec<(Inception, u8)> = Vec::new();
    while started.elapsed() < LIMIT {
        std::thread::sleep(Duration::from_secs(1));
        if halt.exists() {
            break;
        }
        // A node that ended by itself (its time ran out) answers nothing.
        let Some(lines) = life::ask(home, &request) else { break };
        let now = documents(&lines);
        if now != found {
            found = now;
            changed = Instant::now();
            if !found.is_empty() {
                n333_modkit::outln!("{}", say("restore.found", &[&found.len().to_string()]));
            }
        }
        if !found.is_empty() && changed.elapsed() >= SETTLE {
            break;
        }
    }
    let _ = life::ask(home, "stop");
    life::wait_gone(home);
    // Also when it was written after the last look: whoever wrote it wants nothing made.
    if halt.exists() {
        let _ = std::fs::remove_file(&halt);
        return Err(say("restore.quit", &[]));
    }
    Ok(found)
}

/// The `document HEX GENERATION` lines of the local API's `seek` answer.
fn documents(lines: &str) -> Vec<(Inception, u8)> {
    let one = |l: &str| {
        let mut w = l.strip_prefix("document ")?.split_whitespace();
        let doc = Inception::from_bytes(&n333_wire::hex::decode(w.next()?)?)?;
        Some((doc, w.next()?.parse().ok()?))
    };
    let mut out: Vec<(Inception, u8)> = lines.lines().filter_map(one).collect();
    // The identity's first node first: the home's first file is the one
    // `rotate`, `node add` and `node copy` work from.
    out.sort_by_key(|(d, _)| (d.nonce >> 32, d.identity()));
    out
}

/// Makes what each found node runs on from now on and writes the home's
/// identity files (the home has none); returns its name now and what to tell the user.
fn write(home: &Home, backup: &Backup, sought: &Sought, found: Vec<(Inception, u8)>) -> Result<(Identity, String), String> {
    let mut engine = open(home).map_err(|e| io_error(&home.dir, &e))?;
    let genesis = engine.genesis().ok_or_else(|| say("rotate.no_network", &[]))?;
    if home.offline() {
        let all: Vec<Inception> = found.iter().map(|(d, _)| *d).collect();
        engine.watch_documents(&all);
    }
    // The lost folder ran the name through Tor, as the address its records state
    // says: here too it goes out without Tor only when its owner chooses so.
    let ids: Vec<Identity> = found.iter().map(|(d, _)| d.identity()).collect();
    if engine.drawing().iter().any(|d| ids.contains(&d.id) && d.address.as_deref().is_some_and(n333_modkit::way::is_onion)) {
        n333_modkit::way::keep_to_tor(&home.dir).map_err(|e| io_error(&home.dir, &e))?;
    }
    let epoch = epoch_at(unix_now(), home.settings().map_err(|e| io_error(&home.dir, &e))?.net);
    // A first document of version 1 moves by the backup's recovery key to a
    // new name (spec/stable.md 4.3).
    let key = found.iter().any(|(d, _)| sought.owner(d) == Some(Owner::VersionOne)).then(|| backup.recovery());
    let generation = found.iter().map(|(_, g)| *g).max().unwrap_or(0).saturating_add(1);
    let mover = recover::Mover { backup: backup.clone(), key, generation: Some(generation), suite: engine.suite_at(epoch), epoch, genesis, named: None };
    let mut files = Vec::new();
    for (inc, _) in &found {
        files.push(mover.apply(&mut engine, inc, true)?);
    }
    drop(engine);
    let dir = home.dir.join("identities");
    std::fs::create_dir_all(&dir).map_err(|e| io_error(&dir, &e))?;
    for (n, m) in files.iter().enumerate() {
        let file = dir.join(n.to_string());
        let other = || say("backup.other", &[&m.inc.identity().text()]);
        let (seed, roots) = m.run.as_ref().ok_or_else(other)?;
        if let Some(roots) = roots {
            save_roots(&file, roots).map_err(|e| io_error(&file, &e))?;
        }
        write_identity(&file, seed, &m.inc, &m.record).map_err(|e| io_error(&file, &e))?;
    }
    let was = found.first().map(|(d, _)| d.identity()).unwrap_or(Identity([0; 32]));
    let now = files.first().map_or(was, |m| m.inc.identity());
    let count = found.len().to_string();
    if home.offline() {
        return Ok((now, say("restore.offline", &[&now.text()])));
    }
    Ok((now, if now == was { say("restore.done", &[&was.text(), &count]) } else { say("restore.done_moved", &[&was.text(), &now.text(), &count]) }))
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;
    use n333_engine::Local;

    #[test]
    fn the_seek_answer_reads_back_first_node_first() {
        let b = Backup::from_bytes([3; 32]);
        let (one, _) = Local::create_from(&b, 3, 4, n333_crypto::Suite::One).unwrap();
        let roots = n333_crypto::bridge::Roots::from_random([1; 32], [2; 32]);
        let (two, _) = Local::create_node(b.sealed().seed(0), one.inception.recovery.unwrap(), 5, 4, 9, roots, n333_crypto::Suite::One).unwrap();
        let line = |d: &Inception, g: u8| format!("document {} {g}\n", n333_wire::hex::encode(&d.to_bytes()));
        let answer = line(&two.inception, 2) + &line(&one.inception, 2) + "document zz 1\n";
        assert_eq!(documents(&answer), vec![(one.inception, 2), (two.inception, 2)]);
        assert!(documents("").is_empty());
    }
}
