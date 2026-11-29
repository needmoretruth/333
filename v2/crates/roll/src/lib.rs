//! The live roll and set reconciliation.
//!
//! The roll is what a node keeps in memory about every member: the identity, two
//! epochs, four positions of records on disk and two attendance counters, sixty
//! bytes. Keys, roots, proofs and signatures stay on disk and are read when needed
//! (owner, B33: per-node memory extremely small).
//!
//! Set reconciliation is how records spread: two nodes find the records one has and
//! the other lacks with a rateless invertible Bloom lookup table (Yang, Gilad and
//! Alizadeh, SIGCOMM 2024). The traffic grows with the difference, not with the set,
//! and neither side keeps per-peer state between exchanges.

#![no_std]
#![forbid(unsafe_code)]
#![cfg_attr(test, allow(clippy::unwrap_used, clippy::expect_used, clippy::indexing_slicing, clippy::panic))]

extern crate alloc;

mod member;
mod riblt;

pub use member::{Member, NONE, Roll};
pub use riblt::{Decoder, checksum, symbols};
