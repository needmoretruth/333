//! The cryptography of 333 v2, and the only crate that knows which algorithms exist.
//!
//! Two kinds of claim are made in the protocol, and both rest on SHA-2 alone:
//!
//! - "This identity was alive in that epoch": the presence tree (`n333-presence`),
//!   built from the hashing here.
//! - "This identity said that": SLH-DSA (FIPS 205), a stateless hash-based
//!   signature. It was chosen over lattice schemes and over a hybrid with Ed25519
//!   because it adds no assumption the presence tree does not already make; a flaw
//!   in a young lattice scheme or a quantum computer breaking elliptic curves cannot
//!   touch it (decision D-93). Stateless matters: several machines of one identity
//!   sign with the same seed, which would break a stateful scheme (XMSS, LMS).
//!
//! The scheme number travels with every signature ([`Scheme`]), so a future scheme
//! can be switched on by rule number without a new message format. A number this
//! build does not know is not an error in the record; the record simply cannot be
//! counted (see `n333-rules`).
//!
//! No I/O, no clock, no randomness of its own: signing takes its hedging randomness
//! from the caller.

#![no_std]
#![forbid(unsafe_code)]
#![cfg_attr(test, allow(clippy::unwrap_used, clippy::expect_used, clippy::indexing_slicing, clippy::panic))]

extern crate alloc;

pub mod domain;
mod error;
mod hash;
mod keys;
mod scheme;
mod sign;

pub use error::Error;
pub use hash::{Digest, Prefixed, hash, hash_parts};
pub use keys::{PUBLIC_KEY_LEN, PublicKey, SecretKey, Seed};
pub use scheme::Scheme;
pub use sign::{SIGNATURE_LEN, Signature, sign, verify};
