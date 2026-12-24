//! Messages (spec/messages.md): what a person writes to a name, locked so that
//! only that name opens it, and what is written to everybody.
//!
//! FROZEN with version 1 of each item: the bytes of a card, of a day's keys, of a
//! letter and of a post, how a letter is locked, how an item gets its id and its
//! work, and what nodes that carry them say to each other. Every item starts with
//! its version, so a later way of locking or signing is a new number and an older
//! node leaves it alone.
//!
//! No randomness and no clock here: the module that carries gives both.

#![no_std]
#![forbid(unsafe_code)]
#![cfg_attr(test, allow(clippy::unwrap_used, clippy::expect_used, clippy::indexing_slicing, clippy::panic))]

extern crate alloc;

mod card;
mod item;
mod lock;
mod post;
mod say;
pub mod vector;
mod work;

pub use card::{Card, CardSecret, DaySecret, Keys, SIGNATURE_LEN};
pub use item::{Class, ItemId, NONCE_LEN, id, place, set_nonce, work_of};
pub use lock::{Inside, LOCKED_OVER, Letter, PARTS_MAX, SIZES, Slot, is_kind, lock, room};
pub use n333_seal::Rng;
pub use post::{POST_TEXT, Post};
pub use say::{NEAR_MAX, NEWS_MAX, New, Say, WANT_MAX};
pub use work::Worker;

/// The version of every item this crate makes and reads (FROZEN: 1).
pub const VERSION: u8 = 1;

/// Seconds of a day, by which items age.
pub const DAY: u64 = 86_400;

/// How many days a letter or a post is carried (FROZEN v1).
pub const LETTER_DAYS: u32 = 30;

/// How many days a name's card and keys are carried after the day they state
/// (FROZEN v1): a computer off for half a year still gets its letters.
pub const KEYS_DAYS: u32 = 180;

/// The day of a unix time.
#[must_use]
pub fn day(now: u64) -> u32 {
    u32::try_from(now / DAY).unwrap_or(u32::MAX)
}

/// Whether an item stating `day` is carried on `today`: at most one day ahead (a
/// clock that runs fast), at most `days` old.
#[must_use]
pub const fn in_time(day: u32, today: u32, days: u32) -> bool {
    day <= today.saturating_add(1) && day.saturating_add(days) >= today
}
