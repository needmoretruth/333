//! The record of this node's own prayers, in the file `prayers` of its home:
//! which of them other nodes took, when, and how many took each. The engine
//! keeps only whether a leaf counted in each of the last 333 epochs
//! (`n333_roll::Window`) and how many took the one of now, so without this file
//! nobody could tell its user when a prayer went out and that it arrived.
//!
//! One line a prayer: `epoch seconds nodes` (the epoch, when the first node
//! took it in unix seconds, how many took it). A later line of the same epoch
//! replaces the earlier one. `nodes` 0 is a prayer from before this file. It
//! stays in the home; no other node is sent it and no rule reads it.

use std::fs;
use std::io::Write as _;
use std::path::{Path, PathBuf};

/// One prayer that went out.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Prayer {
    /// Its epoch.
    pub epoch: u64,
    /// When the first node took it (unix seconds).
    pub at: u64,
    /// How many nodes took it; 0 when it was sent before the record began.
    pub nodes: u64,
}

/// Where the record of the home `dir` is.
#[must_use]
pub fn path(dir: &Path) -> PathBuf {
    dir.join("prayers")
}

fn line(p: &Prayer) -> String {
    format!("{} {} {}\n", p.epoch, p.at, p.nodes)
}

fn parse(text: &str) -> Vec<Prayer> {
    let mut all = std::collections::BTreeMap::new();
    for l in text.lines() {
        let mut n = l.split_whitespace().map(str::parse::<u64>);
        if let (Some(Ok(epoch)), Some(Ok(at)), Some(Ok(nodes)), None) = (n.next(), n.next(), n.next(), n.next()) {
            all.insert(epoch, Prayer { epoch, at, nodes });
        }
    }
    all.into_values().collect()
}

/// The prayers the home `dir` has on record, oldest first.
#[must_use]
pub fn read(dir: &Path) -> Vec<Prayer> {
    fs::read_to_string(path(dir)).map(|t| parse(&t)).unwrap_or_default()
}

/// The record as the running node writes it.
#[derive(Debug)]
pub struct Record {
    path: PathBuf,
    last: Option<Prayer>,
}

impl Record {
    /// Opens the record of `dir`. A home without one gets it, from `past`: the
    /// epochs (of `net` seconds) this node knows it prayed in.
    pub fn open(dir: &Path, net: u64, past: impl FnOnce() -> Vec<u64>) -> Self {
        let path = path(dir);
        let known = match fs::read_to_string(&path) {
            Ok(text) => {
                let all = parse(&text);
                // Lines replaced since: written once, so the file stays one line a prayer.
                if text.lines().count() > all.len() {
                    write_whole(&path, &all);
                }
                all
            }
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
                let all: Vec<Prayer> = past().into_iter().map(|epoch| Prayer { epoch, at: epoch.saturating_mul(net), nodes: 0 }).collect();
                write_whole(&path, &all);
                all
            }
            Err(_) => Vec::new(),
        };
        Self { path, last: known.last().copied() }
    }

    /// Notes that `now_took` nodes took the prayer of `epoch` so far and
    /// `before` the one of the epoch before. Writes when a prayer is first
    /// taken, when twice as many took it, and its whole count once its epoch is over.
    pub fn note(&mut self, epoch: u64, now: u64, now_took: usize, before: usize) {
        let whole = u64::try_from(before).unwrap_or(u64::MAX);
        if let Some(p) = self.last.filter(|p| p.epoch + 1 == epoch && whole > p.nodes) {
            self.add(Prayer { nodes: whole, ..p });
        }
        let took = u64::try_from(now_took).unwrap_or(u64::MAX);
        match self.last.filter(|p| p.epoch == epoch) {
            _ if took == 0 => {}
            Some(p) if took >= p.nodes.saturating_mul(2).max(1) => self.add(Prayer { nodes: took, ..p }),
            Some(_) => {}
            None => self.add(Prayer { epoch, at: now, nodes: took }),
        }
    }

    fn add(&mut self, p: Prayer) {
        self.last = Some(p);
        // A record that cannot be written costs the user a light on the screen, never the node.
        let _ = fs::OpenOptions::new().append(true).create(true).open(&self.path).and_then(|mut f| f.write_all(line(&p).as_bytes()));
    }
}

fn write_whole(path: &Path, all: &[Prayer]) {
    let next = path.with_extension("new");
    let text: String = all.iter().map(line).collect();
    let _ = fs::write(&next, text).and_then(|()| fs::rename(&next, path));
}

#[cfg(test)]
mod tests {
    use super::*;

    fn home(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("n333-prayers-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        let _ = fs::create_dir_all(&dir);
        dir
    }

    #[test]
    fn a_prayer_is_kept_once_with_when_it_arrived_and_its_whole_count() {
        let dir = home("kept");
        let mut r = Record::open(&dir, 60, Vec::new);
        r.note(100, 6000, 0, 0);
        assert!(read(&dir).is_empty(), "nobody took it yet");
        r.note(100, 6003, 1, 0);
        r.note(100, 6009, 3, 0);
        r.note(101, 6060, 0, 4);
        r.note(101, 6061, 0, 4);
        r.note(102, 6125, 2, 0);
        let kept = [Prayer { epoch: 100, at: 6003, nodes: 4 }, Prayer { epoch: 102, at: 6125, nodes: 2 }];
        assert_eq!(read(&dir), kept);
        // Started again in the same epoch: the count begins anew, the record stays.
        let mut r = Record::open(&dir, 60, || vec![1]);
        r.note(102, 6130, 1, 0);
        assert_eq!(read(&dir), kept);
        assert_eq!(fs::read_to_string(path(&dir)).map(|t| t.lines().count()).ok(), Some(2), "one line a prayer");
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_node_older_than_the_record_brings_the_epochs_it_knows() {
        let dir = home("older");
        Record::open(&dir, 60, || vec![7, 9]);
        assert_eq!(read(&dir), [Prayer { epoch: 7, at: 420, nodes: 0 }, Prayer { epoch: 9, at: 540, nodes: 0 }]);
        let _ = fs::remove_dir_all(&dir);
    }
}
