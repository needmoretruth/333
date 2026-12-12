//! Hash families: SHA-2, SHA-3 and BLAKE2s, each hashing the same way.
//!
//! 333 runs on one family at a time (SHA-2 today) and keeps the others ready for
//! the day it must leave the one it runs on (spec/stable.md 12): every identity
//! holds a one-time bridge in each of them ([`crate::bridge`]), and an identity
//! document of version 2 is named through all three ([`Family::nested`]). The
//! three are designs apart (a Merkle-Damgard compression, a sponge, an ARX
//! permutation), so one break does not reach two of them.

use crate::hash::Digest;
use blake2::Blake2s256;
use sha2::Digest as _;
use sha2::Sha256;
use sha3::Sha3_256;

/// One hash family, by its number.
///
/// FROZEN: the numbers are in records (a bridge names its family) and the
/// encodings below are in every bridge, every crossing and every name of a
/// version 2 document. A new family takes a new number; none is ever reused.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Family {
    /// SHA-256 (FIPS 180-4): the family 333 began on.
    Sha2,
    /// SHA3-256 (FIPS 202).
    Sha3,
    /// BLAKE2s-256 (RFC 7693), unkeyed.
    Blake2s,
}

/// The families an identity holds bridges in, in order: every one but SHA-2,
/// which a bridge exists to leave.
pub const BRIDGE_FAMILIES: [Family; 2] = [Family::Sha3, Family::Blake2s];

impl Family {
    /// The number written in records.
    #[must_use]
    pub const fn number(self) -> u8 {
        match self {
            Self::Sha2 => 1,
            Self::Sha3 => 2,
            Self::Blake2s => 3,
        }
    }

    /// The family a number names, if this build knows it.
    #[must_use]
    pub const fn from_number(number: u8) -> Option<Self> {
        match number {
            1 => Some(Self::Sha2),
            2 => Some(Self::Sha3),
            3 => Some(Self::Blake2s),
            _ => None,
        }
    }

    /// Hashes one domain and several byte strings in this family, encoded as
    /// [`crate::hash_parts`] encodes them: the domain's length (one byte), the
    /// domain, the parts.
    #[must_use]
    pub fn hash_parts(self, domain: &[u8], parts: &[&[u8]]) -> Digest {
        let mut state = Prefixed::new_in(self, domain, &[]);
        for part in parts {
            state.update(part);
        }
        state.finish(&[])
    }

    /// The plain digest of `bytes` in this family, with no domain: what
    /// `sha256sum`, `sha3sum -a 256` and `b2sum`-like tools print, for files
    /// anyone checks by hand.
    #[must_use]
    pub fn digest(self, bytes: &[u8]) -> Digest {
        let full: Digest = match self {
            Self::Sha2 => <sha2::Sha256 as sha2::Digest>::digest(bytes).into(),
            Self::Sha3 => <sha3::Sha3_256 as sha3::Digest>::digest(bytes).into(),
            Self::Blake2s => <blake2::Blake2s256 as blake2::Digest>::digest(bytes).into(),
        };
        crate::broken::weak(self, full)
    }

    /// Hashes in both bridge families and joins the first half of each
    /// ([`joined`]): what stands while either SHA-3 or BLAKE2s stands, as an
    /// identity's name of document version 2 does. For records whose history
    /// must outlast the suite they were made in (spec/archive.md 3).
    #[must_use]
    pub fn both(domain: &[u8], parts: &[&[u8]]) -> Digest {
        joined(&BRIDGE_FAMILIES.map(|f| f.hash_parts(domain, parts)))
    }

    /// A secret of this family made from `secret`: hashed first through the
    /// other families, then in this one (spec/stable.md 12.2). Inverting this
    /// family gives back only a hash in another, so whoever breaks one family
    /// climbs from a public key no further than that: the backup and the
    /// secrets of the other families stay out of reach while one of SHA-3 and
    /// BLAKE2s stands.
    ///
    /// SHA-2 and SHA-3 go through BLAKE2s (SHA-2 then through SHA-3 as well),
    /// BLAKE2s through SHA-3.
    #[must_use]
    pub fn guarded(self, domain: &[u8], parts: &[&[u8]]) -> Digest {
        let blake = || Self::Blake2s.hash_parts(domain, parts);
        match self {
            Self::Sha2 => Self::Sha2.hash_parts(domain, &[&Self::Sha3.hash_parts(domain, &[&blake()])]),
            Self::Sha3 => Self::Sha3.hash_parts(domain, &[&blake()]),
            Self::Blake2s => Self::Blake2s.hash_parts(domain, &[&Self::Sha3.hash_parts(domain, parts)]),
        }
    }
}

/// A hash of one family with its domain and first bytes already absorbed.
///
/// The vanity search hashes the same identity document thousands of times with
/// only the nonce at the end changing, and a presence chain hashes the same
/// domain and key before every step; starting each from this state skips the
/// blocks that never change.
#[derive(Clone)]
pub struct Prefixed(State);

#[derive(Clone)]
#[allow(clippy::large_enum_variant, reason = "one per chain walked or name searched, on the stack; a box would allocate for each")]
enum State {
    Sha2(Sha256),
    Sha3(Sha3_256),
    Blake2s(Blake2s256),
}

impl Prefixed {
    /// SHA-256 with the domain and `head` absorbed, the part every try shares.
    #[must_use]
    pub fn new(domain: &[u8], head: &[u8]) -> Self {
        Self::new_in(Family::Sha2, domain, head)
    }

    /// The same in `family`.
    #[must_use]
    pub fn new_in(family: Family, domain: &[u8], head: &[u8]) -> Self {
        let mut s = Self(match family {
            Family::Sha2 => State::Sha2(Sha256::new()),
            Family::Sha3 => State::Sha3(Sha3_256::new()),
            Family::Blake2s => State::Blake2s(Blake2s256::new()),
        });
        // Every domain of the protocol is far shorter than 256 bytes; a longer
        // one made by a caller is still hashed whole.
        s.update(&[u8::try_from(domain.len()).unwrap_or(u8::MAX)]);
        s.update(domain);
        s.update(head);
        s
    }

    fn update(&mut self, bytes: &[u8]) {
        match &mut self.0 {
            State::Sha2(h) => h.update(bytes),
            State::Sha3(h) => h.update(bytes),
            State::Blake2s(h) => h.update(bytes),
        }
    }

    /// The hash of the domain, the head and `tail`.
    #[must_use]
    pub fn finish(&self, tail: &[u8]) -> Digest {
        let (family, full) = match self.0.clone() {
            State::Sha2(mut h) => {
                h.update(tail);
                (Family::Sha2, h.finalize().into())
            }
            State::Sha3(mut h) => {
                h.update(tail);
                (Family::Sha3, h.finalize().into())
            }
            State::Blake2s(mut h) => {
                h.update(tail);
                (Family::Blake2s, h.finalize().into())
            }
        };
        crate::broken::weak(family, full)
    }
}

/// The first half of each of two digests, joined: a version 2 name, and
/// [`Family::both`].
#[must_use]
pub fn joined(halves: &[Digest; 2]) -> Digest {
    let mut out = [0u8; 32];
    for (slot, h) in out.chunks_exact_mut(16).zip(halves) {
        slot.copy_from_slice(h.get(..16).unwrap_or(&[0; 16]));
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn numbers_round_trip_and_sha2_is_the_frozen_hash() {
        for f in [Family::Sha2, Family::Sha3, Family::Blake2s] {
            assert_eq!(Family::from_number(f.number()), Some(f));
        }
        assert_eq!(Family::from_number(0), None);
        assert_eq!(Family::Sha2.hash_parts(b"d", &[b"ab", b"c"]), crate::hash(b"d", b"abc"));
        assert_eq!(Prefixed::new_in(Family::Sha3, b"d", b"head").finish(b"tail"), Family::Sha3.hash_parts(b"d", &[b"headtail"]));
    }

    /// Known answers computed apart from this code: Python's hashlib over
    /// `0x01 || "d" || "abc"` (`sha3_256`, `blake2s` with a 32-byte digest).
    #[test]
    fn the_families_are_the_standard_hashes() {
        let hex = |d: Digest| d.iter().map(|b| alloc::format!("{b:02x}")).collect::<alloc::string::String>();
        assert_eq!(hex(Family::Sha3.hash_parts(b"d", &[b"abc"])), "f1dac7ac79ed0096c8c31ff7d62c7f34d0e4d9947a6d27545d6c0789f7b8b6bf");
        assert_eq!(hex(Family::Blake2s.hash_parts(b"d", &[b"abc"])), "6ef258bc6977489ff2344251e71417a586d72c652e6334757e64772ed94e569c");
    }
}
