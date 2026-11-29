//! The presence tree: proving "this identity was alive in that epoch" with hashes only.
//!
//! An identity derives one secret leaf per epoch from its seed and commits to all
//! leaves of one batch with a Merkle root inside its identity document, and to each
//! later batch with a signed batch record. Showing the leaf of an epoch, with its path to the root, is
//! the evidence of being alive then. Nobody without the seed can make a leaf, so a
//! dead identity can never be made to look alive.
//!
//! The tree is a data structure over SHA-256, not new cryptography: Lamport and
//! Merkle (1979) and S/KEY (1981) rest on the same assumption, and so does the
//! signature scheme (SLH-DSA, FIPS 205). The whole protocol rests on SHA-2 alone.
//!
//! A leaf alone does not say *when* it was shown; that is what a verifier's signed
//! witness record adds (`n333-msg`).

#![no_std]
#![forbid(unsafe_code)]
#![cfg_attr(test, allow(clippy::unwrap_used, clippy::expect_used, clippy::indexing_slicing, clippy::panic))]

extern crate alloc;

mod proof;
mod tree;
mod upper;

pub use proof::{Proof, proof_len};
pub use tree::{DEFAULT_HEIGHT, MAX_HEIGHT, MIN_HEIGHT, Node, batch_seed, leaf, parent, split_nodes, subtree_with_path};
pub use upper::{DEFAULT_SPLIT, Upper, UpperTree, prove, split_for};
