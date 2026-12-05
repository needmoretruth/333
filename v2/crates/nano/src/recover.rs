//! Surviving a leaked key: the backup shown once when an identity is made, and
//! the two things it does later, `rotate` and `retire` (spec/stable.md 4.1, 7.5).
//!
//! The user keeps one thing, the backup. The node's seed and the recovery key
//! both come out of it one way, so the files on this computer never hold the
//! backup or the recovery key: a copy of them lets a thief run the identity, not
//! rotate or retire it. Losing the backup changes nothing day to day; it only
//! takes these two commands away.

use crate::catalog::say;
use crate::{io_error, life};
use n333_crypto::{Backup, SecretKey};
use n333_engine::{Journal, Local, rotation_record};
use n333_rules::{BASE_RULE, epoch_at};
use n333_run_std::{Home, open, unix_now};
use n333_wire::{BACKUP_HRP, backup_text, parse_backup};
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
fn ask_line(prompt: &str) -> Result<String, String> {
    eprint!("{prompt} ");
    let _ = std::io::stderr().flush();
    let mut line = String::new();
    std::io::stdin().lock().read_line(&mut line).map_err(|e| e.to_string())?;
    Ok(line)
}

/// The recovery key of the home's identity, and whether it came from a
/// backup. An identity made before backups commits to generation 1 of its own
/// seed: it can only be retired, and anyone who copied the seed can do the
/// same, so the user confirms by typing the identity.
fn recovery(seed: &n333_crypto::Seed, inc: &n333_wire::Inception, retire: bool) -> Result<(SecretKey, Option<Backup>), String> {
    let id = inc.identity().text();
    let own = SecretKey::derive(seed, 1);
    if own.public().commitment() == inc.next {
        if !retire {
            return Err(say("rotate.legacy", &[&id]));
        }
        let typed = ask_line(&say("retire.legacy", &[&id]))?;
        return if typed.trim() == id { Ok((own, None)) } else { Err(say("retire.not_confirmed", &[])) };
    }
    let typed = ask_line(&say("backup.ask", &[]))?;
    let backup = parse_backup(&typed).map(Backup::from_bytes).ok_or_else(|| say("backup.bad", &[]))?;
    let key = backup.recovery();
    if key.public().commitment() != inc.next {
        return Err(say("backup.other", &[&id]));
    }
    Ok((key, Some(backup)))
}

/// `rotate` (`retire` false) or `retire`: makes the record from the backup,
/// stores it with the seed the node runs on from now on, and starts a node that
/// was running again, which passes the record on with its next pushes. A
/// running node is stopped first: two processes never write one journal.
pub(crate) fn turn(home: &Home, retire: bool) -> Result<String, String> {
    let stored = home.stored().map_err(|e| io_error(&home.dir, &e))?;
    let first = stored.into_iter().next().ok_or_else(|| say("no_identity", &[]))?;
    let (inc, id) = (first.inception, first.inception.identity());
    let retired = first.rotation.as_deref().and_then(|r| n333_msg::open_signed::<n333_msg::Rotation>(r).ok()).is_some_and(|o| o.body.to.is_none());
    if retired {
        return Err(say("retire.already", &[&id.text()]));
    }
    let (key, backup) = recovery(&first.seed, &inc, retire)?;
    let running = life::ask(home, "status").is_some();
    if running {
        life::stop(home)?;
        // The node removes its socket as it ends.
        for _ in 0..100 {
            if !home.control().exists() {
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(100));
        }
    }
    let done = write_turn(home, &first, &key, backup.as_ref(), retire)?;
    if running {
        life::start(home)?;
        return Ok(done);
    }
    Ok(done + "\n" + &say("rotate.start", &[]))
}

/// Makes the record and stores it with the seed to run on (the next chain's
/// marks in the journal); returns what to tell the user.
fn write_turn(home: &Home, first: &n333_run_std::Stored, key: &SecretKey, backup: Option<&Backup>, retire: bool) -> Result<String, String> {
    let (inc, id) = (first.inception, first.inception.identity());
    let mut engine = open(home).map_err(|e| io_error(&home.dir, &e))?;
    let genesis = engine.genesis().ok_or_else(|| say("rotate.no_network", &[]))?;
    let epoch = epoch_at(unix_now(), home.settings().map_err(|e| io_error(&home.dir, &e))?.net);
    let to = backup.filter(|_| !retire).map(|b| b.seed(epoch));
    let (record, local) = rotation_record(key, &inc, epoch, &genesis, BASE_RULE, to).ok_or_else(|| say("backup.other", &[&id.text()]))?;
    let seed = match local {
        Some((l, marks)) => {
            let batch = inc.leaf_at(epoch).map_or(0, |at| at.batch);
            engine.journal_mut().put(&Local::chain_key(&id, batch), &marks);
            l.seed().clone()
        }
        None => first.seed.clone(),
    };
    drop(engine);
    home.replace_identity(&first.file, &seed, &inc, &record).map_err(|e| io_error(&first.file, &e))?;
    Ok(say(if retire { "retire.done" } else { "rotate.done" }, &[&id.text()]))
}
