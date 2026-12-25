//! Surviving a leaked key: the backup an identity is made from, and the two
//! things it does later, `rotate` and `retire` (spec/stable.md 4.1, 7.5).
//!
//! A document of version 1 moves to a new name with a document the backup
//! alone makes, signed by the backup's recovery key (spec/stable.md 12.4);
//! its nodes go on under it as after a crossing.
//!
//! There is one thing to keep, the backup, and `crate::keep` keeps it where its
//! owner chose. The node's seed and the recovery bridges both come out of it one
//! way, so the files the node runs on hold neither: a copy of them lets a thief
//! run the identity, not move or retire it (spec/stable.md 12.5), unless the
//! owner keeps the backup among them. Losing the backup changes nothing day to
//! day; it only takes these two commands away, and `restore`
//! (`crate::restore`), which runs the identity again from the backup alone when
//! this folder is lost.
//!
//! The nodes of the identity (spec/stable.md 4.2) all commit to the backup's
//! recovery bridges, so one backup moves or retires them all: each node this home
//! runs, and each node of the identity elsewhere that this node watches (those
//! fall quiet once they hear of it, until they are made again from a fresh
//! `333-nano node copy`).

use crate::catalog::say;
use crate::keep::{Keeper, filed};
use crate::{io_error, life};
use n333_crypto::bridge::Roots;
use n333_crypto::{Backup, SecretKey, Seed, Suite};
use n333_engine::{Journal, Local, Move, Order, Owner, Sought, move_record, recovery_record};
use n333_rules::{BASE_RULE, epoch_at};
use n333_run_std::{Home, Node, Stored, open, unix_now};
use n333_wire::{Identity, Inception, Kind, parse_backup};
use std::io::{BufRead, IsTerminal, Write};

/// The backup's text to write down: its name, then the rest in groups of four
/// (spaces are ignored when it is typed back).
pub(crate) fn shown(b: &Backup) -> String {
    n333_wire::backup_grouped(b.as_bytes())
}

/// Reads one line, shown `prompt` where a person types it; a program that
/// writes the line (333 Standard) reads only the answer.
pub(crate) fn ask_line(prompt: &str) -> Result<String, String> {
    if std::io::stdin().is_terminal() {
        n333_modkit::err!("{prompt} ");
        let _ = std::io::stderr().flush();
    }
    let mut line = String::new();
    std::io::stdin().lock().read_line(&mut line).map_err(|e| e.to_string())?;
    Ok(line)
}

/// What moves or retires the home's identity: its backup (for one made
/// before backups, its seed taken as one), and for a document of version 1
/// the key its `next` commits to. An identity made before backups can only be
/// retired, and anyone who copied the seed can do the same, so the user
/// confirms by typing the identity, as they do when this computer keeps the
/// backup (`kept`). A rotation takes a kept backup unasked.
pub(crate) fn secret(seed: &Seed, inc: &Inception, retire: bool, kept: Option<Backup>) -> Result<(Backup, Option<SecretKey>), String> {
    let id = inc.identity().text();
    let own = Backup::from_bytes(*seed.as_bytes());
    let legacy = match inc.recovery {
        Some(pledged) => own.recovery_roots().commitments() == pledged,
        None => SecretKey::derive(seed, 1).public().commitment() == inc.next,
    };
    if legacy {
        if !retire {
            return Err(say("rotate.legacy", &[&id]));
        }
        let typed = ask_line(&say("retire.legacy", &[&id]))?;
        let key = inc.recovery.is_none().then(|| SecretKey::derive(seed, 1));
        return if typed.trim() == id { Ok((own, key)) } else { Err(say("retire.not_confirmed", &[])) };
    }
    let backup = match kept {
        Some(b) if !retire => b,
        Some(b) => {
            let typed = ask_line(&say("retire.confirm", &[&id]))?;
            let agreed = typed.trim() == id || parse_backup(&typed).is_some_and(|t| &t == b.as_bytes());
            if agreed { b } else { return Err(say("retire.not_confirmed", &[])) }
        }
        None => parse_backup(&ask_line(&say("backup.ask", &[]))?).map(Backup::from_bytes).ok_or_else(|| say("backup.bad", &[]))?,
    };
    let fits = match inc.recovery {
        Some(pledged) => backup.recovery_roots().commitments() == pledged,
        None => backup.recovery().public().commitment() == inc.next,
    };
    if !fits {
        return Err(say("backup.other", &[&id]));
    }
    let key = inc.recovery.is_none().then(|| backup.recovery());
    Ok((backup, key))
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
    if retired(first) {
        return Err(say("retire.already", &[&inc.identity().text()]));
    }
    drop(engine);
    let keeper = Keeper::of(home);
    let (backup, key) = secret(&first.seed, &inc, retire, keeper.fitting(&inc))?;
    let done = life::paused(home, || write_turn(home, &stored, &backup, key, retire, None))?;
    if let Some(now) = home.stored().ok().as_deref().and_then(<[Stored]>::first) {
        keeper.renamed(&backup, &filed(&now.inception.identity().text(), retire));
    }
    Ok(done)
}

/// What a backup does to the documents of one identity in one epoch: moves
/// each to key generation `generation`, or retires each (`None`).
pub(crate) struct Mover {
    /// The backup (for an identity made before backups, its seed).
    pub backup: Backup,
    /// The key a document of version 1 commits to.
    pub key: Option<SecretKey>,
    pub generation: Option<u8>,
    pub suite: Suite,
    pub epoch: u64,
    pub genesis: Identity,
    /// The epoch and nonce of the name the first document of version 1 moves
    /// to, when one was looked for (`crate::rename`).
    pub named: Option<(u64, Option<u64>)>,
}

/// What one node of the identity goes on with: its document, the seed and
/// bridges it runs on (`None`: the ones it has), and the record its file
/// keeps for the node to pass on when it starts.
pub(crate) struct Moved {
    pub inc: Inception,
    pub run: Option<(Seed, Option<Roots>)>,
    pub record: Vec<u8>,
}

impl Mover {
    /// The records for `inc`, a document of the identity, and what its node
    /// goes on with. A document of version 1 moves to a new name and key the
    /// backup alone makes (spec/stable.md 12.4): `engine` takes that move now
    /// (its file then names the new document), and a retirement retires the
    /// new name. The others move by a recovery, signed by the recovery bridges
    /// of the backup or, for further nodes of an identity whose first document
    /// is of version 1, of the backup's first seed. `local`: the node runs on
    /// this computer, so its first chain is stored.
    pub(crate) fn apply(&self, engine: &mut Node, inc: &Inception, local: bool) -> Result<Moved, String> {
        let other = || say("backup.other", &[&inc.identity().text()]);
        if inc.version() == 1 {
            let key = self.key.as_ref().ok_or_else(other)?;
            let (epoch, nonce) = self.named.unwrap_or((self.epoch, None));
            let to = Move { suite: self.suite, epoch, generation: 1, network: &self.genesis, rule: BASE_RULE, nonce };
            let (record, next, marks) = move_record(key, &self.backup, inc, &to).ok_or_else(other)?;
            if local {
                engine.journal_mut().put(&Local::chain_key(&next.id, 0), &marks);
            }
            engine.take_record(Kind::Crossing.number(), record);
            if local && engine.ancestor(&next.id) != Some(inc.identity()) {
                return Err(say("rotate.not_yet", &[&inc.identity().text()]));
            }
            let record = match self.generation {
                Some(_) => Vec::new(),
                None => self.recovery(&next.inception, &self.backup).ok_or_else(other)?.0,
            };
            return Ok(Moved { inc: next.inception, run: Some((next.seed().clone(), next.roots().cloned())), record });
        }
        let first = Backup::from_bytes(*self.backup.seed(0).as_bytes());
        let secret = match Sought::of(&self.backup).owner(inc) {
            Some(Owner::FirstSeed) => &first,
            _ => &self.backup,
        };
        let (record, made) = self.recovery(inc, secret).ok_or_else(other)?;
        let run = match made {
            Some((l, marks)) => {
                if local {
                    let batch = inc.leaf_at(self.epoch).map_or(0, |at| at.batch);
                    engine.journal_mut().put(&Local::chain_key(&inc.identity(), batch), &marks);
                }
                Some((l.seed().clone(), l.roots().cloned()))
            }
            None => None,
        };
        if !local {
            engine.take_record(Kind::Recovery.number(), record.clone());
        }
        Ok(Moved { inc: *inc, run, record })
    }

    /// The recovery or retirement of `inc` signed by `secret`'s recovery
    /// bridges.
    fn recovery(&self, inc: &Inception, secret: &Backup) -> Option<n333_engine::Made> {
        let recovery = inc.recovery?;
        let order = Order {
            inception: inc,
            recovery: &recovery,
            generation: self.generation,
            suite: self.suite,
            epoch: self.epoch,
            genesis: &self.genesis,
            rule: BASE_RULE,
        };
        recovery_record(secret, &order)
    }
}

/// Whether a stored identity file holds a retirement.
pub(crate) fn retired(s: &Stored) -> bool {
    s.rotation.as_deref().and_then(|r| n333_msg::open_signed::<n333_msg::Recovery>(r).ok()).is_some_and(|o| o.body.to.is_none())
}

/// Makes the records and stores each local node's with the seed and bridges
/// to run on (the next chain's marks in the journal), and passes the other
/// nodes' on from the journal; returns what to tell the user. Every node of
/// the identity moves to the same generation: one more than the network holds.
/// `named`: the epoch and nonce of the name a document of version 1 moves to.
pub(crate) fn write_turn(
    home: &Home,
    stored: &[Stored],
    backup: &Backup,
    key: Option<SecretKey>,
    retire: bool,
    named: Option<(u64, Option<u64>)>,
) -> Result<String, String> {
    let mut engine = open(home).map_err(|e| io_error(&home.dir, &e))?;
    let id = stored.first().map(|s| engine.newest_document(&s.inception).identity()).ok_or_else(|| say("no_identity", &[]))?;
    let genesis = engine.genesis().ok_or_else(|| say("rotate.no_network", &[]))?;
    let epoch = epoch_at(unix_now(), home.settings().map_err(|e| io_error(&home.dir, &e))?.net);
    let generation = (!retire).then(|| engine.generation(&id).saturating_add(1));
    let mover = Mover { backup: backup.clone(), key, generation, suite: engine.suite_at(epoch), epoch, genesis, named };
    let mut files = Vec::new();
    let mut others: Vec<Inception> = engine.identity_nodes();
    let local_docs: Vec<(Inception, &Stored)> = stored.iter().filter(|s| !retired(s)).map(|s| (engine.newest_document(&s.inception), s)).collect();
    others.retain(|o| local_docs.iter().all(|(l, _)| l != o));
    for (inc, s) in &local_docs {
        files.push((*s, mover.apply(&mut engine, inc, true)?));
    }
    // The identity's nodes on other computers: their records go out from here.
    for inc in others {
        let _ = mover.apply(&mut engine, &inc, false);
    }
    drop(engine);
    let now = files.first().map(|(_, m)| m.inc.identity());
    for (s, m) in files {
        let (seed, roots) = m.run.unwrap_or_else(|| (s.seed.clone(), None));
        if let Some(roots) = roots {
            n333_run_std::save_roots(&s.file, &roots).map_err(|e| io_error(&s.file, &e))?;
        }
        home.replace_identity(&s.file, &seed, &m.inc, &m.record).map_err(|e| io_error(&s.file, &e))?;
    }
    Ok(match now.filter(|n| *n != id) {
        Some(n) if !retire => say("rotate.moved", &[&id.text(), &n.text()]),
        _ => say(if retire { "retire.done" } else { "rotate.done" }, &[&id.text()]),
    })
}
