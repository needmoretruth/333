//! The presence chain: proving "this identity was alive in that epoch" with hashes only.
//!
//! An identity makes one chain of values per batch from its seed, each value the
//! hash of the next, and publishes the bottom of it (the anchor) in its identity
//! document; later batches' anchors come in signed batch records. Each epoch it
//! reveals the next value up the chain. Anybody checks it by hashing it back down
//! to the value they already hold: one hash for a node that saw the epoch before,
//! the identity's age in hashes for a node that sees it for the first time. Nobody
//! without the seed can go up the chain, so a dead identity can never be made to
//! look alive.
//!
//! This is S/KEY (Lamport 1981), a structure over SHA-256 and not new cryptography;
//! every step is tweaked with the identity's key, batch and position (as SPHINCS+
//! and SLH-DSA tweak theirs), so no work on one chain or one place helps against
//! another. The signature scheme rests on the same assumption, so the whole
//! protocol rests on SHA-2 alone.
//!
//! A value alone does not say *when* it was shown: each receiver decides that by
//! its own clock (`n333-rules`). Once an epoch's value is out, anybody can compute
//! the values of the epochs before it, which is why a value only counts while the
//! receiver's clock is in its epoch or the next.

#![no_std]
#![forbid(unsafe_code)]
#![cfg_attr(test, allow(clippy::unwrap_used, clippy::expect_used, clippy::indexing_slicing, clippy::panic))]

extern crate alloc;

mod chain;
mod checkpoints;

pub use chain::{DEFAULT_HEIGHT, MAX_HEIGHT, MIN_HEIGHT, Tweak, Value, batch_seed, batch_seed_in, chain_seed, chain_seed_in, node_number, position, reaches};
pub use checkpoints::{Checkpoints, SPACING_LOG};
