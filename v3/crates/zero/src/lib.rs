//! 333 nano zero's shared parts: what the board and the computer that sets it up
//! must agree on, kept apart from the chip so that it is tested on the computer.
//!
//! The board (`v3/firmware`) runs the same engine as `333-nano`; only the edges
//! differ, and the edges that are not the chip's registers live here:
//!
//! - [`cable`]: the lines on the USB cable. The computer's `333-nano esp32`
//!   puts settings and an identity in over them, and a board set to dial over
//!   the cable has its connections carried there too.
//! - [`link`]: one dialled connection's bytes, plain or sealed (a board on
//!   Wi-Fi dials over its owner's home line, and seals as `333-nano` does).
//! - [`ahead`]: the address records the computer signs ahead for a board.
//! - [`frames`]: frames read a piece at a time, and a frame of many records
//!   split into single records, so a 2 MB frame never sits whole in the board's
//!   300 KB of memory (design 6.2: records are taken one at a time).
//! - [`journal`]: the engine's [`n333_engine::Journal`] on raw NOR flash, in
//!   64 KB blocks ([`flash`]) that are copied forward and erased when it fills.
//! - [`settings`]: what the board keeps besides its journal.
//! - [`lab`]: which addresses a board may dial.
//! - [`panel`] and [`views`]: the picture on the board's OLED (the screen
//!   module, a firmware feature), drawn here so that the computer renders the
//!   same one (the screen tests write PNGs); [`lang`]: language packs for it.
//!
//! No randomness, no clock, no I/O of its own, like the engine: the firmware
//! hands in flash, time and bytes.

#![no_std]

extern crate alloc;
#[cfg(test)]
extern crate std;

pub mod ahead;
pub mod board;
pub mod cable;
mod candles;
pub mod crossing;
pub mod flash;
pub mod frames;
pub mod hangul;
pub mod journal;
pub mod lab;
pub mod lang;
pub mod link;
pub mod panel;
pub mod settings;
pub mod views;
#[cfg(test)]
mod views_tests;

pub use flash::{BLOCK, Flash, MemFlash};
pub use journal::FlashJournal;
pub use settings::Settings;
