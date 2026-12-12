//! Forgery: a signature that verifies under a canary key, a key whose secret
//! nobody holds, kept as a proof anyone checks with one verification
//! (spec/stable.md 12.4, [`n333_crypto::canary`]).
//!
//! A scheme can fall without any collision being shown: a forger may sign
//! what it likes under keys it never held. A signature under a canary key is
//! that, seen: nobody could have made it while the scheme stood. Like a
//! collision it needs nobody's key and nobody's word, and a false one fails
//! the check at the node it reached.

use alloc::vec::Vec;
use n333_crypto::Family;
use n333_wire::decode;
use serde::{Deserialize, Serialize};

/// A signature under a scheme's canary key, and the epoch it was raised in.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Forgery {
    /// The scheme's number ([`n333_crypto::Scheme::number`]).
    pub scheme: u8,
    /// The epoch the proof stands for, as for a collision
    /// ([`crate::Collision::epoch`]).
    pub epoch: u64,
    /// What was signed, at most [`n333_crypto::canary::CANARY_MESSAGE`] bytes.
    pub message: Vec<u8>,
    /// The signature.
    pub signature: Vec<u8>,
}

impl Forgery {
    /// The family whose scheme this proves forgeable, if it holds.
    #[must_use]
    pub fn check(&self) -> Option<Family> {
        n333_crypto::canary::forged(self.scheme, &self.message, &self.signature)
    }

    /// Reads an encoded proof.
    #[must_use]
    pub fn from_bytes(bytes: &[u8]) -> Option<Self> {
        decode(bytes).ok()
    }
}
