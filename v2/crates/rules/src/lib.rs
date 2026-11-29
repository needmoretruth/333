//! The rules of 333 v2, as pure functions of plain values.
//!
//! Everything a node decides about who counts is here, so that every node decides
//! it the same way from the same records: when an epoch begins, who is on the live
//! roll, who verifies whom, what a set of attestations means, and when a new rule
//! switches on. No state, no I/O.

#![no_std]
#![forbid(unsafe_code)]
#![cfg_attr(test, allow(clippy::unwrap_used, clippy::expect_used, clippy::indexing_slicing, clippy::panic))]

extern crate alloc;

mod draw;
mod eligible;
mod epoch;
mod table;
mod verdict;

pub use draw::{DRAWN, REACH, Ring, aim, point};
pub use epoch::{
    ATTENDANCE_WINDOW, BUCKET, EXTINCTION_YEARS, LIVE_WINDOW, MAIN_EPOCH_SECONDS, NOVICE, SETTLE, YEAR_SECONDS, bucket, candidate,
    epoch_at, epoch_start, extinction_at, live_better, settled,
};
pub use table::{BASE_RULE, RULES, Rule, Rules, known};
pub use verdict::{ABSENT_QUORUM, Tally, Verdict, can_meet, qualified};
pub use eligible::{FRESH, Standing, VERIFIER_AGE, aged, eligible};
