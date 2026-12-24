//! The file journal lets go of what the engine no longer refers to: kept records
//! keep their positions while it is open, the file shrinks, and a process killed
//! in the middle of a compaction leaves a log that opens whole.

#![allow(clippy::print_stdout, clippy::print_stderr, reason = "a tool of this repository, not a program people run")]
#![allow(clippy::unwrap_used, clippy::indexing_slicing, missing_docs)]

use n333_engine::{Journal, Log};
use n333_store_fs::FsJournal;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

fn dir(name: &str) -> PathBuf {
    let d = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join(name);
    let _ = std::fs::remove_dir_all(&d);
    d
}

fn len(d: &Path, name: &str) -> u64 {
    std::fs::metadata(d.join(name)).map_or(0, |m| m.len())
}

/// A record of about an address record's size that says whether it is whole:
/// its number, then bytes that follow from the number.
fn record(n: u64) -> Vec<u8> {
    let mut out = n.to_be_bytes().to_vec();
    out.extend((0..30_000u64).map(|i| (n.wrapping_mul(31).wrapping_add(i) % 251) as u8));
    out
}

fn number_if_whole(bytes: &[u8]) -> Option<u64> {
    let n = u64::from_be_bytes(bytes.get(..8)?.try_into().ok()?);
    (record(n) == bytes).then_some(n)
}

#[test]
fn kept_records_keep_their_positions_and_the_file_shrinks() {
    let d = dir("compact-keep");
    let mut j = FsJournal::open(&d).unwrap();
    for n in 0..8 {
        assert_eq!(j.append(Log::Address, &record(n)), Some(u32::try_from(n).unwrap()));
    }
    let full = len(&d, "address.log");
    // One of eight let go: under a quarter, the file is left as it is.
    j.keep(Log::Address, &[0, 1, 2, 3, 4, 5, 6]);
    assert_eq!(len(&d, "address.log"), full);
    assert_eq!(j.read(Log::Address, 7), None);
    // Five of eight let go: the file holds the three kept.
    j.keep(Log::Address, &[2, 5, 6]);
    j.compacted();
    assert_eq!(len(&d, "address.log"), full / 8 * 3);
    assert_eq!(j.file_len(Log::Address), full / 8 * 3);
    assert_eq!(j.positions(Log::Address), vec![2, 5, 6]);
    for at in [2, 5, 6] {
        assert_eq!(number_if_whole(&j.read(Log::Address, at).unwrap()), Some(u64::from(at)));
        assert_eq!(j.size(Log::Address, at), Some(30_008));
    }
    // Appends go on after the highest position, and land after the kept ones.
    assert_eq!(j.append(Log::Address, &record(8)), Some(8));
    assert_eq!(number_if_whole(&j.read(Log::Address, 8).unwrap()), Some(8));
    // Nothing kept: the file goes.
    j.keep(Log::Address, &[]);
    assert_eq!(j.positions(Log::Address), Vec::<u32>::new());
    assert!(!d.join("address.log").exists());
    assert_eq!(j.append(Log::Address, &record(9)), Some(9));
    drop(j);
    // Reopened, the positions are counted again from the file.
    let j = FsJournal::open(&d).unwrap();
    assert_eq!(j.positions(Log::Address), vec![0]);
    assert_eq!(number_if_whole(&j.read(Log::Address, 0).unwrap()), Some(9));
}

#[test]
fn records_appended_and_let_go_while_a_copy_is_made_come_out_right() {
    let d = dir("compact-tail");
    let mut j = FsJournal::open(&d).unwrap();
    for n in 0..8 {
        j.append(Log::Address, &record(n)).unwrap();
    }
    // The copy begins on its own thread; the log goes on meanwhile.
    j.keep(Log::Address, &[2, 5, 6]);
    for n in 8..11 {
        j.append(Log::Address, &record(n)).unwrap();
    }
    j.keep(Log::Address, &[2, 6, 8, 9, 10]);
    j.compacted();
    assert_eq!(j.positions(Log::Address), vec![2, 6, 8, 9, 10]);
    for at in [2, 6, 8, 9, 10] {
        assert_eq!(number_if_whole(&j.read(Log::Address, at).unwrap()), Some(u64::from(at)));
    }
    assert_eq!(j.append(Log::Address, &record(11)), Some(11));
    assert_eq!(number_if_whole(&j.read(Log::Address, 11).unwrap()), Some(11));
    drop(j);
    // Reopened: every record kept is whole, in order (one let go during the
    // copy may still be in the file until the next compaction).
    let j = FsJournal::open(&d).unwrap();
    let back: Vec<u64> = j.positions(Log::Address).iter().filter_map(|at| j.read(Log::Address, *at).and_then(|b| number_if_whole(&b))).collect();
    assert!(back == [2, 6, 8, 9, 10, 11] || back == [2, 5, 6, 8, 9, 10, 11], "{back:?}");
}

#[test]
fn a_compaction_left_halfway_is_removed_and_the_log_reads_whole() {
    let d = dir("compact-stray");
    {
        let mut j = FsJournal::open(&d).unwrap();
        for n in 0..3 {
            j.append(Log::Rotation, &record(n)).unwrap();
        }
    }
    std::fs::write(d.join("rotation.log.new"), &record(7)[..100]).unwrap();
    let j = FsJournal::open(&d).unwrap();
    assert!(!d.join("rotation.log.new").exists());
    assert_eq!(j.positions(Log::Rotation), vec![0, 1, 2]);
    assert_eq!(number_if_whole(&j.read(Log::Rotation, 2).unwrap()), Some(2));
}

/// The environment variable that makes [`compactor`] work in that directory.
const CHILD: &str = "N333_COMPACT_CHILD";

/// The process the kill test kills: appends 400 records of 30 KB and lets every
/// other record go, again and again, so a compaction of 6 to 12 MB is always
/// under way or about to be.
#[test]
#[ignore = "the kill test runs it as a child process"]
fn compactor() {
    let Some(d) = std::env::var_os(CHILD).map(PathBuf::from) else { return };
    let mut j = FsJournal::open(&d).unwrap();
    let mut next = j.positions(Log::Address).iter().filter_map(|at| j.read(Log::Address, *at).and_then(|b| number_if_whole(&b))).max().map_or(0, |n| n + 1);
    loop {
        for _ in 0..400 {
            j.append(Log::Address, &record(next)).unwrap();
            next += 1;
        }
        let live: Vec<u32> = j.positions(Log::Address).into_iter().step_by(2).collect();
        j.keep(Log::Address, &live);
    }
}

#[test]
fn a_process_killed_mid_compaction_leaves_a_log_that_opens_whole() {
    let d = dir("compact-kill");
    std::fs::create_dir_all(&d).unwrap();
    let new = d.join("address.log.new");
    let mut caught = 0;
    for round in 0..12u64 {
        let mut child = Command::new(std::env::current_exe().unwrap())
            .args(["--exact", "compactor", "--ignored", "--quiet"])
            .env(CHILD, &d)
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
            .unwrap();
        let t = Instant::now();
        while !new.exists() && t.elapsed() < Duration::from_secs(60) {
            std::thread::sleep(Duration::from_micros(200));
        }
        // From the moment the copy starts to a few milliseconds into it.
        std::thread::sleep(Duration::from_millis(round % 4 * 2));
        child.kill().unwrap();
        child.wait().unwrap();
        caught += usize::from(new.exists());
        let j = FsJournal::open(&d).unwrap();
        assert!(!new.exists(), "round {round}: the partial copy is removed");
        let positions = j.positions(Log::Address);
        assert!(!positions.is_empty(), "round {round}");
        for at in positions {
            assert!(j.read(Log::Address, at).and_then(|b| number_if_whole(&b)).is_some(), "round {round}: record {at} is not whole");
        }
    }
    assert!(caught > 0, "no kill landed while a compaction was copying");
    eprintln!("{caught} of 12 kills landed while the copy was being written");
}
