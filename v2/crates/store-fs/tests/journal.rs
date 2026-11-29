//! The file journal keeps what it was given across reopening, and recovers from a
//! torn append.

#![allow(clippy::unwrap_used, clippy::indexing_slicing, missing_docs)]

use n333_engine::{Journal, Log};
use n333_store_fs::FsJournal;
use std::fs::OpenOptions;
use std::io::Write;
use std::path::PathBuf;

fn dir(name: &str) -> PathBuf {
    let d = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join(name);
    let _ = std::fs::remove_dir_all(&d);
    d
}

#[test]
fn records_and_values_survive_reopening() {
    let d = dir("journal-reopen");
    {
        let mut j = FsJournal::open(&d).unwrap();
        assert_eq!(j.append(Log::Enrollment, b"one"), Some(0));
        assert_eq!(j.append(Log::Enrollment, b"two"), Some(1));
        assert_eq!(j.append(Log::Witness(7), b"w"), Some(0));
        assert_eq!(j.append(Log::Testimony(9), b"t"), Some(0));
        j.put("genesis", b"g");
        j.put("../escape", b"x");
    }
    let mut j = FsJournal::open(&d).unwrap();
    assert_eq!(j.positions(Log::Enrollment), vec![0, 1]);
    assert_eq!(j.read(Log::Enrollment, 1).unwrap(), b"two");
    assert_eq!(j.epochs(), vec![7, 9]);
    assert_eq!(j.get("genesis").unwrap(), b"g");
    assert_eq!(j.get("../escape"), None);
    j.forget(7);
    assert_eq!(j.epochs(), vec![9]);
    j.remove("genesis");
    assert_eq!(j.get("genesis"), None);
}

#[test]
fn a_torn_append_is_cut_off() {
    let d = dir("journal-torn");
    {
        let mut j = FsJournal::open(&d).unwrap();
        j.append(Log::Live, b"whole").unwrap();
    }
    let mut f = OpenOptions::new().append(true).open(d.join("live.log")).unwrap();
    f.write_all(&[0, 0, 0, 9, 1, 2]).unwrap();
    drop(f);
    let mut j = FsJournal::open(&d).unwrap();
    assert_eq!(j.positions(Log::Live), vec![0]);
    assert_eq!(j.append(Log::Live, b"next"), Some(1));
    assert_eq!(j.read(Log::Live, 1).unwrap(), b"next");
}
