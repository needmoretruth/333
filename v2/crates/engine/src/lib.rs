//! The 333 v2 node as a state machine without I/O.
//!
//! The runtime gives it the time, connection events and frames; it gives back
//! commands (connect, send, close, log). Storage is a trait, randomness and the
//! signature scheme are a trait. So the same engine runs in the nano binary on
//! tokio, in tests on a virtual clock with hundreds of epochs in seconds, and later
//! on a microcontroller or in a browser, unchanged.
//!
//! Each epoch, for each local identity on the roll: present itself to the
//! verifiers within reach (dialling them, or being asked by those behind a router),
//! take the presences of the provers it is within reach of, and as the next epoch
//! begins sign one witness over all of them with a testimony per prover. Records
//! travel by set reconciliation. Two epochs later, judge the epoch.

#![no_std]
#![forbid(unsafe_code)]
#![cfg_attr(test, allow(clippy::unwrap_used, clippy::expect_used, clippy::indexing_slicing, clippy::panic))]

extern crate alloc;

mod accept;
mod command;
mod conn;
mod engine;
mod join;
mod journal;
mod load;
mod local;
mod platform;
pub mod policy;
mod recon;
mod schedule;
mod settle;
mod status;
mod witness;

pub use command::{Command, ConnId, Event};
pub use engine::{Config, Engine};
pub use join::ENROLL_PER_EPOCH;
pub use journal::{Journal, Log, MemJournal};
pub use local::Local;
pub use platform::Platform;
pub use status::{MemberStatus, Status};
