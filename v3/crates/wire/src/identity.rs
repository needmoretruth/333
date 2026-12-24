//! Identities and their text form.

use crate::hex;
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
/// The rule is on the hash, whose hex digits are the text form too. Only `333`
/// is taken; no other prefix means anything to the protocol.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Prefix {
    /// The hash starts with the hex digits `333`: an identity the network takes.
    Faithful,
    /// Anything else: not an identity of the network.
    Plain,
}

/// Length of an identity's text: the 64 hex digits of its hash.
pub const TEXT_LEN: usize = 64;

/// What every name starts with: the one thing the network fixes in it.
pub const NAME_START: &str = "333";

/// How many digits of its introducer's name an invitation carries. 13 of the
/// 16 vary, 52 bits, so a node that answers in the introducer's place needs
/// about 2^52 tries to make a name that fits.
pub const PIN_LEN: usize = 16;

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
    /// more. Its text starts with the same digits.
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

    /// The text form: the hash itself, 64 lowercase hex digits.
    #[must_use]
    pub fn text(&self) -> String {
        hex::encode(&self.0)
    }

    /// Whether the text form starts with `start` (case-blind).
    ///
    /// An invitation pins its introducer by the first [`PIN_LEN`] digits of its text.
    #[must_use]
    pub fn starts_with(&self, start: &str) -> bool {
        self.text().starts_with(&start.to_ascii_lowercase())
    }

    /// Reads the text form as a program wrote it, in either case; `None` for
    /// anything but 64 hex digits. What a person typed or pasted goes through
    /// [`Self::typed`], which says what is wrong with it.
    #[must_use]
    pub fn parse(text: &str) -> Option<Self> {
        Some(Self(hex::decode(text)?.try_into().ok()?))
    }

    /// Reads a name a person typed or pasted: spaces, line breaks and capitals
    /// do not matter.
    ///
    /// # Errors
    /// What is wrong with it. A wrong digit in its place cannot be told: the
    /// text carries no check digits, and such a name is just not found.
    pub fn typed(text: &str) -> Result<Self, NameFault> {
        let name = digits(text)?;
        Self::parse(&name).ok_or(NameFault::Length(name.len()))
    }
}

/// What is wrong with a name a person typed.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NameFault {
    /// It does not start with `333`.
    Start,
    /// It holds this character, which no name does: only `0` to `9` and `a` to `f`.
    Letter(char),
    /// It is this many digits long; a name has [`TEXT_LEN`].
    Length(usize),
}

/// The digits of a typed name, or of its start: no spaces, lowercase, `333` first.
fn digits(text: &str) -> Result<String, NameFault> {
    let name: String = text.chars().filter(|c| !c.is_whitespace()).collect::<String>().to_lowercase();
    if !name.starts_with(NAME_START) {
        return Err(NameFault::Start);
    }
    match name.chars().find(|c| !c.is_ascii_hexdigit()) {
        Some(c) => Err(NameFault::Letter(c)),
        None => Ok(name),
    }
}

/// The start of its introducer's name that an invitation carries, as typed:
/// [`PIN_LEN`] digits or more.
///
/// # Errors
/// What is wrong with it.
pub fn typed_pin(text: &str) -> Result<String, NameFault> {
    let pin = digits(text)?;
    if (PIN_LEN..=TEXT_LEN).contains(&pin.len()) { Ok(pin) } else { Err(NameFault::Length(pin.len())) }
}

/// The start of a name, where a whole one does not fit: twelve digits, nine of
/// which tell names apart, and as many more as leave six behind all its 3s, so a
/// name found with many 3s shows every one of them.
#[must_use]
pub fn name_start(text: &str) -> &str {
    let threes = text.bytes().take_while(|b| *b == b'3').count();
    text.get(..(threes + 6).max(12)).unwrap_or(text)
}

/// A name shortened in its middle: [`name_start`], then its last four digits.
#[must_use]
pub fn name_short(text: &str) -> String {
    let start = name_start(text);
    match text.len().checked_sub(4).and_then(|at| text.get(at..)) {
        Some(end) if start.len() + 5 < text.len() => alloc::format!("{start}…{end}"),
        _ => text.into(),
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
    fn the_text_is_the_hash() {
        let mut b = [0x33u8; 32];
        b[4] = 0x3a;
        b[31] = 0x0f;
        let id = Identity(b);
        let text = id.text();
        assert_eq!(text, alloc::format!("3333333333{}0f", "33".repeat(26)).replacen("3333333333", "333333333a", 1));
        assert_eq!(text.len(), TEXT_LEN);
        assert_eq!(text.bytes().take_while(|c| *c == b'3').count(), usize::from(id.threes()), "its 3s are the text's");
        assert_eq!(Identity::parse(&text), Some(id));
        assert_eq!(Identity::parse(&text.to_ascii_uppercase()), Some(id));
        assert_eq!((Identity::parse(&text[1..]), Identity::parse(&text[2..])), (None, None));
        assert!(id.starts_with(&text[..PIN_LEN].to_ascii_uppercase()));
        assert!(!id.starts_with("33333333333"));
    }

    #[test]
    fn a_typed_name_is_read_whatever_its_spaces_and_case_and_a_wrong_one_says_why() {
        let id = Identity([0x33; 32]);
        let text = id.text();
        let spaced: String = text.to_uppercase().chars().flat_map(|c| [c, ' ']).collect();
        assert_eq!(Identity::typed(&alloc::format!("\n {spaced}\t")), Ok(id));
        assert_eq!(Identity::typed(&text[..63]), Err(NameFault::Length(63)));
        assert_eq!(Identity::typed(&alloc::format!("{text}ab")), Err(NameFault::Length(66)));
        assert_eq!(Identity::typed(&text.replacen("333", "334", 1)), Err(NameFault::Start));
        assert_eq!(Identity::typed(""), Err(NameFault::Start));
        assert_eq!(Identity::typed(&alloc::format!("333x{}", &text[4..])), Err(NameFault::Letter('x')));
        assert_eq!(Identity::typed("333é"), Err(NameFault::Letter('é')));
        assert_eq!(typed_pin(" 3333 ABCD 3333 0123 ").as_deref(), Ok("3333abcd33330123"));
        assert_eq!(typed_pin("3333abcd3333012"), Err(NameFault::Length(15)));
        assert_eq!(typed_pin(&text).as_deref(), Ok(text.as_str()));
    }

    #[test]
    fn a_shortened_name_shows_all_its_threes_and_digits_after_them() {
        let name = |threes: usize| alloc::format!("{}{}", "3".repeat(threes), &"a01b2c4d5e6f".repeat(6)[..TEXT_LEN - threes]);
        assert_eq!(name_start(&name(3)), "333a01b2c4d5");
        assert_eq!(name_start(&name(9)), "333333333a01b2c");
        assert_eq!(name_short(&name(9)), "333333333a01b2c…b2c4");
        assert_eq!(name_start(&name(12)).len(), 18);
        assert_eq!(name_short(&"3".repeat(64)), "3".repeat(64));
        assert_eq!((name_short("abc").as_str(), name_start("abc")), ("abc", "abc"));
    }
}
