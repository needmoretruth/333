//! Bytes per identity per year of each archive file, measured on the real
//! formats over a population with the attendance patterns a network has, so the
//! design's figures (D-115, D-118) can be checked at a size a lab cannot run:
//! `cargo test -p n333-mod-archive --release sizes -- --ignored --nocapture`.

#![allow(clippy::unwrap_used, clippy::expect_used, clippy::indexing_slicing, clippy::cast_precision_loss)]

use crate::format::{DocumentFile, IdentityFile, ValueFile, half_file, on_file, put};
use crate::store::{Bits, View, WINDOW};
use std::collections::BTreeMap;

/// Main-network epochs in a year (365.25 days of 19,980 seconds).
const EPOCHS_A_YEAR: f64 = 31_557_600.0 / 19_980.0;

/// A small deterministic generator, so two runs measure the same population.
struct Rng(u64);

impl Rng {
    fn next(&mut self) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0
    }
    fn below(&mut self, n: u64) -> u64 {
        self.next() % n
    }
}

fn set(b: &mut Bits, i: u64) {
    b[(i / 64) as usize] |= 1 << (i % 64);
}

/// One identity's window: always on (60 %), on part of each day (20 %, a phone
/// that sleeps: on and off change over a hundred times), on with a few outages
/// (10 %), or arriving or leaving within the window (10 %). Watched every epoch
/// it existed. One in twenty has a second view that missed one epoch.
fn identity(r: &mut Rng) -> Vec<View> {
    let (mut present, mut watched) = ([0u64; 6], [0u64; 6]);
    let kind = r.below(100);
    let (from, to) = if kind >= 90 { if r.below(2) == 0 { (r.below(WINDOW), WINDOW) } else { (0, r.below(WINDOW)) } } else { (0, WINDOW) };
    let outages: Vec<u64> = (0..1 + r.below(4)).map(|_| r.below(WINDOW)).collect();
    let phase = r.below(4);
    for e in from..to {
        set(&mut watched, e);
        let on = match kind {
            0..60 | 90.. => true,
            60..80 => (e + phase) % 4 < 2 + u64::from(r.below(3) == 0),
            _ => !outages.iter().any(|o| e >= *o && e < o + 2),
        };
        if on {
            set(&mut present, e);
        }
    }
    let mut views = vec![View { sources: vec![0, 1, 2], present, watched }];
    if r.below(20) == 0 {
        let miss = from + r.below((to - from).max(1));
        let mut other = views[0].clone();
        other.present[(miss / 64) as usize] ^= 1 << (miss % 64);
        views[0].sources = vec![0, 1];
        other.sources = vec![2];
        views.push(other);
    }
    views
}

#[test]
#[ignore = "a measurement: about a minute in release"]
fn sizes_per_identity_per_year() {
    let n: u32 = 100_000;
    let dir = std::env::temp_dir().join(format!("n333-archive-sizes-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let mut r = Rng(0x333);
    let rows: BTreeMap<u32, Vec<View>> = (0..n).map(|i| (i, identity(&mut r))).collect();
    let windows_a_year = EPOCHS_A_YEAR / WINDOW as f64;
    let per = |bytes: u64| bytes as f64 / f64::from(n);
    let half = put(&dir, "half-0.zst", &half_file(0, &rows), 19).unwrap();
    let on = put(&dir, "on-0.zst", &on_file(0, &rows), 19).unwrap();
    // Numbers are given as identities are first seen: epochs mostly rise. Four
    // in five newest values are of the newest epoch, the rest older.
    let prefixes: Vec<[u8; 16]> = (0..n).map(|_| [0u8; 16].map(|_| r.next() as u8)).collect();
    let first: Vec<u64> = (0..u64::from(n)).map(|i| 88_000_000 + i * 333 / u64::from(n) + r.below(3)).collect();
    let ids = put(&dir, "identities.zst", &IdentityFile::of(&prefixes, &first), 9).unwrap();
    let docs: Vec<Vec<u8>> = (0..n).map(|_| (0..146).map(|_| r.next() as u8).collect()).collect();
    let docs = put(&dir, "documents.zst", &DocumentFile { docs }, 9).unwrap();
    let values = put(
        &dir,
        "values.zst",
        &ValueFile::of(
            &(0..n).map(|_| Some((88_000_333 - if r.below(5) == 0 { r.below(333) } else { 0 }, [0u8; 32].map(|_| r.next() as u8)))).collect::<Vec<_>>(),
        ),
        9,
    )
    .unwrap();
    let year = |w: u64| per(w) * windows_a_year;
    n333_modkit::outln!("SIZE half {:.2} B/identity/year ({:.2} GB/year at 1e8)", year(half), year(half) * 1e8 / 1e9);
    n333_modkit::outln!("SIZE on-bits {:.2} B/identity/year ({:.2} GB/year at 1e8)", year(on), year(on) * 1e8 / 1e9);
    n333_modkit::outln!("SIZE identities {:.2} B/identity once ({:.2} GB at 1e8)", per(ids), per(ids) * 1e8 / 1e9);
    n333_modkit::outln!("SIZE documents {:.2} B/identity once ({:.2} GB at 1e8)", per(docs), per(docs) * 1e8 / 1e9);
    n333_modkit::outln!("SIZE values {:.2} B/identity, not growing ({:.2} GB at 1e8)", per(values), per(values) * 1e8 / 1e9);
    // Chain: a head an epoch with its sample proof, a signature every fourth.
    n333_modkit::outln!("SIZE chain about {:.1} MB/year, the same at any population", EPOCHS_A_YEAR * (100.0 + 29_792.0 / 4.0) / 1e6);
    let _ = std::fs::remove_dir_all(&dir);
    assert!(year(half) < year(on));
}
