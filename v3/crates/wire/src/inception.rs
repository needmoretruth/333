//! The identity document.

use crate::identity::Identity;
use n333_crypto::{BRIDGE_FAMILIES, Digest, Family, PUBLIC_KEY_LEN, Prefixed, PublicKey, Suite, domain, hash, joined};
use n333_presence::{MAX_HEIGHT, MIN_HEIGHT, Tweak};

/// Length of an encoded identity document of version 1.
///
/// FROZEN: version (1) + created epoch (8) + batch height (1) + public key (64) +
/// anchor of batch 0's presence chain (32) + next-key commitment (32) + nonce (8).
pub const INCEPTION_LEN: usize = 1 + 8 + 1 + PUBLIC_KEY_LEN + 32 + 32 + 8;

/// Length of an encoded identity document of version 2.
///
/// FROZEN: version (2) + created epoch (8) + batch height (1) + public key
/// (64) + anchor (32) + the commitments to its two recovery bridges and to its
/// two bridges (32 bytes each, in the order of [`BRIDGE_FAMILIES`]) + nonce (8).
pub const INCEPTION_V2_LEN: usize = 1 + 8 + 1 + PUBLIC_KEY_LEN + 32 + 4 * 32 + 8;

/// Length of an encoded identity document of version 3.
///
/// FROZEN: version (3) + suite (2, BE) + version 2's fields up to the bridges
/// + generation (1) + ancestor (32) + nonce (8).
pub const INCEPTION_V3_LEN: usize = 1 + 2 + 8 + 1 + PUBLIC_KEY_LEN + 32 + 4 * 32 + 1 + 32 + 8;

/// What a document of version 3 adds: the suite it runs on, and where it came
/// from when a crossing made it (spec/stable.md 12.4).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct After {
    /// The suite the key signs in and the chains hash in
    /// (`n333_crypto::Suite::number`).
    pub suite: u16,
    /// The key generation the key is of: a recovery of this document moves
    /// it to a later one.
    pub generation: u8,
    /// The name of the identity whose crossing made this document; all zero
    /// for one made new. Only a node that took the crossing in its window
    /// believes it; to any other it is a byte string.
    pub ancestor: [u8; 32],
}

/// What an identity is: its first key, the anchor of its first presence chain,
/// and what may move it later (spec/stable.md 4 and 12).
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
    /// Version 1: the commitment to the recovery key (pre-rotation). Version 2
    /// has none (zero): its recovery bridges move it.
    pub next: Digest,
    /// Version 2: the commitments to the recovery bridges the backup holds, in
    /// the order of [`BRIDGE_FAMILIES`] (spec/stable.md 12.5). `None`: version 1.
    pub recovery: Option<[Digest; 2]>,
    /// Version 2: the commitments to the node's one-time bridges, in the order of
    /// [`BRIDGE_FAMILIES`] (spec/stable.md 12.2). `None`: version 1.
    pub bridges: Option<[Digest; 2]>,
    /// Version 3: its suite, generation and ancestor. `None`: version 1 or 2,
    /// which run on suite 1.
    pub after: Option<After>,
    /// Varied until the identity starts with `333` (vanity, SPEC 4.1).
    pub nonce: u64,
}

/// An encoded document: 146 bytes (version 1), 242 (version 2) or 277
/// (version 3).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Encoded {
    bytes: [u8; INCEPTION_V3_LEN],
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
        match (self.after.is_some(), self.bridges.is_some()) {
            (true, _) => 3,
            (false, true) => 2,
            (false, false) => 1,
        }
    }

    /// The suite the document's key signs in and its chains hash in: suite 1
    /// for versions 1 and 2. `None` for a suite this build does not know.
    #[must_use]
    pub const fn suite(&self) -> Option<Suite> {
        match self.after {
            None => Some(Suite::One),
            Some(a) => Suite::from_number(a.suite),
        }
    }

    /// The key generation of the document's key (0 but for a crossing made
    /// after a recovery).
    #[must_use]
    pub const fn generation(&self) -> u8 {
        match self.after {
            None => 0,
            Some(a) => a.generation,
        }
    }

    /// The name a crossing moved here from, as the document states it.
    #[must_use]
    pub fn ancestor(&self) -> Option<Identity> {
        self.after.map(|a| a.ancestor).filter(|a| *a != [0; 32]).map(Identity)
    }

    /// The families the name is made in: SHA-256 for version 1, the suite's
    /// for version 3 (spec/stable.md 12.5), the bridge families for version 2.
    fn name_families(&self) -> &'static [Family] {
        match (self.after, self.suite()) {
            (None, _) if self.bridges.is_none() => &[Family::Sha2],
            (Some(_), Some(s)) => s.name_families(),
            _ => &BRIDGE_FAMILIES,
        }
    }

    /// The fixed encoding.
    #[must_use]
    pub fn to_bytes(&self) -> Encoded {
        let mut out = Encoded { bytes: [0u8; INCEPTION_V3_LEN], len: 0 };
        let mut put = |part: &[u8]| {
            if let Some(slot) = out.bytes.get_mut(out.len..out.len + part.len()) {
                slot.copy_from_slice(part);
            }
            out.len += part.len();
        };
        put(&[self.version()]);
        if let Some(a) = self.after {
            put(&a.suite.to_be_bytes());
        }
        put(&self.created.to_be_bytes());
        put(&[self.height]);
        put(&self.key.0);
        put(&self.anchor);
        match (self.recovery, self.bridges) {
            (Some(r), Some(b)) => {
                for c in r.iter().chain(&b) {
                    put(c);
                }
            }
            (None, Some(b)) => {
                for c in [[0; 32]; 2].iter().chain(&b) {
                    put(c);
                }
            }
            _ => put(&self.next),
        }
        if let Some(a) = self.after {
            put(&[a.generation]);
            put(&a.ancestor);
        }
        put(&self.nonce.to_be_bytes());
        out
    }

    /// The length of the encoding of document version `version`: what a file
    /// that holds a document before other bytes is cut at.
    #[must_use]
    pub const fn encoded_len(version: u8) -> Option<usize> {
        match version {
            1 => Some(INCEPTION_LEN),
            2 => Some(INCEPTION_V2_LEN),
            3 => Some(INCEPTION_V3_LEN),
            _ => None,
        }
    }

    /// Reads the fixed encoding. `None` for a wrong length, version or height.
    #[must_use]
    pub fn from_bytes(bytes: &[u8]) -> Option<Self> {
        let (version, rest) = bytes.split_first()?;
        let expected = Self::encoded_len(*version)?;
        if bytes.len() != expected {
            return None;
        }
        let (suite, rest) = if *version == 3 { rest.split_at_checked(2)? } else { (&[][..], rest) };
        let (created, rest) = rest.split_at_checked(8)?;
        let (height, rest) = rest.split_first()?;
        let (key, rest) = rest.split_at_checked(PUBLIC_KEY_LEN)?;
        let (anchor, rest) = rest.split_at_checked(32)?;
        let (pledges, nonce) = rest.split_at_checked(rest.len().checked_sub(8)?)?;
        let (pledges, after) = if *version == 3 {
            let (pledges, tail) = pledges.split_at_checked(4 * 32)?;
            let (generation, ancestor) = tail.split_first()?;
            let suite = u16::from_be_bytes(suite.try_into().ok()?);
            Suite::from_number(suite)?;
            (pledges, Some(After { suite, generation: *generation, ancestor: ancestor.try_into().ok()? }))
        } else {
            (pledges, None)
        };
        if !(MIN_HEIGHT..=MAX_HEIGHT).contains(&u32::from(*height)) {
            return None;
        }
        let digest = |i: usize| -> Option<Digest> { pledges.get(i * 32..i * 32 + 32)?.try_into().ok() };
        let (next, recovery, bridges) = match version {
            2 | 3 => ([0; 32], Some([digest(0)?, digest(1)?]), Some([digest(2)?, digest(3)?])),
            _ => (digest(0)?, None, None),
        };
        Some(Self {
            created: u64::from_be_bytes(created.try_into().ok()?),
            height: *height,
            key: PublicKey(key.try_into().ok()?),
            anchor: anchor.try_into().ok()?,
            next,
            recovery,
            bridges,
            after,
            nonce: u64::from_be_bytes(nonce.try_into().ok()?),
        })
    }

    /// The identity this document defines.
    ///
    /// Version 1: `H("333.v2.ident", document)`, FROZEN. Version 2: the first
    /// 16 bytes of `H_SHA3("333.v2.ident", document)` and the first 16 of
    /// `H_BLAKE2s("333.v2.ident", document)`, FROZEN (spec/stable.md 4). A
    /// second document under a version 2 name must match both halves: a break
    /// of either family leaves 128 bits of the other to match, and SHA-2 is
    /// not in it at all. Version 3: the same in the families its suite names
    /// names in (`Suite::name_families`), so a name stands on the families of
    /// the suite it runs on and on no earlier one.
    #[must_use]
    pub fn identity(&self) -> Identity {
        let bytes = self.to_bytes();
        match self.name_families() {
            [a, b] => Identity(joined(&[a.hash_parts(domain::IDENTITY, &[&bytes]), b.hash_parts(domain::IDENTITY, &[&bytes])])),
            _ => Identity(hash(domain::IDENTITY, &bytes)),
        }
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
        Tweak::in_suite(self.suite().unwrap_or(Suite::One), &self.key, batch)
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
    /// Every family the name is made in starts from the document without its
    /// nonce, so a try hashes one block per family.
    #[must_use]
    pub fn search(&self, from: u64, step: u64, count: u64, want: impl Fn(&Identity) -> bool) -> Option<u64> {
        let bytes = self.to_bytes();
        let body = bytes.get(..bytes.len().checked_sub(8)?)?;
        let starts: alloc::vec::Vec<Prefixed> = match self.name_families() {
            [one] if *one == Family::Sha2 => alloc::vec![Prefixed::new(domain::IDENTITY, body)],
            all => all.iter().map(|f| Prefixed::new_in(*f, domain::IDENTITY, body)).collect(),
        };
        let mut nonce = from;
        for _ in 0..count {
            let tail = nonce.to_be_bytes();
            let id = match starts.as_slice() {
                [one] => one.finish(&tail),
                [a, b] => joined(&[a.finish(&tail), b.finish(&tail)]),
                _ => return None,
            };
            if want(&Identity(id)) {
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
        Inception {
            created: 90_000,
            height: 6,
            key: PublicKey([4; PUBLIC_KEY_LEN]),
            anchor: [5; 32],
            next: [6; 32],
            recovery: None,
            bridges: None,
            after: None,
            nonce: 7,
        }
    }

    fn doc2() -> Inception {
        Inception { next: [0; 32], recovery: Some([[10; 32], [11; 32]]), bridges: Some([[8; 32], [9; 32]]), ..doc() }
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
        assert_eq!(INCEPTION_V2_LEN, 242);
        assert_eq!(Inception::from_bytes(&b2), Some(d2));
        assert_eq!(&b2[106..138], &[10; 32][..], "recovery first, then bridges");
        assert_eq!(&b2[170..202], &[8; 32][..]);
        assert_eq!(Inception::from_bytes(&b2[..INCEPTION_LEN]), None, "a version 2 of version 1's length");
    }

    /// A document of version 2 is named by half of its SHA-3 digest and half
    /// of its BLAKE2s digest: each commitment and the nonce change the name,
    /// and the vanity search finds what hashing the whole document gives.
    #[test]
    fn a_version_two_name_is_half_sha3_half_blake2s() {
        let d = doc2();
        let bytes = d.to_bytes();
        let id = d.identity();
        assert_eq!(&id.0[..16], &n333_crypto::Family::Sha3.hash_parts(domain::IDENTITY, &[&bytes])[..16]);
        assert_eq!(&id.0[16..], &n333_crypto::Family::Blake2s.hash_parts(domain::IDENTITY, &[&bytes])[..16]);
        let mut other = d;
        other.recovery = Some([[10; 32], [12; 32]]);
        assert_ne!(d.identity(), other.identity());
        let mut d = d;
        d.nonce = d.search(0, 1, 1 << 20, |id| id.prefix() == Prefix::Faithful).unwrap();
        assert_eq!(d.identity().prefix(), Prefix::Faithful);
        let mut v1 = doc();
        v1.nonce = d.nonce;
        assert_ne!(v1.identity(), d.identity());
    }

    fn doc3() -> Inception {
        Inception { after: Some(After { suite: 2, generation: 1, ancestor: [12; 32] }), ..doc2() }
    }

    /// A document of version 3 names its suite, generation and ancestor; its
    /// name is made in its suite's families, so the same fields under version
    /// 2 are another name, and an unknown suite does not read.
    #[test]
    fn a_version_three_document_names_its_suite_and_ancestor() {
        let d = doc3();
        let b = d.to_bytes();
        assert_eq!((b.len(), b[0], &b[1..3]), (INCEPTION_V3_LEN, 3, &[0, 2][..]));
        assert_eq!(INCEPTION_V3_LEN, 277);
        assert_eq!(Inception::from_bytes(&b), Some(d));
        assert_eq!((d.suite(), d.generation(), d.ancestor()), (Some(Suite::Two), 1, Some(Identity([12; 32]))));
        assert_ne!(d.identity(), doc2().identity());
        let none = Inception { after: Some(After { ancestor: [0; 32], ..d.after.unwrap() }), ..d };
        assert_eq!(none.ancestor(), None);
        let mut v = b.to_vec();
        v[2] = 9;
        assert_eq!(Inception::from_bytes(&v), None, "a suite this build does not know");
        let mut d = d;
        d.nonce = d.search(0, 1, 1 << 20, |id| id.prefix() == Prefix::Faithful).unwrap();
        assert_eq!(d.identity().prefix(), Prefix::Faithful);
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
        for mut d in [doc(), doc2()] {
            let found = d.search(0, 1, 1 << 20, |id| id.prefix() == Prefix::Faithful).unwrap();
            d.nonce = found;
            assert_eq!(d.identity().prefix(), Prefix::Faithful);
            // Split between two "threads": the even and the odd nonces.
            let even = d.search(0, 2, 1 << 19, |id| id.prefix() == Prefix::Faithful);
            let odd = d.search(1, 2, 1 << 19, |id| id.prefix() == Prefix::Faithful);
            assert_eq!(even.into_iter().chain(odd).min(), Some(found));
        }
    }
}
