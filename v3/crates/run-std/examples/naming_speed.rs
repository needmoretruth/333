//! Measures how fast this machine searches for names with more threes
//! (spec/stable.md 4.4): names a second on one thread and on all, then a real
//! search for each count given (`naming_speed 6 9`), timed, and the time the
//! measured speed gives for 12 to 18 threes.
//!
//! `cargo run --release -p n333-run-std --example naming_speed -- [--threads N] 6 9`
//! (`--threads 1` with no counts: a short measure on a machine in use).

#![allow(clippy::print_stdout, clippy::print_stderr, reason = "a tool of this repository, not a program people run")]

use n333_crypto::{Backup, Suite};
use n333_engine::Local;
use n333_run_std::naming::{self, How};
use std::sync::atomic::AtomicBool;
use std::time::Instant;

fn span(s: f64) -> String {
    match s {
        s if s < 120.0 => format!("{s:.1} s"),
        s if s < 7200.0 => format!("{:.1} min", s / 60.0),
        s if s < 172_800.0 => format!("{:.1} h", s / 3600.0),
        s if s < 63_115_200.0 => format!("{:.1} days", s / 86_400.0),
        s => format!("{:.1} years", s / 31_557_600.0),
    }
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let given = args.iter().position(|a| a == "--threads").and_then(|i| args.get(i + 1)?.parse::<usize>().ok());
    let all = given.unwrap_or_else(naming::threads);
    // Three takes of each, the best kept: the machine may be busy.
    let best = |t: usize| (0..3).map(|_| naming::rate(t)).fold(0.0, f64::max);
    let (one, many) = (best(1), best(all));
    println!("names a second: one thread {one:.0}, {all} threads {many:.0}");
    let counts = args.iter().enumerate().filter(|(i, _)| *i == 0 || args.get(i - 1).is_none_or(|p| p != "--threads")).filter_map(|(_, a)| a.parse::<u8>().ok());
    for want in counts {
        let seed: [u8; 32] = std::array::from_fn(|i| u8::try_from(i).unwrap_or(0) ^ want);
        let unnamed = Local::unnamed_from(&Backup::from_bytes(seed), 1, 16, Suite::One);
        let t = Instant::now();
        let stop = AtomicBool::new(false);
        let found = naming::search(&unnamed, 1, want, None, How { threads: all, pace: 1.0 }, &stop, &mut |_| {});
        let took = t.elapsed().as_secs_f64();
        let Some(n) = found else { continue };
        let (local, _) = unnamed.named(Some(n.nonce)).unwrap_or_else(|| std::process::exit(1));
        #[allow(clippy::cast_precision_loss, reason = "a count shown")]
        let tried = n.upto as f64;
        println!(
            "{want} threes: {} in {} ({tried:.3e} names tried, expected {}) name {} hash {}",
            local.id.threes(),
            span(took),
            span(naming::expected_seconds(want, many)),
            local.id.text(),
            local.id.0.iter().map(|b| format!("{b:02x}")).collect::<String>()
        );
    }
    for want in [12u8, 15, 18] {
        println!(
            "{want} threes: expected {} on {all} threads, {} on one",
            span(naming::expected_seconds(want, many)),
            span(naming::expected_seconds(want, one))
        );
    }
}
