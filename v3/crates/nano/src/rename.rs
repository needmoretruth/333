//! `move`: the name goes on under another one (spec/stable.md 12.9), a fresh
//! one or, with `--threes N`, one that starts with more threes. The backup
//! signs it, so a copy of the node's folder moves nothing. The running node
//! goes on while the new name is looked for and stops only for the moment the
//! move is written; other nodes hear of it with its next pushes.
//!
//! The name that moves is the home's first; its other nodes stay nodes of it,
//! as their key does. A name of version 1 moves by the backup's other key, to a
//! new key too (spec/stable.md 12.4), so there all of its nodes move.

use crate::catalog::say;
use crate::keep::Keeper;
use crate::{io_error, life, name, nodes, recover};
use n333_engine::{Journal, Local, Rename, rename_record};
use n333_rules::{BASE_RULE, epoch_at};
use n333_run_std::{Home, Stored, open, save_roots, unix_now};
use n333_wire::{Inception, Kind};

/// A node number of a new name's own: the upper half, which leaves a search that
/// goes on into the next numbers room, and which no earlier name began in.
fn number() -> u32 {
    nodes::number() | 1 << 31
}

/// `move [--threes N]`.
pub(crate) fn command(home: &Home, threes: Option<u8>) -> Result<String, String> {
    let fault = |e: &std::io::Error| io_error(&home.dir, e);
    let stored = home.stored().map_err(|e| fault(&e))?;
    let first = stored.first().ok_or_else(|| say("no_identity", &[]))?;
    let engine = open(home).map_err(|e| fault(&e))?;
    let inc = engine.newest_document(&first.inception);
    let id = inc.identity();
    if recover::retired(first) {
        return Err(say("retire.already", &[&id.text()]));
    }
    let network = engine.genesis().ok_or_else(|| say("rotate.no_network", &[]))?;
    let epoch = epoch_at(unix_now(), home.settings().map_err(|e| fault(&e))?.net);
    let (generation, suite) = (engine.generation(&id), engine.suite_at(epoch));
    let renamed = engine.locals().iter().find(|l| l.inception == inc).and_then(|l| l.unnamed_rename(epoch, generation, number()));
    drop(engine);
    let keeper = Keeper::of(home);
    // Asked first: a search may take hours, and its input is what stops it.
    let (backup, key) = recover::secret(&first.seed, &inc, false, keeper.fitting(&inc))?;
    let other = || say("backup.other", &[&id.text()]);
    let unnamed = match inc.version() {
        1 => Some(Local::unnamed_moved(&backup, &inc, suite, epoch)),
        _ => renamed,
    };
    let unnamed = unnamed.ok_or_else(other)?;
    let (nonce, found) = name::find(&home.dir, &unnamed, epoch, threes.unwrap_or(0))?;
    let done = if inc.version() == 1 {
        life::paused(home, || {
            unmoved(home, first, &inc, generation)?;
            recover::write_turn(home, &stored, &backup, key, false, Some((epoch, nonce)))
        })
    } else {
        // The slow parts, a chain and three signatures, while the node runs on.
        let (next, marks) = unnamed.named(nonce).ok_or_else(other)?;
        let record = rename_record(&backup, &Rename { old: &inc, network: &network, rule: BASE_RULE }, &next.inception).ok_or_else(other)?;
        life::paused(home, || {
            unmoved(home, first, &inc, generation)?;
            write(home, first, &inc, &next, &marks, record)
        })
    }?;
    if let Some(now) = home.stored().ok().as_deref().and_then(<[Stored]>::first) {
        keeper.renamed(&backup, &now.inception.identity().text());
    }
    Ok(done + &found)
}

/// Refuses when the name moved or changed its key while its next one was
/// looked for (another command here): what was found is for the document it had.
fn unmoved(home: &Home, first: &Stored, inc: &Inception, generation: u8) -> Result<(), String> {
    let engine = open(home).map_err(|e| io_error(&home.dir, &e))?;
    let same = home.stored().is_ok_and(|s| s.first().is_some_and(|s| s.inception == first.inception && s.rotation == first.rotation));
    let now = engine.newest_document(&first.inception);
    if same && now == *inc && engine.generation(&inc.identity()) == generation { Ok(()) } else { Err(say("move.changed", &[&now.identity().text()])) }
}

/// Stores the move: the record in the journal, which the node passes on when it
/// starts, and the home's first identity file under the new document. Cut
/// between the two, the node still starts under the new name: its journal says
/// so.
fn write(home: &Home, first: &Stored, old: &Inception, next: &Local, marks: &[u8], record: Vec<u8>) -> Result<String, String> {
    let mut engine = open(home).map_err(|e| io_error(&home.dir, &e))?;
    engine.journal_mut().put(&Local::chain_key(&next.id, 0), marks);
    engine.take_record(Kind::Crossing.number(), record);
    if engine.ancestor(&next.id) != Some(old.identity()) {
        return Err(say("rotate.not_yet", &[&old.identity().text()]));
    }
    drop(engine);
    let fault = |e: std::io::Error| io_error(&first.file, &e);
    if let Some(roots) = next.roots() {
        save_roots(&first.file, roots).map_err(fault)?;
    }
    home.replace_identity(&first.file, next.seed(), &next.inception, &[]).map_err(fault)?;
    Ok(say("move.done", &[&old.identity().text(), &next.id.text()]))
}
