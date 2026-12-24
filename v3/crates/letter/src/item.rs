//! What every carried item has: a class, an id, and for two of them a place and
//! a nonce that earns work.

use crate::Worker;
use n333_crypto::{domain, hash, hash_parts};
use n333_wire::Identity;

/// The id of an item: 16 bytes of the hash of its bytes without the nonce.
pub type ItemId = [u8; 16];

/// The bytes of the nonce, the last of a letter and of a post.
pub const NONCE_LEN: usize = 8;

/// The four things carried, by the number nodes say them with (FROZEN).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Class {
    /// Which keys a name's messages use.
    Card,
    /// A day's keys for locking letters to a name.
    Keys,
    /// A locked letter.
    Letter,
    /// An open letter to everybody.
    Post,
}

impl Class {
    /// Its number.
    #[must_use]
    pub const fn number(self) -> u8 {
        match self {
            Self::Card => 0,
            Self::Keys => 1,
            Self::Letter => 2,
            Self::Post => 3,
        }
    }

    /// The class of a number.
    #[must_use]
    pub const fn of(number: u8) -> Option<Self> {
        match number {
            0 => Some(Self::Card),
            1 => Some(Self::Keys),
            2 => Some(Self::Letter),
            3 => Some(Self::Post),
            _ => None,
        }
    }

    /// Whether it ends in a nonce.
    #[must_use]
    pub const fn earns(self) -> bool {
        matches!(self, Self::Letter | Self::Post)
    }
}

/// The bytes the id covers.
fn covered(class: Class, bytes: &[u8]) -> &[u8] {
    if class.earns() { bytes.get(..bytes.len().saturating_sub(NONCE_LEN)).unwrap_or(bytes) } else { bytes }
}

/// The id of an item (FROZEN v1). The nonce is left out, so nobody makes a second
/// item of one by changing it.
#[must_use]
pub fn id(class: Class, bytes: &[u8]) -> ItemId {
    hash(domain::MSG_ID, covered(class, bytes)).first_chunk::<16>().copied().unwrap_or_default()
}

/// The first `bits` bits of a name's place on the ring, the rest zero.
#[must_use]
pub fn place(name: &Identity, bits: u8) -> u32 {
    let whole = u32::from_be_bytes(hash_parts(domain::MSG_PLACE, &[&name.0]).first_chunk::<4>().copied().unwrap_or_default());
    whole & mask(bits)
}

/// The bits a place of `bits` bits may have set.
pub(crate) const fn mask(bits: u8) -> u32 {
    match bits {
        0 => 0,
        1..=31 => u32::MAX << (32 - bits),
        _ => u32::MAX,
    }
}

/// Writes a nonce into the bytes of a letter or a post.
pub fn set_nonce(bytes: &mut [u8], nonce: u64) {
    if let Some(end) = bytes.last_chunk_mut::<NONCE_LEN>() {
        *end = nonce.to_be_bytes();
    }
}

/// The work an item carries, 0 for a card and keys.
#[must_use]
pub fn work_of(worker: &mut Worker, class: Class, bytes: &[u8]) -> u8 {
    match bytes.last_chunk::<NONCE_LEN>() {
        Some(nonce) if class.earns() => worker.work(&id(class, bytes), u64::from_be_bytes(*nonce)),
        _ => 0,
    }
}
