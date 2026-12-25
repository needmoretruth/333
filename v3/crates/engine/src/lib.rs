//! The 333 v3 node as a state machine without I/O.
//!
//! The runtime gives it the time, connection events and frames; it gives back
//! commands (connect, send, close, log). Storage is a trait, randomness and the
//! signature scheme are a trait. So the same engine runs in the nano binary on
//! tokio, in tests on a virtual clock with hundreds of epochs in seconds, and later
//! on a microcontroller or in a browser, unchanged.
//!
//! Each epoch, each local identity reveals its leaf: pushed whole to a few nodes,
//! and sent to whoever pulls it here. The node pulls the leaves it lacks of the
//! identities it watches (at most K) and checks each against the last value it
//! holds, one hash an epoch. A leaf received while this node's clock is in its epoch or the next counts
//! that identity present (rule C1); nobody's word decides anything. Records travel
//! by set reconciliation.

#![no_std]
#![forbid(unsafe_code)]
#![cfg_attr(test, allow(clippy::unwrap_used, clippy::expect_used, clippy::indexing_slicing, clippy::panic))]

extern crate alloc;

mod accept;
mod ahead;
mod answer;
mod apart;
mod check;
mod command;
mod config;
mod conn;
mod contact;
mod cross;
mod crossing;
mod door;
mod drawing;
mod engine;
mod entry;
mod errand;
mod find;
mod gather;
mod guest;
mod held;
mod journal;
mod keep;
mod leaf;
mod load;
mod local;
mod making;
mod moved;
mod nodes;
mod outbox;
mod platform;
mod pledge;
pub mod policy;
mod prune;
mod raise;
mod reach;
mod recon;
mod recover;
mod rename;
mod restore;
mod rotate;
mod schedule;
mod serve;
mod share;
mod status;
mod tag;
mod take;
mod told;
mod took;
mod unnamed;

pub use accept::PENDING_BYTES;
pub use ahead::{Ahead, Named, Unmade};
pub use answer::{JOIN_BYTES, answer_node, answer_source};
pub use apart::{Done, Job};
pub use command::{Command, ConnId, Event, Seal};
pub use contact::JoinFailure;
pub use crossing::{Move, crossing_record, crossing_with, move_record, move_with};
pub use drawing::Drawn;
pub use engine::{Config, Engine, HISTORY_STANDARD, RELEASED_SWITCH, Switch, WATCH_PC, WATCH_SMALL};
pub use entry::Source;
pub use find::FOUND_PEERS;
pub use guest::{Prayer, Unprayed};
pub use held::Held;
pub use journal::{Journal, Log, MemJournal};
pub use local::{Local, Pledge, Unnamed};
pub use making::{Making, Ready, next_move};
pub use outbox::FRAME_BYTES;
pub use platform::Platform;
pub use pledge::Pledges;
pub use raise::{FRESH, LEAD, raised_switch, stored_switch};
pub use recover::{KeySign, Made, Order, deterministic, recovery_record, recovery_with};
pub use rename::{Rename, rename_record, rename_with};
pub use restore::{Owner, Sought};
pub use serve::Served;
pub use share::{ESTABLISHED, FRESH_NODE, MIN_CHARGE, PROOF_CHECKS, SERVE_NODE, SERVE_PEER, SERVE_SOURCE};
pub use status::{IdentityStatus, Status};
pub use tag::Spread;
