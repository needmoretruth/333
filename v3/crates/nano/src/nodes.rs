//! One identity, many nodes (spec/stable.md 4.2): `node add` makes another node
//! of the home's identity in this process, `node copy FILE` writes what another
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
use n333_run_std::{Home, OsPlatform, Stored, read_identity, save_roots, unix_now, write_identity};
use n333_store_fs::FsJournal;
use std::path::Path;

/// `node ...`.
pub(crate) fn command(home: &Home, rest: &[&str], threes: Option<u8>) -> Result<String, String> {
    match rest {
        ["add"] => add(home, 1, threes),
        ["add", n] => {
            add(home, n.parse().ok().filter(|n| (1..=MOST_AT_ONCE).contains(n)).ok_or_else(|| say("node.bad_count", &[&MOST_AT_ONCE.to_string()]))?, threes)
        }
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
fn number() -> u32 {
    let r = OsPlatform::default().random();
    u32::from_be_bytes([r[0], r[1], r[2], r[3]]).max(1)
}

/// Makes `n` nodes of the identity in `from`, each with its document and first
/// chain, and a name with `threes` threes when asked: the slow part, which
/// needs nothing of the running node. A search for more threes starts at the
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
    (0..n)
        .map(|_| {
            // Each node's bridges are its own and fresh: no other secret of the
            // identity reaches them (spec/stable.md 12).
            let roots = Roots::from_random(os.random(), os.random());
            let unnamed = Local::unnamed_node(from.seed.clone(), recovery, epoch, s.height, number(), roots, suite).ok_or_else(|| say("no_identity", &[]))?;
            let (nonce, found) = crate::name::find(&home.dir, &unnamed, epoch, threes.unwrap_or(0))?;
            if !found.is_empty() {
                n333_modkit::errln!("{}", found.trim());
            }
            unnamed.named(nonce).ok_or_else(|| say("no_identity", &[]))
        })
        .collect()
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
        Ok(say("node.added", &[&first.inception.identity().text(), &ids.join("\n"), &all.to_string()]))
    })
}

/// `node copy FILE`: what another computer needs to run nodes of the home's
/// identity: its seed, its first document and newest rotation (never the
/// backup), readable by the user only.
fn copy(home: &Home, file: &Path) -> Result<String, String> {
    let first = identity(home)?;
    if file.exists() {
        return Err(say("node.exists", &[&file.display().to_string()]));
    }
    let record = first.rotation.clone().unwrap_or_default();
    write_identity(file, &first.seed, &first.inception, &record).map_err(|e| io_error(file, &e))?;
    if let Some(roots) = &first.roots {
        save_roots(file, roots).map_err(|e| io_error(file, &e))?;
    }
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
