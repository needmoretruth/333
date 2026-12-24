//! Transport encryption: what makes a connection between two 333 nodes say nothing
//! to anybody on the path but "these two addresses talk".
//!
//! FROZEN after 3.3.3: the handshake (spec/stable.md section 5.1). A connection
//! that seals starts with a Noise handshake carried in Seal frames (kind 25) and
//! then carries the very frames a plain connection carries, inside sealed chunks.
//! Three choices carry the rest:
//!
//! - Two Noise handshakes, the second inside the first (clatter's dual-layer
//!   construction): `Noise_NX_25519_ChaChaPoly_SHA256`, then
//!   `Noise_pqNN_MLKEM768_ChaChaPoly_SHA256`. The keys come from both, so reading a
//!   recorded connection takes breaking X25519 and ML-KEM; a recording kept for a
//!   quantum computer stays sealed.
//! - The answering node shows a static X25519 key, and its signed address record
//!   names that key: a dialler that read the record refuses any other key, so a
//!   man in the middle cannot answer for it. A 32-byte key in a record costs what
//!   a 29,792-byte SLH-DSA signature per handshake would not.
//! - Every key is new per connection (ephemeral X25519 and ML-KEM keys on both
//!   sides): no two connections share key material, and a key taken from a node
//!   later opens no connection it made before.
//! - The next connection to the same node resumes (section 5.2, [`Resume`]): two
//!   messages, 112 bytes in all, under a one-time ticket from the last handshake instead
//!   of 2,488 bytes, so ML-KEM is paid for once a week per peer, not per connection.
//!
//! Nothing here draws randomness of its own: the runtime gives the generator.

#![no_std]
#![forbid(unsafe_code)]
#![cfg_attr(test, allow(clippy::unwrap_used, clippy::expect_used, clippy::indexing_slicing, clippy::panic))]

extern crate alloc;

mod handshake;
pub mod hash;
mod resume;
mod transport;
pub mod vector;

pub use clatter::rand_core;
pub use handshake::{Error, Handshake, MAX_MESSAGE, PublicKey, Session, StaticKey};
pub use resume::{Resume, TICKET_ID, Ticket, named};
pub use transport::{CHUNK_PLAIN, Opener, Sealer, TAG_LEN, chunk_len};

/// The randomness a handshake needs: the runtime's cryptographic generator.
pub use clatter::traits::Rng;
