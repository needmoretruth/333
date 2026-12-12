//! The identity document.

use crate::identity::Identity;
use n333_crypto::{BRIDGE_FAMILIES, Digest, PUBLIC_KEY_LEN, Prefixed, PublicKey, domain, hash};
use n333_presence::{MAX_HEIGHT, MIN_HEIGHT, Tweak};

/// Length of an encoded identity document of version 1.
///
/// FROZEN: version (1) + created epoch (8) + batch height (1) + public key (64) +
/// anchor of batch 0's presence chain (32) + next-key commitment (32) + nonce (8).
pub const INCEPTION_LEN: usize = 1 + 8 + 1 + PUBLIC_KEY_LEN + 32 + 32 + 8;

/// Length of an encoded identity document of version 2: version 1's fields
/// with the commitments to its two bridges (32 bytes each, in the order of
/// [`BRIDGE_FAMILIES`]) before the nonce. FROZEN.
pub const INCEPTION_V2_LEN: usize = INCEPTION_LEN + 2 * 32;

/// What an identity is: its first key, the anchor of its first presence chain, its
/// next-key commitment and, from version 2, its bridges.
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
    /// The commitments to the identity's one-time bridges, in the order of
    /// [`BRIDGE_FAMILIES`] (spec/stable.md 12): a document of version 2. `None`:
    /// version 1, whose bridges come in a bridge record.
    pub bridges: Option<[Digest; 2]>,
    /// Varied until the identity starts with `333` (vanity, SPEC 4.1).
    pub nonce: u64,
}

/// An encoded document: 146 bytes (version 1) or 210 (version 2).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Encoded {
    bytes: [u8; INCEPTION_V2_LEN],
    len: usize,
}

impl core::ops::Deref for Encoded {
    type Target = [u8];
    fn deref(&self) -> &[u8] {
        self.bytes.get(..self.len).unwrap_or_default()
    }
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
    /// The document's version: 2 when it carries bridges.
    #[must_use]
    pub const fn version(&self) -> u8 {
        if self.bridges.is_some() { 2 } else { 1 }
    }

    /// The fixed encoding.
    #[must_use]
    pub fn to_bytes(&self) -> Encoded {
        let mut out = Encoded { bytes: [0u8; INCEPTION_V2_LEN], len: 0 };
        let [b0, b1] = self.bridges.unwrap_or_default();
        let bridges: [&[u8]; 2] = if self.bridges.is_some() { [&b0, &b1] } else { [&[], &[]] };
        let parts: [&[u8]; 9] = [
            &[self.version()],
            &self.created.to_be_bytes(),
            &[self.height],
            &self.key.0,
            &self.anchor,
            &self.next,
            bridges[0],
            bridges[1],
            &self.nonce.to_be_bytes(),
        ];
        for part in parts {
            if let Some(slot) = out.bytes.get_mut(out.len..out.len + part.len()) {
                slot.copy_from_slice(part);
            }
            out.len += part.len();
        }
        out
    }

    /// Reads the fixed encoding. `None` for a wrong length, version or height.
    #[must_use]
    pub fn from_bytes(bytes: &[u8]) -> Option<Self> {
        let (version, rest) = bytes.split_first()?;
        let expected = match version {
            1 => INCEPTION_LEN,
            2 => INCEPTION_V2_LEN,
            _ => return None,
        };
        if bytes.len() != expected {
            return None;
        }
        let (created, rest) = rest.split_at_checked(8)?;
        let (height, rest) = rest.split_first()?;
        let (key, rest) = rest.split_at_checked(PUBLIC_KEY_LEN)?;
        let (anchor, rest) = rest.split_at_checked(32)?;
        let (next, rest) = rest.split_at_checked(32)?;
        let (bridges, nonce) = rest.split_at_checked(rest.len().checked_sub(8)?)?;
        if !(MIN_HEIGHT..=MAX_HEIGHT).contains(&u32::from(*height)) {
            return None;
        }
        let bridges = match bridges.split_at_checked(32) {
            Some((a, b)) if *version == 2 => Some([a.try_into().ok()?, b.try_into().ok()?]),
            _ => None,
        };
        Some(Self {
            created: u64::from_be_bytes(created.try_into().ok()?),
            height: *height,
            key: PublicKey(key.try_into().ok()?),
            anchor: anchor.try_into().ok()?,
            next: next.try_into().ok()?,
            bridges,
            nonce: u64::from_be_bytes(nonce.try_into().ok()?),
        })
    }

    /// The identity this document defines.
    ///
    /// Version 1: `H("333.v2.ident", document)`, FROZEN. Version 2: the
    /// document's digests in SHA-3 and in BLAKE2s ([`Self::inner`]), then
    /// `H("333.v2.ident.nested", digests, nonce)`, FROZEN. The name is still a
    /// SHA-256 output (the same 32 bytes, the same text), but a second
    /// document under it must match both inner digests, which a break of
    /// SHA-2 alone does not give (spec/stable.md 12).
    #[must_use]
    pub fn identity(&self) -> Identity {
        let bytes = self.to_bytes();
        let full = match self.inner() {
            None => hash(domain::IDENTITY, &bytes),
            Some(inner) => n333_crypto::hash_parts(domain::IDENTITY_NESTED, &[&inner, &self.nonce.to_be_bytes()]),
        };
        Identity(weak(full))
    }

    /// The digests of a document of version 2 without its nonce, in SHA-3 then
    /// BLAKE2s: `H_f("333.v2.ident.inner", document without nonce)`.
    #[must_use]
    pub fn inner(&self) -> Option<[u8; 64]> {
        self.bridges?;
        let bytes = self.to_bytes();
        let body = bytes.get(..bytes.len().checked_sub(8)?)?;
        let mut out = [0u8; 64];
        for (half, f) in out.chunks_exact_mut(32).zip(BRIDGE_FAMILIES) {
            half.copy_from_slice(&f.hash_parts(domain::IDENTITY_INNER, &[body]));
        }
        Some(out)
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
    /// For version 2 it hashes the inner digests once and only the outer SHA-256
    /// per try.
    #[must_use]
    pub fn search(&self, from: u64, step: u64, count: u64, want: impl Fn(&Identity) -> bool) -> Option<u64> {
        let start = match self.inner() {
            Some(inner) => Prefixed::new(domain::IDENTITY_NESTED, &inner),
            None => {
                let bytes = self.to_bytes();
                Prefixed::new(domain::IDENTITY, bytes.get(..bytes.len().checked_sub(8)?)?)
            }
        };
        let mut nonce = from;
        for _ in 0..count {
            if want(&Identity(weak(start.finish(&nonce.to_be_bytes())))) {
                return Some(nonce);
            }
            nonce = nonce.wrapping_add(step);
        }
        None
    }
}

/// Set by [`weaken_names`].
#[cfg(debug_assertions)]
static WEAK: core::sync::atomic::AtomicBool = core::sync::atomic::AtomicBool::new(false);

/// From now on, in this process, a name keeps 20 bits of its hash, so a test
/// finds a second document under a name in about a million tries, as a break
/// of SHA-2 would, and shows what still tells the two apart (n333-engine's
/// tests/impostor.rs). Debug builds only: a release build has no such switch.
#[cfg(debug_assertions)]
pub fn weaken_names() {
    WEAK.store(true, core::sync::atomic::Ordering::Relaxed);
}

/// The name a hash gives: itself, unless a test weakened names.
fn weak(full: Digest) -> Digest {
    #[cfg(debug_assertions)]
    if WEAK.load(core::sync::atomic::Ordering::Relaxed) {
        let mut kept = [0u8; 3];
        kept.copy_from_slice(full.get(..3).unwrap_or(&[0; 3]));
        kept[2] &= 0xf0;
        return hash(b"333.v2.weak", &kept);
    }
    full
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::identity::Prefix;

    fn doc() -> Inception {
        Inception { created: 90_000, height: 6, key: PublicKey([4; PUBLIC_KEY_LEN]), anchor: [5; 32], next: [6; 32], bridges: None, nonce: 7 }
    }

    fn doc2() -> Inception {
        Inception { bridges: Some([[8; 32], [9; 32]]), ..doc() }
    }

    #[test]
    fn round_trips_with_the_frozen_length() {
        let d = doc();
        let b = d.to_bytes();
        assert_eq!(b.len(), 146);
        assert_eq!(Inception::from_bytes(&b), Some(d));
        assert_eq!(Inception::from_bytes(&b[1..]), None);
        let mut v = b.to_vec();
        v[0] = 2;
        assert_eq!(Inception::from_bytes(&v), None);
        let mut h = b.to_vec();
        h[9] = 3;
        assert_eq!(Inception::from_bytes(&h), None, "height below the smallest");
        let d2 = doc2();
        let b2 = d2.to_bytes();
        assert_eq!((b2.len(), b2[0]), (INCEPTION_V2_LEN, 2));
        assert_eq!(Inception::from_bytes(&b2), Some(d2));
        assert_eq!(
            &b2[..INCEPTION_LEN - 8],
            &b[..INCEPTION_LEN - 8].iter().enumerate().map(|(i, x)| if i == 0 { 2 } else { *x }).collect::<alloc::vec::Vec<u8>>()[..]
        );
        assert_eq!(Inception::from_bytes(&b2[..INCEPTION_LEN]), None, "a version 2 of version 1's length");
    }

    /// A document of version 2 is named through its SHA-3 and BLAKE2s
    /// digests: each bridge and the nonce change the name, and the vanity
    /// search finds what hashing the whole document gives.
    #[test]
    fn a_version_two_name_nests_both_digests() {
        let d = doc2();
        let mut other = d;
        other.bridges = Some([[8; 32], [7; 32]]);
        assert_ne!(d.identity(), other.identity());
        assert_ne!(d.inner(), other.inner());
        assert_eq!(doc().inner(), None);
        let mut d = d;
        d.nonce = d.search(0, 1, 1 << 20, |id| id.prefix() == Prefix::Faithful).unwrap();
        assert_eq!(d.identity().prefix(), Prefix::Faithful);
        let mut v1 = doc();
        v1.nonce = d.nonce;
        assert_ne!(v1.identity(), d.identity());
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
