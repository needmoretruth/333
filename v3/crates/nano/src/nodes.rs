//! One identity, many nodes (spec/stable.md 4.2): `node add` makes another node
//! of the home's identity in this process, `node remove NAME` stops running one, `node copy FILE` writes what another
//! computer needs to run nodes of it, and `--node FILE` with `join` or `enter`
//! makes such a node there.
//!
//! Each node is a believer of its own: its own document and chain, its own leaf
//! each epoch. They sign with the identity's one key, which is what tells every
//! other node they are one identity's, and they commit to its one backup, which
//! rotates or retires them all.

use crate::catalog::say;
use crate::{io_error, life, recover};
use n333_crypto::bridge::Roots;
use n333_engine::{Journal, Local, Platform};
use n333_rules::epoch_at;
use n333_run_std::{Home, OsPlatform, Stored, open, read_identity, unix_now, write_identity};
use n333_store_fs::FsJournal;
use std::path::Path;

/// `node ...`.
pub(crate) fn command(home: &Home, rest: &[&str], threes: Option<u8>) -> Result<String, String> {
    match rest {
        ["add"] => add(home, 1, threes),
        ["add", n] => {
            add(home, n.parse().ok().filter(|n| (1..=MOST_AT_ONCE).contains(n)).ok_or_else(|| say("node.bad_count", &[&MOST_AT_ONCE.to_string()]))?, threes)
        }
        ["list"] => list(home),
        ["remove", name] => remove(home, name),
        ["copy", file] => copy(home, Path::new(file)),
        _ => Err(say("usage", &[])),
    }
}

/// The most nodes one `node add` makes (each costs a chain, about a second at
/// the default height, and a file).
const MOST_AT_ONCE: u32 = 100;

/// The home's identity to make nodes of: its first identity file, unless retired.
fn identity(home: &Home) -> Result<Stored, String> {
    let first = home.stored().map_err(|e| io_error(&home.dir, &e))?.into_iter().next().ok_or_else(|| say("no_identity", &[]))?;
    if recover::retired(&first) {
        return Err(say("retire.already", &[&first.inception.identity().text()]));
    }
    Ok(first)
}

/// A node number for a new node: random, so that nodes made on different
/// computers from one copy do not meet (0 is the identity's first node).
pub(crate) fn number() -> u32 {
    let r = OsPlatform::default().random();
    u32::from_be_bytes([r[0], r[1], r[2], r[3]]).max(1)
}

/// Makes `n` nodes of the identity in `from`, each with its document and first
/// chain, and a name with `threes` threes when asked: the slow part, which
/// needs nothing of the running node. Told to stop (`adding.stop` in the home),
/// it returns those made so far. A search for more threes starts at the
/// node's number and goes on into the next ones (spec/stable.md 4.4).
fn build(home: &Home, from: &Stored, n: u32, threes: Option<u8>) -> Result<Vec<(Local, Vec<u8>)>, String> {
    let s = home.settings().map_err(|e| io_error(&home.dir, &e))?;
    let epoch = epoch_at(unix_now(), s.net);
    let mut os = OsPlatform::default();
    // Every live identity signs in the suite the network runs on now: after a
    // switch each has crossed to it.
    let suite = n333_engine::Switch::suite_at(n333_run_std::node::switch_of(home, &s), epoch);
    // Every node commits to the identity's recovery bridges. A document of
    // version 1 holds none: its seed stands for its backup, as when it moves
    // to a document with bridges (`Local::upgraded`).
    let own = || n333_crypto::Backup::from_bytes(*from.seed.as_bytes()).recovery_roots().commitments();
    let recovery = from.inception.recovery.unwrap_or_else(own);
    let _ = std::fs::remove_file(stop_file(home));
    let progress = Progress::of(home, n);
    let mut made = Vec::new();
    for _ in 0..n {
        progress.tell(made.len());
        if stop_file(home).exists() {
            break;
        }
        let one = named(home, from, (recovery, epoch, s.height, suite), os.random(), os.random(), threes);
        match one {
            Ok(node) => made.push(node),
            // Ended while it looked for a name (told to, or the window closed): those
            // made before it stay.
            Err(_) if !made.is_empty() || stop_file(home).exists() => break,
            Err(e) => return Err(e),
        }
    }
    let _ = std::fs::remove_file(stop_file(home));
    if made.is_empty() { Err(say("node.none_added", &[])) } else { Ok(made) }
}

/// What the document of a new node commits to and signs in: the recovery bridges, the
/// epoch it begins in, the height of its chains and the suite.
type Terms = ([n333_crypto::Digest; 2], u64, u8, n333_crypto::Suite);

/// One node of the identity in `from`: its key and bridges, `terms` being what its
/// document commits to and when it begins, and the search for its name.
fn named(
    home: &Home,
    from: &Stored,
    (recovery, epoch, height, suite): Terms,
    out: [u8; 32],
    back: [u8; 32],
    threes: Option<u8>,
) -> Result<(Local, Vec<u8>), String> {
    // Each node's bridges are its own and fresh: no other secret of the
    // identity reaches them (spec/stable.md 12).
    let roots = Roots::from_random(out, back);
    let unnamed = Local::unnamed_node(from.seed.clone(), recovery, epoch, height, number(), roots, suite).ok_or_else(|| say("no_identity", &[]))?;
    let (nonce, found) = crate::name::find(&home.dir, &unnamed, epoch, threes.unwrap_or(0))?;
    if !found.is_empty() {
        n333_modkit::errln!("{}", found.trim());
    }
    unnamed.named(nonce).ok_or_else(|| say("no_identity", &[]))
}

/// The file whose presence ends `node add` with the nodes made so far; one it
/// is making is finished first, unless a search for its name is to `quit`.
fn stop_file(home: &Home) -> std::path::PathBuf {
    home.dir.join("adding.stop")
}

/// How far `node add` is, for the terminal and, in the file `adding` of the home
/// (`want N`, `made N`), for the window.
struct Progress {
    file: std::path::PathBuf,
    want: u32,
}

impl Progress {
    fn of(home: &Home, want: u32) -> Self {
        Self { file: home.dir.join("adding"), want }
    }

    fn tell(&self, made: usize) {
        let next = self.file.with_extension("new");
        let _ = std::fs::write(&next, format!("want {}\nmade {made}\n", self.want)).and_then(|()| std::fs::rename(&next, &self.file));
        if self.want > 1 && std::io::IsTerminal::is_terminal(&std::io::stderr()) {
            n333_modkit::err!("\r{}", say("node.making", &[&(made + 1).to_string(), &self.want.to_string()]));
        }
    }
}

impl Drop for Progress {
    fn drop(&mut self) {
        let _ = std::fs::remove_file(&self.file);
        if self.want > 1 && std::io::IsTerminal::is_terminal(&std::io::stderr()) {
            n333_modkit::errln!();
        }
    }
}

/// Stores nodes `build` made in `home` (no node running there): their files,
/// and their chains in the journal.
fn store(home: &Home, made: &[(Local, Vec<u8>)]) -> Result<Vec<String>, String> {
    n333_modkit::way::note_lost(&home.dir).map_err(|e| io_error(&home.dir, &e))?;
    let mut journal = FsJournal::open(&home.journal()).map_err(|e| io_error(&home.dir, &e))?;
    let mut ids = Vec::new();
    for (local, marks) in made {
        home.save_identity(local.seed(), &local.inception, local.roots()).map_err(|e| io_error(&home.dir, &e))?;
        journal.put(&Local::chain_key(&local.id, 0), marks);
        ids.push(local.id.text());
    }
    Ok(ids)
}

/// Makes a node of the identity in `from` in `home` and stores it; returns its
/// identity text.
pub(crate) fn make(home: &Home, from: &Stored, threes: Option<u8>) -> Result<String, String> {
    Ok(store(home, &build(home, from, 1, threes)?)?.concat())
}

/// `node add [N]`: N more nodes of the home's identity, run by this process. A
/// running node keeps running while they are made and stops only for the
/// moment they are stored.
fn add(home: &Home, n: u32, threes: Option<u8>) -> Result<String, String> {
    let first = identity(home)?;
    let made = build(home, &first, n, threes)?;
    life::paused(home, || {
        let ids = store(home, &made)?;
        let all = home.stored().map_err(|e| io_error(&home.dir, &e))?.len();
        let mut out = say("node.added", &[&first.inception.identity().text(), &ids.join("\n"), &all.to_string()]);
        if ids.len() < usize::try_from(n).unwrap_or(0) {
            out.push('\n');
            out.push_str(&say("node.stopped", &[&ids.len().to_string(), &n.to_string()]));
        }
        Ok(out)
    })
}

/// `node list`: the names of the nodes this process runs, the home's first first.
fn list(home: &Home) -> Result<String, String> {
    let stored = home.stored().map_err(|e| io_error(&home.dir, &e))?;
    let engine = open(home).map_err(|e| io_error(&home.dir, &e))?;
    Ok(stored.iter().map(|s| engine.newest_document(&s.inception).identity().text()).collect::<Vec<_>>().join("\n"))
}

/// Where the files of removed nodes go, in the home: a name somebody looked
/// long for is not lost to a wrong word.
const REMOVED: &str = "removed-nodes";

/// `node remove NAME`: this computer stops running that node of the home's
/// name. The others see it stop praying, as when a computer is switched off. The
/// home's first node is the name itself, which `retire` ends.
fn remove(home: &Home, name: &str) -> Result<String, String> {
    let id = n333_wire::Identity::typed(name).map_err(crate::name_fault)?;
    let stored = home.stored().map_err(|e| io_error(&home.dir, &e))?;
    let engine = open(home).map_err(|e| io_error(&home.dir, &e))?;
    let at = stored.iter().position(|s| engine.newest_document(&s.inception).identity() == id);
    drop(engine);
    let file = match at {
        None => return Err(say("node.not_here", &[&id.text()])),
        Some(0) => return Err(say("node.first", &[])),
        Some(i) => stored.get(i).map(|s| s.file.clone()).ok_or_else(|| say("node.not_here", &[&id.text()]))?,
    };
    life::paused(home, || {
        let dir = home.dir.join(REMOVED);
        std::fs::create_dir_all(&dir).map_err(|e| io_error(&dir, &e))?;
        let _ = n333_modkit::os::make_private_dir(&dir);
        // The document last: without it the bridges are nobody's.
        for (from, to) in [(file.with_extension("bridges"), format!("{}.bridges", id.text())), (file.clone(), id.text())] {
            if from.exists() {
                std::fs::rename(&from, dir.join(to)).map_err(|e| io_error(&from, &e))?;
            }
        }
        Ok(say("node.removed", &[&id.text(), &(stored.len() - 1).to_string()]))
    })
}

/// `node copy FILE`: what another computer needs to run nodes of the home's
/// identity: its seed, its first document and newest rotation (never the
/// backup), readable by the user only. The bridges of the home's own first node
/// stay here: a new node makes its own, so they would be one more secret in the
/// file for nothing.
fn copy(home: &Home, file: &Path) -> Result<String, String> {
    let first = identity(home)?;
    if file.exists() {
        return Err(say("node.exists", &[&file.display().to_string()]));
    }
    let record = first.rotation.clone().unwrap_or_default();
    write_identity(file, &first.seed, &first.inception, &record).map_err(|e| io_error(file, &e))?;
    let mut out = say("node.copied", &[&file.display().to_string()]);
    // The other computer asks how it connects; say here what keeps the name hidden.
    let key = match n333_modkit::way(&home.dir) {
        Ok(n333_modkit::Way::Direct) => return Ok(out),
        Ok(n333_modkit::Way::Vpn) => "node.copied_vpn",
        _ => "node.copied_tor",
    };
    out.push('\n');
    out.push_str(&say(key, &[]));
    Ok(out)
}

/// The identity in a file `node copy` wrote, for `--node FILE`.
pub(crate) fn read(file: &Path) -> Result<Stored, String> {
    let s = read_identity(file).map_err(|e| io_error(file, &e))?;
    if recover::retired(&s) {
        return Err(say("retire.already", &[&s.inception.identity().text()]));
    }
    Ok(s)
}
