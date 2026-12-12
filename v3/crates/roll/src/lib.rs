//! The watch table, the observation record and set reconciliation.
//!
//! The watch table is what a node keeps in memory about each identity it watches,
//! at most K of them (design 2.4): the identity, its seen period, where its records
//! are on disk, and one bit per epoch of the attendance window for the epochs this
//! node counted it present in, and the newest presence-chain value it checked.
//! 144 bytes an identity; keys, documents and signatures stay on disk (owner,
//! B33: per-node memory extremely small). The table's snapshot is the node's
//! observation record, evidence for itself only.
//!
//! Set reconciliation is how records spread: two nodes find the records one has and
//! the other lacks with a rateless invertible Bloom lookup table (Yang, Gilad and
//! Alizadeh, SIGCOMM 2024). The traffic grows with the difference, not with the set,
//! and neither side keeps per-peer state between exchanges.

#![no_std]
#![forbid(unsafe_code)]
#![cfg_attr(test, allow(clippy::unwrap_used, clippy::expect_used, clippy::indexing_slicing, clippy::panic))]

extern crate alloc;

mod riblt;
mod sample;
mod watch;
mod window;

pub use riblt::{Decoder, checksum, symbols};
pub use sample::{Admit, Estimate};
pub use watch::{Entry, NONE, Watch};
pub use window::Window;
