//! The rules of 333 v2, as pure functions of plain values.
//!
//! A node counts by its own reception (design section 2.3): it counts an identity
//! present in an epoch when it received that identity's leaf of the epoch itself,
//! while its own clock was in that epoch or the next; absent only when it was
//! watching the identity and received nothing in that time; excluded otherwise.
//! No other node's word decides anything, and no record of anybody's absence
//! exists. Here are those rules, the epochs they run on and the rule numbers. No
//! state, no I/O.

#![no_std]
#![forbid(unsafe_code)]
#![cfg_attr(test, allow(clippy::unwrap_used, clippy::expect_used, clippy::indexing_slicing, clippy::panic))]

mod count;
mod epoch;
mod sample;
mod version;

pub use count::{Mark, mark, received_in_time, standing};
pub use epoch::{
    ATTENDANCE_WINDOW, EXTINCTION_YEARS, FIRST_DAY, MAIN_EPOCH_SECONDS, RECEIVE_WINDOW, YEAR_SECONDS, closes, epoch_at, epoch_start, extinction_at,
};
pub use sample::{RECORD_LIFE, RESIGN_AGE, alive, distance, estimate, fresh};
pub use version::{BASE_RULE, KNOWN, known};
