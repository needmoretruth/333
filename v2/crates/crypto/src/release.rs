//! The one-time-signature part of a release key set: an LMS tree of height 15
//! on BLAKE2s (RFC 8554, through `hbs-lms`), so that what a release says is
//! signed in a third hash family beside SLH-DSA on SHA-2 and on SHAKE
//! (`n333_modkit::keyset`, spec/modules.md 3). Leaf `q` signs one manifest
//! only; the signing tool picks it and never goes back.
//!
//! Making the tree takes all 32,768 leaves (about 26 million BLAKE2s calls,
//! seconds on a PC), and so does each signature, which `hbs-lms` makes from
//! the seed alone; checking one takes about 300.

use crate::bridge::{Chain, keys_of};
use crate::domain;
use crate::family::Family;
use alloc::vec::Vec;
use blake2::Blake2s256;
use hbs_lms::LmsAlgorithm;

/// How many manifests one release key signs.
pub const RELEASE_LEAVES: u32 = 1 << 15;

/// The scheme number of the LMS signatures on BLAKE2s (the bridges' scheme 4:
/// the public key names its own tree height).
pub const RELEASE_LMS_SCHEME: u8 = 4;

/// The LMS seed of the release seed `seed`: BLAKE2s only.
fn lms_seed(seed: &[u8; 32]) -> crate::Digest {
    Family::Blake2s.hash_parts(domain::RELEASE_LMS, &[seed])
}

/// The public key of the release seed `seed`'s LMS tree.
#[must_use]
pub fn public(seed: &[u8; 32]) -> Option<Vec<u8>> {
    keys_of::<Chain<Blake2s256>>(lms_seed(seed), LmsAlgorithm::LmsH15).map(|(_, p)| p)
}

/// Signs `message` under `msg_domain` with leaf `leaf` of the release seed's
/// tree. A leaf signs once: the caller never signs two messages with one.
#[must_use]
pub fn sign_at(seed: &[u8; 32], leaf: u32, msg_domain: &[u8], message: &[u8]) -> Option<Vec<u8>> {
    if leaf >= RELEASE_LEAVES {
        return None;
    }
    let (mut secret, _) = keys_of::<Chain<Blake2s256>>(lms_seed(seed), LmsAlgorithm::LmsH15)?;
    // As `crate::bridge::sign_at`: the key's first 8 bytes count the leaves used.
    secret.get_mut(..8)?.copy_from_slice(&u64::from(leaf).to_be_bytes());
    let m = crate::sign::representative(RELEASE_LMS_SCHEME, msg_domain, message);
    let mut keep = |_: &[u8]| Ok(());
    hbs_lms::sign::<Chain<Blake2s256>>(&m, &secret, &mut keep, None).ok().map(|s| s.as_ref().to_vec())
}

/// Whether `signature` by the release tree `public` is over `message` under
/// `msg_domain`.
#[must_use]
pub fn verify(public: &[u8], msg_domain: &[u8], message: &[u8], signature: &[u8]) -> bool {
    crate::bridge::verify(Family::Blake2s, public, msg_domain, message, signature)
}

/// The leaf a release signature was made with.
#[must_use]
pub fn leaf_of(signature: &[u8]) -> Option<u32> {
    crate::bridge::leaf_of(signature)
}
