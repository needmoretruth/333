//! Work (spec/messages.md 3): a nonce whose Argon2id hash starts with zero bits.
//!
//! Argon2id and not a bare hash: a try fills a mebibyte, so what it costs is set
//! by memory, where a graphics card is worth hundreds of computers and not tens of
//! thousands. One pass, one lane, so that a node checks an item in about a
//! millisecond.

use crate::ItemId;
use alloc::vec;
use alloc::vec::Vec;
use argon2::{Algorithm, Argon2, Block, Params, Version};

/// KiB one try fills (FROZEN v1).
const KIB: u32 = 1024;

/// Finds and checks work, keeping the memory of a try between tries.
pub struct Worker {
    argon: Option<Argon2<'static>>,
    memory: Vec<Block>,
}

impl core::fmt::Debug for Worker {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        f.write_str("Worker")
    }
}

impl Default for Worker {
    fn default() -> Self {
        Self::new()
    }
}

impl Worker {
    /// A worker with no memory yet; it takes a mebibyte at the first try.
    #[must_use]
    pub fn new() -> Self {
        let argon = Params::new(KIB, 1, 1, Some(16)).ok().map(|p| Argon2::new(Algorithm::Argon2id, Version::V0x13, p));
        Self { argon, memory: Vec::new() }
    }

    /// Gives the memory of a try back.
    pub fn rest(&mut self) {
        self.memory = Vec::new();
    }

    /// The leading zero bits of a nonce's hash.
    pub fn work(&mut self, id: &ItemId, nonce: u64) -> u8 {
        let Some(argon) = &self.argon else { return 0 };
        if self.memory.is_empty() {
            self.memory = vec![Block::new(); argon.params().block_count()];
        }
        let mut out = [0u8; 16];
        if argon.hash_password_into_with_memory(&nonce.to_be_bytes(), id, &mut out, &mut self.memory).is_err() {
            return 0;
        }
        u8::try_from(u128::from_be_bytes(out).leading_zeros()).unwrap_or(u8::MAX)
    }

    /// Looks for a nonce of at least `bits` bits among `tries` from `from`.
    pub fn find(&mut self, id: &ItemId, bits: u8, from: u64, tries: u64) -> Option<u64> {
        (from..from.saturating_add(tries)).find(|n| self.work(id, *n) >= bits)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn found_work_checks_and_is_of_the_id() {
        let mut w = Worker::new();
        let n = w.find(&[7; 16], 5, 0, 4096).unwrap();
        assert!(w.work(&[7; 16], n) >= 5);
        assert!((0..8u8).any(|i| w.work(&[i; 16], n) < 5), "work done for one item is not work for the next");
    }
}
