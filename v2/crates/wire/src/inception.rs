//! The identity document.

use crate::identity::Identity;
use n333_crypto::{Digest, PUBLIC_KEY_LEN, Prefixed, PublicKey, domain, hash};
use n333_presence::{MAX_HEIGHT, MIN_HEIGHT, Tweak};

/// Length of an encoded identity document.
///
/// FROZEN: version (1) + created epoch (8) + batch height (1) + public key (64) +
/// anchor of batch 0's presence chain (32) + next-key commitment (32) + nonce (8).
pub const INCEPTION_LEN: usize = 1 + 8 + 1 + PUBLIC_KEY_LEN + 32 + 32 + 8;

/// The only document version.
const VERSION: u8 = 1;

/// Where the nonce starts: it is the last field, so a vanity search re-hashes only
/// the final block.
const NONCE_AT: usize = INCEPTION_LEN - 8;

/// What an identity is: its first key, the anchor of its first presence chain, its
/// next-key commitment.
///
/// Unsigned: its hash *is* the identity, so nobody can change a byte of it without
/// becoming somebody else. The fixed layout (not postcard) is so that the identity
/// can be recomputed by hand from the bytes.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Inception {
    /// The epoch the identity was made: batch `b`, index `i` is epoch
    /// `created + b * 2^height + i`.
    pub created: u64,
    /// The height of every presence batch: a performance knob, not a lifetime.
    pub height: u8,
    /// The signing key of generation 0.
    pub key: PublicKey,
    /// The anchor (position 0) of presence batch 0's chain. Later batches' anchors
    /// come in signed batch records.
    pub anchor: Digest,
    /// The commitment to the key of generation 1 (pre-rotation).
    pub next: Digest,
    /// Varied until the identity starts with `333` (vanity, SPEC 4.1).
    pub nonce: u64,
}

/// Where an epoch falls in an identity's presence batches.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct LeafAt {
    /// The batch number; 0 is the batch the identity document commits to.
    pub batch: u32,
    /// The epoch's index inside the batch: it reveals the chain value at position
    /// `index + 1`.
    pub index: u32,
}

impl Inception {
    /// The fixed encoding.
    #[must_use]
    pub fn to_bytes(&self) -> [u8; INCEPTION_LEN] {
        let mut out = [0u8; INCEPTION_LEN];
        let parts: [&[u8]; 7] = [&[VERSION], &self.created.to_be_bytes(), &[self.height], &self.key.0, &self.anchor, &self.next, &self.nonce.to_be_bytes()];
        let mut at = 0;
        for part in parts {
            if let Some(slot) = out.get_mut(at..at + part.len()) {
                slot.copy_from_slice(part);
            }
            at += part.len();
        }
        out
    }

    /// Reads the fixed encoding. `None` for a wrong length, version or height.
    #[must_use]
    pub fn from_bytes(bytes: &[u8]) -> Option<Self> {
        if bytes.len() != INCEPTION_LEN {
            return None;
        }
        let (version, rest) = bytes.split_first()?;
        let (created, rest) = rest.split_at_checked(8)?;
        let (height, rest) = rest.split_first()?;
        let (key, rest) = rest.split_at_checked(PUBLIC_KEY_LEN)?;
        let (anchor, rest) = rest.split_at_checked(32)?;
        let (next, nonce) = rest.split_at_checked(32)?;
        if *version != VERSION || !(MIN_HEIGHT..=MAX_HEIGHT).contains(&u32::from(*height)) {
            return None;
        }
        Some(Self {
            created: u64::from_be_bytes(created.try_into().ok()?),
            height: *height,
            key: PublicKey(key.try_into().ok()?),
            anchor: anchor.try_into().ok()?,
            next: next.try_into().ok()?,
            nonce: u64::from_be_bytes(nonce.try_into().ok()?),
        })
    }

    /// The identity this document defines.
    #[must_use]
    pub fn identity(&self) -> Identity {
        Identity(hash(domain::IDENTITY, &self.to_bytes()))
    }

    /// Where `epoch` falls in the batches. `None` before the identity was made.
    #[must_use]
    pub fn leaf_at(&self, epoch: u64) -> Option<LeafAt> {
        let i = epoch.checked_sub(self.created)?;
        let h = u32::from(self.height);
        let batch = u32::try_from(i >> h).ok()?;
        let index = u32::try_from(i & ((1u64 << h) - 1)).ok()?;
        Some(LeafAt { batch, index })
    }

    /// The step function of the chain of batch `batch` (tweaked with this
    /// document's key).
    #[must_use]
    pub fn tweak(&self, batch: u32) -> Tweak {
        Tweak::new(&self.key, batch)
    }

    /// The first epoch of batch `batch`.
    #[must_use]
    pub fn batch_start(&self, batch: u32) -> u64 {
        self.created.saturating_add(u64::from(batch) << self.height)
    }

    /// Tries nonces `from, from + step, ...` (`count` of them) and returns the first
    /// whose identity satisfies `want`.
    ///
    /// The search is the only slow part of making an identity and it parallelizes:
    /// a machine with threads gives each thread its own `from` and the same `step`.
    #[must_use]
    pub fn search(&self, from: u64, step: u64, count: u64, want: impl Fn(&Identity) -> bool) -> Option<u64> {
        let bytes = self.to_bytes();
        let head = bytes.get(..NONCE_AT)?;
        let start = Prefixed::new(domain::IDENTITY, head);
        let mut nonce = from;
        for _ in 0..count {
            if want(&Identity(start.finish(&nonce.to_be_bytes()))) {
                return Some(nonce);
            }
            nonce = nonce.wrapping_add(step);
        }
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::identity::Prefix;

    fn doc() -> Inception {
        Inception { created: 90_000, height: 6, key: PublicKey([4; PUBLIC_KEY_LEN]), anchor: [5; 32], next: [6; 32], nonce: 7 }
    }

    #[test]
    fn round_trips_with_the_frozen_length() {
        let d = doc();
        let b = d.to_bytes();
        assert_eq!(b.len(), 146);
        assert_eq!(Inception::from_bytes(&b), Some(d));
        assert_eq!(Inception::from_bytes(&b[1..]), None);
        let mut v = b;
        v[0] = 2;
        assert_eq!(Inception::from_bytes(&v), None);
        let mut h = b;
        h[9] = 3;
        assert_eq!(Inception::from_bytes(&h), None, "height below the smallest");
    }

    #[test]
    fn every_byte_changes_the_identity() {
        let d = doc();
        let mut e = d;
        e.nonce += 1;
        assert_ne!(d.identity(), e.identity());
    }

    #[test]
    fn batches_chain_without_end() {
        let d = doc();
        assert_eq!(d.leaf_at(90_000), Some(LeafAt { batch: 0, index: 0 }));
        assert_eq!(d.leaf_at(89_999), None);
        assert_eq!(d.leaf_at(90_063), Some(LeafAt { batch: 0, index: 63 }));
        assert_eq!(d.leaf_at(90_064), Some(LeafAt { batch: 1, index: 0 }));
        assert_eq!(d.leaf_at(90_000 + 64 * 1000 + 5), Some(LeafAt { batch: 1000, index: 5 }));
        assert_eq!(d.batch_start(1000), 90_000 + 64_000);
    }

    #[test]
    fn search_finds_the_same_identity_as_hashing_the_document() {
        let mut d = doc();
        let found = d.search(0, 1, 1 << 20, |id| id.prefix() == Prefix::Faithful).unwrap();
        d.nonce = found;
        assert_eq!(d.identity().prefix(), Prefix::Faithful);
        // Split between two "threads": the even and the odd nonces.
        let even = d.search(0, 2, 1 << 19, |id| id.prefix() == Prefix::Faithful);
        let odd = d.search(1, 2, 1 << 19, |id| id.prefix() == Prefix::Faithful);
        assert_eq!(even.into_iter().chain(odd).min(), Some(found));
    }
}
