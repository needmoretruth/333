//! Domain-separated SHA-256.

use sha2::{Digest as _, Sha256};

/// A SHA-256 output. Thirty-two bytes is the size of every identity, root, leaf and
/// commitment in the protocol.
pub type Digest = [u8; 32];

/// Hashes one domain and one byte string.
///
/// The domain is written as one length byte and its bytes, which makes the encoding
/// of (domain, data) unambiguous for every domain shorter than 256 bytes.
#[must_use]
pub fn hash(domain: &[u8], data: &[u8]) -> Digest {
    hash_parts(domain, &[data])
}

/// Hashes one domain and several byte strings, concatenated.
///
/// The parts are not length-prefixed: callers pass fixed-size parts, or prefix a
/// variable-size part with its length themselves. This keeps a presence-chain step
/// at one SHA-256 block after its fixed start, which matters a million times per
/// identity.
#[must_use]
pub fn hash_parts(domain: &[u8], parts: &[&[u8]]) -> Digest {
    let mut hasher = Sha256::new();
    // Every domain in `crate::domain` is far shorter than 256 bytes; truncation
    // cannot happen for them, and a caller-made longer domain is still hashed whole.
    hasher.update([u8::try_from(domain.len()).unwrap_or(u8::MAX)]);
    hasher.update(domain);
    for part in parts {
        hasher.update(part);
    }
    hasher.finalize().into()
}

/// A hash with its domain and first bytes already absorbed.
///
/// The vanity search hashes the same identity document a billion times with only
/// the nonce at the end changing, and a presence chain hashes the same domain and
/// key before every step; starting each from this state skips the blocks that
/// never change.
#[derive(Clone)]
pub struct Prefixed(Sha256);

impl Prefixed {
    /// Absorbs the domain and `head`, the part every try shares.
    #[must_use]
    pub fn new(domain: &[u8], head: &[u8]) -> Self {
        let mut hasher = Sha256::new();
        hasher.update([u8::try_from(domain.len()).unwrap_or(u8::MAX)]);
        hasher.update(domain);
        hasher.update(head);
        Self(hasher)
    }

    /// The hash of the domain, the head and `tail`.
    #[must_use]
    pub fn finish(&self, tail: &[u8]) -> Digest {
        let mut hasher = self.0.clone();
        hasher.update(tail);
        hasher.finalize().into()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn prefixed_equals_the_whole_hash() {
        assert_eq!(Prefixed::new(b"d", b"head").finish(b"tail"), hash(b"d", b"headtail"));
    }

    #[test]
    fn domain_is_part_of_the_hash() {
        assert_ne!(hash(b"333.v2.a", b"x"), hash(b"333.v2.b", b"x"));
    }

    #[test]
    fn domain_and_data_do_not_run_together() {
        // Without the length byte these two would hash the same bytes.
        assert_ne!(hash(b"ab", b"c"), hash(b"a", b"bc"));
    }

    #[test]
    fn parts_concatenate() {
        assert_eq!(hash_parts(b"d", &[b"ab", b"c"]), hash(b"d", b"abc"));
    }
}
