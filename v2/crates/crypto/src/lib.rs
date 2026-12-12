//! The cryptography of 333 v2, and the only crate that knows which algorithms exist.
//!
//! Two kinds of claim are made in the protocol, and both rest on one hash family
//! at a time (SHA-2 today):
//!
//! - "This identity was alive in that epoch": the presence chain (`n333-presence`),
//!   built from the hashing here.
//! - "This identity said that": SLH-DSA (FIPS 205), a stateless hash-based
//!   signature. It was chosen over lattice schemes and over a hybrid with Ed25519
//!   because it adds no assumption the presence chain does not already make; a flaw
//!   in a young lattice scheme or a quantum computer breaking elliptic curves cannot
//!   touch it (decision D-93). Stateless matters: several machines of one identity
//!   sign with the same seed, which would break a stateful scheme (XMSS, LMS).
//!
//! The scheme number travels with every signature ([`Scheme`]), so a future scheme
//! can be switched on without a new message format. A number this build does not
//! know is not an error in the record; the record simply cannot be counted (see
//! `n333-rules`).
//!
//! What 333 does when the family it runs on breaks is here too: every identity
//! holds a one-time bridge in each other family ([`bridge`]), and crosses with one
//! that still holds into the next suite ([`Suite`]) the network moves to
//! (spec/stable.md 12).
//!
//! No I/O, no clock, no randomness of its own: signing takes its hedging randomness
//! from the caller.
//!
//! Every SHA-256 and SHA-512 computation, here and inside slh-dsa, goes through the
//! `sha2` crate and nothing else. That is the hash backend seam: a firmware build
//! patches `sha2` with `v2/forks/sha2`, whose hook hands each compression to the
//! chip's SHA accelerator (one key generation and signature is about 3.2 million
//! SHA-256 and 0.4 million SHA-512 blocks, which software alone takes most of an
//! hour to do on an ESP32-S3). `v2/forks/hook-check` cross-tests that path against
//! fips205. Keep it that way: a second SHA implementation here would bypass the hook.

#![no_std]
#![forbid(unsafe_code)]
#![cfg_attr(test, allow(clippy::unwrap_used, clippy::expect_used, clippy::indexing_slicing, clippy::panic))]

extern crate alloc;

mod backup;
pub mod bridge;
pub mod broken;
pub mod canary;
pub mod domain;
mod error;
mod family;
mod hash;
mod keys;
pub mod release;
mod scheme;
mod sign;
mod suite;

pub use backup::Backup;
pub use error::Error;
pub use family::{BRIDGE_FAMILIES, Family, Prefixed, joined};
pub use hash::{Digest, hash, hash_parts};
pub use keys::{PUBLIC_KEY_LEN, PublicKey, SecretKey, Seed};
pub use scheme::Scheme;
pub use sign::{SIGNATURE_LEN, Signature, sign, verify};
pub use suite::Suite;
