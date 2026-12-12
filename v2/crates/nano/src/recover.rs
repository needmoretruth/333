//! Surviving a leaked key: the backup shown once when an identity is made, and
//! the two things it does later, `rotate` and `retire` (spec/stable.md 4.1, 7.5).
//!
//! The user keeps one thing, the backup. The node's seed and the recovery
//! bridges both come out of it one way, so the files on this computer never
//! hold the backup or the recovery bridges: a copy of them lets a thief run the
//! identity, not move or retire it (spec/stable.md 12.5). Losing the backup changes nothing day to day; it only
//! takes these two commands away, and `restore` (`crate::restore`), which runs
//! the identity again from the backup alone when this folder is lost.
//!
//! The nodes of the identity (spec/stable.md 4.2) all commit to the backup's
//! recovery bridges, so one backup moves or retires them all: each node this home
//! runs, and each node of the identity elsewhere that this node watches (those
//! fall quiet once they hear of it, until they are made again from a fresh
//! `333-nano node copy`).

use crate::catalog::say;
use crate::{io_error, life};
use n333_crypto::Backup;
use n333_engine::{Journal, Local, Order, recovery_record};
use n333_rules::{BASE_RULE, epoch_at};
use n333_run_std::{Home, Stored, open, unix_now};
use n333_wire::{BACKUP_HRP, Inception, backup_text, parse_backup};
use std::io::{BufRead, Write};

/// The backup's text to write down: its name, then the rest in groups of four
/// (spaces are ignored when it is typed back).
pub(crate) fn shown(b: &Backup) -> String {
    let text = backup_text(b.as_bytes());
    let (head, rest) = text.split_at(BACKUP_HRP.len() + 1);
    let groups: Vec<String> = rest.as_bytes().chunks(4).map(|c| String::from_utf8_lossy(c).into_owned()).collect();
    format!("{head} {}", groups.join(" "))
}

/// Shows `prompt` and reads one line from the terminal (or whatever stdin is).
pub(crate) fn ask_line(prompt: &str) -> Result<String, String> {
    eprint!("{prompt} ");
    let _ = std::io::stderr().flush();
    let mut line = String::new();
    std::io::stdin().lock().read_line(&mut line).map_err(|e| e.to_string())?;
    Ok(line)
}

/// The secret the recovery bridges of the home's identity come from: the
/// backup the user types. An identity made before backups made them from its
/// own seed: it can only be retired, and anyone who copied the seed can do the
/// same, so the user confirms by typing the identity.
fn secret(seed: &n333_crypto::Seed, inc: &n333_wire::Inception, pledged: &[n333_crypto::Digest; 2], retire: bool) -> Result<Backup, String> {
    let id = inc.identity().text();
    let own = Backup::from_bytes(*seed.as_bytes());
    if own.recovery_roots().commitments() == *pledged {
        if !retire {
            return Err(say("rotate.legacy", &[&id]));
        }
        let typed = ask_line(&say("retire.legacy", &[&id]))?;
        return if typed.trim() == id { Ok(own) } else { Err(say("retire.not_confirmed", &[])) };
    }
    let typed = ask_line(&say("backup.ask", &[]))?;
    let backup = parse_backup(&typed).map(Backup::from_bytes).ok_or_else(|| say("backup.bad", &[]))?;
    if backup.recovery_roots().commitments() != *pledged {
        return Err(say("backup.other", &[&id]));
    }
    Ok(backup)
}

/// `rotate` (`retire` false) or `retire`: makes the record from the backup,
/// stores it with the seed and bridges the node runs on from now on, and
/// starts a node that was running again, which passes the record on with its
/// next pushes. A running node is stopped first: two processes never write one
/// journal.
pub(crate) fn turn(home: &Home, retire: bool) -> Result<String, String> {
    let stored = home.stored().map_err(|e| io_error(&home.dir, &e))?;
    let first = stored.first().ok_or_else(|| say("no_identity", &[]))?;
    let engine = open(home).map_err(|e| io_error(&home.dir, &e))?;
    // After a crossing the identity goes on under the document it made.
    let inc = engine.newest_document(&first.inception);
    let id = inc.identity();
    if retired(first) {
        return Err(say("retire.already", &[&id.text()]));
    }
    let pledged = engine.pledges(&inc).ok_or_else(|| say("backup.other", &[&id.text()]))?.recovery;
    drop(engine);
    let backup = secret(&first.seed, &inc, &pledged, retire)?;
    life::paused(home, || write_turn(home, &stored, &backup, retire))
}

/// Whether a stored identity file holds a retirement.
pub(crate) fn retired(s: &Stored) -> bool {
    s.rotation.as_deref().and_then(|r| n333_msg::open_signed::<n333_msg::Recovery>(r).ok()).is_some_and(|o| o.body.to.is_none())
}

/// Makes the records and stores each local node's with the seed and bridges
/// to run on (the next chain's marks in the journal), and the other nodes' in
/// the journal, to pass on; returns what to tell the user. Every node of the
/// identity moves to the same generation: one more than the network holds.
fn write_turn(home: &Home, stored: &[Stored], backup: &Backup, retire: bool) -> Result<String, String> {
    let mut engine = open(home).map_err(|e| io_error(&home.dir, &e))?;
    let id = stored.first().map(|s| engine.newest_document(&s.inception).identity()).ok_or_else(|| say("no_identity", &[]))?;
    let genesis = engine.genesis().ok_or_else(|| say("rotate.no_network", &[]))?;
    let epoch = epoch_at(unix_now(), home.settings().map_err(|e| io_error(&home.dir, &e))?.net);
    let generation = (!retire).then(|| engine.generation(&id).saturating_add(1));
    let suite = engine.suite_at(epoch);
    let mut files = Vec::new();
    let mut others: Vec<Inception> = engine.identity_nodes();
    let local_docs: Vec<(Inception, &Stored)> = stored.iter().filter(|s| !retired(s)).map(|s| (engine.newest_document(&s.inception), s)).collect();
    others.retain(|o| local_docs.iter().all(|(l, _)| l != o));
    for (inc, s) in &local_docs {
        let pledges = engine.pledges(inc).ok_or_else(|| say("backup.other", &[&inc.identity().text()]))?;
        let order = Order { inception: inc, recovery: &pledges.recovery, generation, suite, epoch, genesis: &genesis, rule: BASE_RULE };
        let (record, local) = recovery_record(backup, &order).ok_or_else(|| say("backup.other", &[&inc.identity().text()]))?;
        let (seed, roots) = match local {
            Some((l, marks)) => {
                let batch = inc.leaf_at(epoch).map_or(0, |at| at.batch);
                engine.journal_mut().put(&Local::chain_key(&inc.identity(), batch), &marks);
                (l.seed().clone(), l.roots().cloned())
            }
            None => (s.seed.clone(), None),
        };
        files.push((*s, *inc, seed, roots, record));
    }
    // The identity's nodes on other computers: their records go out from here.
    for inc in others {
        let Some(pledges) = engine.pledges(&inc) else {
            continue;
        };
        let order = Order { inception: &inc, recovery: &pledges.recovery, generation, suite, epoch, genesis: &genesis, rule: BASE_RULE };
        if let Some((record, _)) = recovery_record(backup, &order) {
            engine.take_record(n333_wire::Kind::Recovery.number(), record);
        }
    }
    drop(engine);
    for (s, inc, seed, roots, record) in files {
        if let Some(roots) = roots {
            n333_run_std::save_roots(&s.file, &roots).map_err(|e| io_error(&s.file, &e))?;
        }
        home.replace_identity(&s.file, &seed, &inc, &record).map_err(|e| io_error(&s.file, &e))?;
    }
    Ok(say(if retire { "retire.done" } else { "rotate.done" }, &[&id.text()]))
}
