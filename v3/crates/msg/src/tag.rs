//! Tags: what a node says of itself besides its presence (spec/stable.md 11),
//! an affiliation and a message, each optional, and the check that ties a tag
//! to the identity that says it.
//!
//! A tag rides with the leaf the identity sends each epoch anyway. It is not
//! signed: a signature is 30 KB. It is checked the way TESLA checks a broadcast:
//! the tag of epoch `e` carries a MAC keyed by the identity's chain value of
//! `e + 1`, which nobody but the identity knows until its leaf of `e + 1`
//! reveals it. A receiver takes a tag only while that value is still secret
//! (the first half of `e` by its own clock) and checks it once the leaf of
//! `e + 1` arrives. So nobody can make a tag that checks for an identity it does
//! not hold; a node that passes tags on can only hold one back.

use alloc::vec::Vec;
use n333_crypto::{Digest, domain, hash};
use n333_wire::{Identity, encode};
use serde::{Deserialize, Serialize};

/// FROZEN (version 1): the largest number an affiliation may carry, the
/// owner's "0 to 1,000,000,000". A tag with a larger one is not taken.
pub const MAX_NUMBER: u32 = 1_000_000_000;

/// FROZEN (version 1): bytes of a tag's MAC. Guessing one succeeds once in
/// 2^64; a receiver takes at most [`MAX_CANDIDATES`] guesses an identity an
/// epoch, and nobody can try a guess offline (the key is still secret while
/// tags are taken), so 8 bytes are enough and every byte counts on the wire.
pub const MAC_LEN: usize = 8;

/// FROZEN (version 1): the most different tags a receiver keeps of one
/// identity for one epoch until the leaf that checks them arrives. The one the
/// identity itself pushes takes the place of all of them, so a node that sends
/// false tags first can hold the true one back only where the identity does
/// not push.
pub const MAX_CANDIDATES: usize = 4;

/// What one node says: an affiliation (a place from the place list, a number,
/// both or neither) and a message (a word from the word list, or none).
///
/// Place and word are ids of the lists in `spec/lists/` (0: none). Ids are
/// never reused, so a list that grew keeps every older id's meaning, and a
/// reader with an older list shows an id it lacks as a number.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub struct Tag {
    /// The place of the affiliation, an id of `places.txt`; 0 for none.
    pub place: u32,
    /// The number of the affiliation, 0 to [`MAX_NUMBER`].
    pub number: Option<u32>,
    /// The message, an id of `words.txt`; 0 for none.
    pub word: u32,
}

impl Tag {
    /// No affiliation and no message: what a node says unless its user sets a
    /// tag (the program default), and then it sends nothing at all.
    pub const NONE: Self = Self { place: 0, number: None, word: 0 };

    /// Whether the tag says nothing.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        *self == Self::NONE
    }

    /// Whether a reader takes it: its number is in range.
    #[must_use]
    pub fn is_valid(&self) -> bool {
        self.number.is_none_or(|n| n <= MAX_NUMBER)
    }

    /// The affiliation alone, as the distribution counts it.
    #[must_use]
    pub const fn affiliation(&self) -> (u32, Option<u32>) {
        (self.place, self.number)
    }
}

/// A tag of one epoch with its MAC ([`tag_mac`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Said {
    /// The tag.
    pub tag: Tag,
    /// The MAC, keyed by the identity's chain value of the next epoch.
    pub mac: [u8; MAC_LEN],
}

/// Kind 28: one identity's tag of one epoch, pushed by the identity right after
/// its [`crate::Leaf`] to peers that list capability 8.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Tagged {
    /// The identity.
    pub identity: Identity,
    /// The epoch the tag is of.
    pub epoch: u64,
    /// The tag and its MAC.
    pub said: Said,
}

/// One tag in a [`Tags`] frame.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Told {
    /// The identity's place in the pull's list, as in a Leaves answer.
    pub at: u32,
    /// The tag and its MAC.
    pub said: Said,
}

/// Kind 29: the tags a node holds of the identities a pull of the current epoch
/// named, sent before the pull's last Leaves frame. Untagged identities are
/// left out, so a network where nobody sets a tag sends none of these.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Tags {
    /// The epoch pulled.
    pub epoch: u64,
    /// The tags.
    pub told: Vec<Told>,
}

/// The MAC of `tag` as `identity`'s tag of `epoch`: the first [`MAC_LEN`] bytes
/// of `H("333.v2.tag", next || identity || epoch as 8 bytes big-endian || tag)`,
/// where `next` is the identity's chain value of `epoch + 1` and `tag` is the
/// tag's encoding on the wire.
#[must_use]
pub fn tag_mac(next: &Digest, identity: &Identity, epoch: u64, tag: &Tag) -> [u8; MAC_LEN] {
    let mut data = Vec::with_capacity(32 + 32 + 8 + 12);
    data.extend_from_slice(next);
    data.extend_from_slice(&identity.0);
    data.extend_from_slice(&epoch.to_be_bytes());
    data.extend_from_slice(&encode(tag));
    let digest = hash(domain::TAG, &data);
    let mut mac = [0u8; MAC_LEN];
    mac.copy_from_slice(digest.get(..MAC_LEN).unwrap_or(&[0; MAC_LEN]));
    mac
}

/// `identity`'s [`Said`] of `tag` in `epoch`, made with its chain value `next`
/// of `epoch + 1`.
#[must_use]
pub fn say(next: &Digest, identity: &Identity, epoch: u64, tag: Tag) -> Said {
    Said { tag, mac: tag_mac(next, identity, epoch, &tag) }
}

/// Whether `said` is `identity`'s tag of `epoch`, given its revealed chain value
/// `next` of `epoch + 1` (checked against the identity's chain already).
#[must_use]
pub fn checks(said: &Said, next: &Digest, identity: &Identity, epoch: u64) -> bool {
    said.tag.is_valid() && tag_mac(next, identity, epoch, &said.tag) == said.mac
}

#[cfg(test)]
mod tests {
    use super::*;
    use n333_wire::{Frame, Kind, decode};

    #[test]
    fn a_tag_checks_only_with_the_next_value_and_its_own_place() {
        let (id, next) = (Identity([5; 32]), [9u8; 32]);
        let tag = Tag { place: 116, number: Some(3), word: 1 };
        let s = say(&next, &id, 40, tag);
        assert!(checks(&s, &next, &id, 40));
        assert!(!checks(&s, &[8; 32], &id, 40), "another key");
        assert!(!checks(&s, &next, &Identity([6; 32]), 40), "another identity");
        assert!(!checks(&s, &next, &id, 41), "another epoch");
        let other = Said { tag: Tag { word: 2, ..tag }, mac: s.mac };
        assert!(!checks(&other, &next, &id, 40), "another tag");
        let big = Tag { number: Some(MAX_NUMBER + 1), ..tag };
        assert!(!checks(&say(&next, &id, 40, big), &next, &id, 40), "out of range");
    }

    #[test]
    fn tags_are_small_on_the_wire() {
        // A country with a number and a word: two varints and an option, then
        // the MAC. A pushed tag costs about as much as the identity it names.
        let tag = Tag { place: 116, number: Some(3), word: 1 };
        assert_eq!(encode(&tag).len(), 4, "place 1, number 1 + 1, word 1");
        assert_eq!(encode(&Tag::NONE).len(), 3);
        assert_eq!(encode(&Tag { place: 300, number: Some(MAX_NUMBER), word: 70 }).len(), 9);
        let said = Said { tag, mac: [1; MAC_LEN] };
        let pushed = Frame::of(Kind::Tag.number(), &Tagged { identity: Identity([1; 32]), epoch: 90_000, said }).to_bytes();
        assert_eq!(pushed.len(), 6 + 32 + 3 + 4 + 8, "head, identity, epoch, tag, MAC");
        let one = encode(&Tags { epoch: 90_000, told: alloc::vec![Told { at: 1000, said }] }).len();
        let none = encode(&Tags { epoch: 90_000, told: alloc::vec![] }).len();
        assert_eq!(one - none, 2 + 4 + 8, "place in the pull, tag, MAC");
        let t = Tags { epoch: 7, told: alloc::vec![Told { at: 3, said }] };
        assert_eq!(decode::<Tags>(&encode(&t)), Ok(t));
    }
}
