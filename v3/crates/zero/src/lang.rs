//! Language packs for the board's screen.
//!
//! The board speaks English, and its default firmware has no screen at all. A
//! screen is a module (`333-nano esp32 add screen` writes the firmware built
//! with it), and so is any other language: `333-nano esp32 add ko` builds a
//! [`Pack`] on the computer, with the words and the glyphs of only the letters
//! they use, and puts it into the board over the cable. The board keeps it in
//! its own flash beside its settings and the screen reads it if it is there, so
//! a language needs no other firmware and costs a board without it nothing.

use alloc::string::String;
use alloc::vec::Vec;
use serde::{Deserialize, Serialize};
use sha2::{Digest as _, Sha256};

/// The Korean pack's words (`lang/ko.txt`).
pub const KO: &str = include_str!("../lang/ko.txt");

/// Rows of a glyph.
pub const ROWS: usize = 13;
/// A letter, its advance in pixels, and its rows (the top bit is the left pixel).
pub type Glyph = (char, u8, [u16; ROWS]);

/// The most bytes a pack's slot takes on the board.
pub const MOST: usize = 32 * 1024;
const MAGIC: [u8; 4] = *b"3ZL1";
const HEAD: usize = 4 + 4 + 8;

/// A language for the screen.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Pack {
    /// Its code, for example `ko`.
    pub code: String,
    /// Key and text, sorted by key.
    pub words: Vec<(String, String)>,
    /// The glyphs of every letter the words use that is not ASCII, sorted.
    pub glyphs: Vec<Glyph>,
}

impl Pack {
    /// The pack of `code` from `text` (`KEY = TEXT` lines, `#` comments), with
    /// glyphs taken from `font`; the letter with no glyph there is the error.
    ///
    /// # Errors
    /// A letter the words use that `font` has no glyph for.
    pub fn build(code: &str, text: &str, font: &[Glyph]) -> Result<Self, char> {
        let mut words: Vec<(String, String)> = text
            .lines()
            .filter(|l| !l.trim_start().starts_with('#'))
            .filter_map(|l| l.split_once(" = "))
            .map(|(k, v)| (String::from(k.trim()), String::from(v.trim())))
            .collect();
        words.sort();
        let mut letters: Vec<char> = words.iter().flat_map(|(_, v)| v.chars()).filter(|c| !c.is_ascii()).collect();
        letters.sort_unstable();
        letters.dedup();
        let glyphs = letters.iter().map(|c| font.iter().find(|g| g.0 == *c).copied().ok_or(*c)).collect::<Result<_, _>>()?;
        Ok(Self { code: String::from(code), words, glyphs })
    }

    /// The text of `key`, if the pack has it.
    #[must_use]
    pub fn word(&self, key: &str) -> Option<&str> {
        self.words.binary_search_by(|(k, _)| k.as_str().cmp(key)).ok().and_then(|i| self.words.get(i)).map(|(_, v)| v.as_str())
    }

    /// The slot image: magic, length, digest, the pack.
    #[must_use]
    pub fn to_slot(&self) -> Option<Vec<u8>> {
        let body = postcard::to_allocvec(self).ok()?;
        if body.len() > MOST - HEAD {
            return None;
        }
        let mut out = Vec::with_capacity(HEAD + body.len() + 3);
        out.extend_from_slice(&MAGIC);
        out.extend_from_slice(&u32::try_from(body.len()).ok()?.to_le_bytes());
        out.extend_from_slice(Sha256::digest(&body).get(..8)?);
        out.extend_from_slice(&body);
        out.resize(out.len().div_ceil(4) * 4, 0xff);
        Some(out)
    }

    /// The pack a slot holds, if it holds a whole one.
    #[must_use]
    pub fn from_slot(slot: &[u8]) -> Option<Self> {
        if slot.get(..4)? != MAGIC {
            return None;
        }
        let len = usize::try_from(u32::from_le_bytes(slot.get(4..8)?.try_into().ok()?)).ok()?;
        let body = slot.get(HEAD..HEAD.checked_add(len)?)?;
        if Sha256::digest(body).get(..8)? != slot.get(8..16)? {
            return None;
        }
        postcard::from_bytes(body).ok()
    }
}

/// `template` with each `{}` replaced by the next of `args`.
#[must_use]
pub fn fill(template: &str, args: &[&str]) -> String {
    let mut out = String::new();
    let mut rest = template;
    let mut args = args.iter();
    while let Some((before, after)) = rest.split_once("{}") {
        out.push_str(before);
        out.push_str(args.next().copied().unwrap_or_default());
        rest = after;
    }
    out.push_str(rest);
    out
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;

    #[test]
    fn the_korean_pack_has_every_letter_and_survives_its_slot() {
        let pack = Pack::build("ko", KO, crate::hangul::SMALL).unwrap();
        assert_eq!(pack.word("believers"), Some("신자"));
        assert_eq!(pack.word("nothing"), None);
        let slot = pack.to_slot().unwrap();
        assert!(slot.len() < MOST / 4, "{} bytes", slot.len());
        assert_eq!(Pack::from_slot(&slot), Some(pack));
        let mut torn = slot;
        if let Some(b) = torn.get_mut(20) {
            *b ^= 1;
        }
        assert_eq!(Pack::from_slot(&torn), None);
        assert_eq!(Pack::build("xx", "a = 漢", crate::hangul::SMALL), Err('漢'));
    }

    #[test]
    fn templates_fill_in_order() {
        assert_eq!(fill("{}시간 {}분", &["5", "33"]), "5시간 33분");
        assert_eq!(fill("ID {}", &[]), "ID ");
    }
}
