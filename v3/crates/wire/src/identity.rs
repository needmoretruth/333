//! Identities and their text form.

use crate::bech32;
use alloc::string::String;
use core::fmt;
use n333_crypto::Digest;
use serde::{Deserialize, Serialize};

/// An identity: the SHA-256 of its identity document (`333.v2.ident`).
///
/// Thirty-two bytes, and the only thing a node keeps in memory per identity it knows
/// besides a few epoch numbers: keys and roots stay on disk.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize, Default)]
pub struct Identity(pub Digest);

/// What the first twelve bits of an identity say (spec/stable.md 4).
///
/// The rule is on the hash bits, not on any text form, so the text form can be
/// chosen for people and could change without touching the rule. Only `333`
/// is taken; no other prefix means anything to the protocol.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Prefix {
    /// The hash starts with the hex digits `333`: an identity the network takes.
    Faithful,
    /// Anything else: not an identity of the network.
    Plain,
}

/// FROZEN: the human-readable part of an identity's text. It says what the string
/// is, and it is inside the checksum, so a 333 identity can never be mistaken for
/// another bech32m string.
pub const HRP: &str = "333";

/// Length of an identity's text: `333`, the separator, 52 data characters and a
/// six-character checksum.
pub const TEXT_LEN: usize = 3 + 1 + 52 + 6;

/// FROZEN: length of an identity's reference in a pull ([`Identity::reference`]).
pub const REFERENCE_LEN: usize = 8;

/// The first byte of every faithful identity (its hex digits `33`).
pub const FAITHFUL_BYTE: u8 = 0x33;

/// How many more hex digits `3` a name's next mark takes (spec/stable.md 4.4):
/// a mark of step `s` is a name that starts with `3 * s` of them, so each
/// step takes 4,096 times the work of the one before. A mark of the program,
/// not of the protocol: no rule reads it.
pub const MARK_STEP: u8 = 3;

impl Identity {
    /// The first three hex digits as a number (`0x333` for a faithful identity).
    #[must_use]
    pub fn head(&self) -> u16 {
        let [a, b, ..] = self.0;
        (u16::from(a) << 4) | u16::from(b >> 4)
    }

    /// FROZEN: how a pull names this identity, bytes 1 to 8 of it. Byte 0 is
    /// `0x33` in every identity a node takes, so these eight carry 60 of its
    /// random bits: two identities share a reference by chance about once in 10^18
    /// pairs, and making one that shares a given identity's reference takes about
    /// 2^60 hashes. A shared one only adds an answer (a responder answers every
    /// identity it holds under a reference, and the asker checks each against the
    /// identity it meant).
    #[must_use]
    pub fn reference(&self) -> [u8; REFERENCE_LEN] {
        let [_, a, b, c, d, e, f, g, h, ..] = self.0;
        [a, b, c, d, e, f, g, h]
    }

    /// Whether this identity is `0x33` followed by `reference`.
    #[must_use]
    pub fn is_named_by(&self, reference: &[u8; REFERENCE_LEN]) -> bool {
        self.0.first() == Some(&FAITHFUL_BYTE) && self.reference() == *reference
    }

    /// How many hex digits `3` this identity starts with: 3 or more for every
    /// identity a node takes, and on average 16 times the work for each one
    /// more. The text form does not show them (spec/stable.md 4.4).
    #[must_use]
    pub fn threes(&self) -> u8 {
        let mut n = 0;
        for b in self.0 {
            if b >> 4 != 3 {
                break;
            }
            n += 1;
            if b & 0x0f != 3 {
                break;
            }
            n += 1;
        }
        n
    }

    /// The step of this identity's mark: one for each [`MARK_STEP`] threes it
    /// starts with, so 1 for every identity a node takes and 2 from six on.
    #[must_use]
    pub fn mark(&self) -> u8 {
        self.threes() / MARK_STEP
    }

    /// Which kind of prefix this identity has.
    ///
    /// Checking the prefix is the one verifiable fact about vanity mining (SPEC 4.2):
    /// how the identity was found is not checked and cannot be.
    #[must_use]
    pub fn prefix(&self) -> Prefix {
        match self.head() {
            0x333 => Prefix::Faithful,
            _ => Prefix::Plain,
        }
    }

    /// The text form: bech32m with the human-readable part `333`.
    #[must_use]
    pub fn text(&self) -> String {
        bech32::encode(HRP, &self.0)
    }

    /// Whether the text form starts with `start` (case-blind).
    ///
    /// An invitation pins its introducer by the first characters of its text.
    #[must_use]
    pub fn starts_with(&self, start: &str) -> bool {
        self.text().starts_with(&start.to_ascii_lowercase())
    }

    /// Reads the text form. `None` for a typo (the checksum catches it), another
    /// human-readable part, or the wrong length.
    #[must_use]
    pub fn parse(text: &str) -> Option<Self> {
        let (hrp, bytes) = bech32::decode(text)?;
        if hrp != HRP {
            return None;
        }
        Some(Self(bytes.try_into().ok()?))
    }
}

impl fmt::Display for Identity {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.text())
    }
}

impl fmt::Debug for Identity {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let [a, b, c, d, ..] = self.0;
        write!(f, "Identity({a:02x}{b:02x}{c:02x}{d:02x}..)")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn prefixes_are_on_the_hash_bits() {
        let mut id = Identity([0; 32]);
        id.0[0] = 0x33;
        id.0[1] = 0x3f;
        assert_eq!(id.prefix(), Prefix::Faithful);
        id.0[1] = 0x2f;
        assert_eq!(id.prefix(), Prefix::Plain, "the twelfth bit counts");
        // No other prefix is special: 666 and 111 are as plain as any.
        for (a, b) in [(0x66, 0x60), (0x11, 0x1a), (0x12, 0x00)] {
            (id.0[0], id.0[1]) = (a, b);
            assert_eq!(id.prefix(), Prefix::Plain);
        }
    }

    #[test]
    fn threes_count_the_hex_digits_three_the_name_starts_with() {
        let mut id = Identity([0x33; 32]);
        assert_eq!((id.threes(), id.mark()), (64, 21));
        id.0[3] = 0x34;
        assert_eq!((id.threes(), id.mark()), (7, 2));
        id.0[2] = 0x43;
        assert_eq!((id.threes(), id.mark()), (4, 1), "a three after another digit does not count");
        id.0[1] = 0x3a;
        assert_eq!((id.threes(), id.mark()), (3, 1));
        id.0[0] = 0x13;
        assert_eq!((id.threes(), id.mark()), (0, 0));
    }

    #[test]
    fn text_round_trips_and_refuses_typos_and_strangers() {
        let mut b = [0u8; 32];
        b[0] = 0x33;
        b[1] = 0x37;
        let id = Identity(b);
        let text = id.text();
        assert_eq!(text.len(), TEXT_LEN);
        assert!(text.starts_with("3331"));
        assert_eq!(Identity::parse(&text), Some(id));
        assert_eq!(Identity::parse(&text.to_ascii_uppercase()), Some(id));
        assert!(id.starts_with(&text[..12].to_ascii_uppercase()));
        let mut typo = text.clone().into_bytes();
        typo[20] = if typo[20] == b'q' { b'p' } else { b'q' };
        assert_eq!(Identity::parse(core::str::from_utf8(&typo).unwrap()), None);
        assert_eq!(Identity::parse(&bech32::encode("bc", &b)), None);
        assert_eq!(Identity::parse(&bech32::encode(HRP, &b[..31])), None);
    }
}
