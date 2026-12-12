//! `333-nano restore`: runs the identity of a lost node folder again from its
//! backup alone (spec/stable.md 4.3).
//!
//! The home starts with no identity. A node runs in the background without one
//! and watches the network like any newcomer until it holds every document the
//! backup committed to (`n333_engine::Sought`): the identity's nodes, under the
//! names their crossings made. Then the backup moves each of them to a new key
//! generation, exactly as `333-nano rotate` does, and the home runs them all:
//! a copy of the lost folder holds the old seed and falls quiet as nodes hear
//! of the move. An identity whose first document is of version 1 has nothing
//! beyond its seed that moves it: it runs again on the backup's first seed, and
//! the user is told a copy still runs it too.
//!
//! The backup stays in this process's memory only, as with `rotate`.

use crate::catalog::say;
use crate::{io_error, life, recover};
use n333_crypto::Backup;
use n333_engine::{Journal, Local, Order, Owner, Sought, recovery_record};
use n333_rules::{BASE_RULE, epoch_at};
use n333_run_std::{Home, open, save_roots, unix_now, write_identity};
use n333_wire::Inception;
use std::time::{Duration, Instant};

/// How long the node looks at most: a newcomer fills its watch from its first
/// contacts within moments of reaching them (spec/stable.md 7.5, Answers).
const LIMIT: Duration = Duration::from_secs(600);

/// How long what it found stays the same before it is taken as all: the other
/// nodes and the newest records of the identity come with the same
/// reconciliations, seconds apart.
const SETTLE: Duration = Duration::from_secs(30);

/// `restore`: `added` is what adding the `--with` modules said.
pub(crate) fn restore(home: &Home, added: String) -> Result<String, String> {
    let typed = recover::ask_line(&say("backup.ask", &[]))?;
    let backup = n333_wire::parse_backup(&typed).map(Backup::from_bytes).ok_or_else(|| say("backup.bad", &[]))?;
    let sought = Sought::of(&backup);
    let found = look(home, &sought)?;
    if found.is_empty() {
        return Err(say("restore.not_found", &[]));
    }
    let done = write(home, &backup, &sought, found)?;
    Ok(format!("{done}{added}"))
}

/// Runs a node without an identity until it holds the documents `sought`
/// names and they stayed the same for [`SETTLE`], then stops it.
fn look(home: &Home, sought: &Sought) -> Result<Vec<(Inception, u8)>, String> {
    let until = unix_now() + LIMIT.as_secs();
    life::spawn(home, &["seek", &until.to_string()])?;
    eprintln!("{}", say("restore.looking", &[]));
    let request = format!("seek {}", sought.to_text());
    let (started, mut changed) = (Instant::now(), Instant::now());
    let mut found: Vec<(Inception, u8)> = Vec::new();
    while started.elapsed() < LIMIT {
        std::thread::sleep(Duration::from_secs(1));
        // A node that ended by itself (its time ran out) answers nothing.
        let Some(lines) = life::ask(home, &request) else { break };
        let now = documents(&lines);
        if now != found {
            found = now;
            changed = Instant::now();
            if !found.is_empty() {
                eprintln!("{}", say("restore.found", &[&found.len().to_string()]));
            }
        }
        if !found.is_empty() && changed.elapsed() >= SETTLE {
            break;
        }
    }
    let _ = life::ask(home, "stop");
    life::wait_gone(home);
    // The node removes its socket as it ends; its journal is free after.
    for _ in 0..50 {
        if !home.control().exists() {
            break;
        }
        std::thread::sleep(Duration::from_millis(100));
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
/// identity files (the home has none); returns what to tell the user.
fn write(home: &Home, backup: &Backup, sought: &Sought, found: Vec<(Inception, u8)>) -> Result<String, String> {
    let mut engine = open(home).map_err(|e| io_error(&home.dir, &e))?;
    let genesis = engine.genesis().ok_or_else(|| say("rotate.no_network", &[]))?;
    let epoch = epoch_at(unix_now(), home.settings().map_err(|e| io_error(&home.dir, &e))?.net);
    let suite = engine.suite_at(epoch);
    let first = backup.seed(0);
    // An identity of version 1 has nothing that moves it but its own key: its
    // nodes run again on the first seed, unmoved (spec/stable.md 4.3).
    let unmoved = found.iter().any(|(d, _)| sought.owner(d) == Some(Owner::VersionOne));
    let generation = found.iter().map(|(_, g)| *g).max().unwrap_or(0).saturating_add(1);
    let mut files = Vec::new();
    for (inc, _) in &found {
        let other = || say("backup.other", &[&inc.identity().text()]);
        let batch = inc.leaf_at(epoch).map_or(0, |at| at.batch);
        if unmoved {
            let local = Local::open(first.clone(), *inc).ok_or_else(other)?;
            let (_, marks) = local.build_batch(batch).ok_or_else(other)?;
            engine.journal_mut().put(&Local::chain_key(&inc.identity(), batch), &marks.to_bytes());
            files.push((first.clone(), *inc, None, Vec::new()));
            continue;
        }
        let secret = match sought.owner(inc) {
            Some(Owner::FirstSeed) => Backup::from_bytes(*first.as_bytes()),
            _ => backup.clone(),
        };
        let recovery = inc.recovery.ok_or_else(other)?;
        let order = Order { inception: inc, recovery: &recovery, generation: Some(generation), suite, epoch, genesis: &genesis, rule: BASE_RULE };
        let (record, local) = recovery_record(&secret, &order).ok_or_else(other)?;
        let (local, marks) = local.ok_or_else(other)?;
        engine.journal_mut().put(&Local::chain_key(&inc.identity(), batch), &marks);
        files.push((local.seed().clone(), *inc, local.roots().cloned(), record));
    }
    drop(engine);
    let dir = home.dir.join("identities");
    std::fs::create_dir_all(&dir).map_err(|e| io_error(&dir, &e))?;
    for (n, (seed, inc, roots, record)) in files.iter().enumerate() {
        let file = dir.join(n.to_string());
        if let Some(roots) = roots {
            save_roots(&file, roots).map_err(|e| io_error(&file, &e))?;
        }
        write_identity(&file, seed, inc, record).map_err(|e| io_error(&file, &e))?;
    }
    let name = found.first().map(|(d, _)| d.identity().text()).unwrap_or_default();
    Ok(say(if unmoved { "restore.done_kept" } else { "restore.done" }, &[&name, &found.len().to_string()]))
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;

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
