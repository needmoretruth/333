//! The fonts 333 Standard carries, the NMT ecosystem's faces as its sites draw
//! them (the shared design's `--font-ui`), so the window reads
//! like the333.dev and every NMT product. IBM Plex Sans draws Latin, Cyrillic
//! and Greek text and IBM Plex Sans KR the Hangul (the sites' "NMT Hangul" is the
//! same face, cut into pages); IBM Plex Sans JP, SC and TC draw the characters of
//! Japanese and of simplified and traditional Chinese, each its own way;
//! IBM Plex Mono, of the same family, draws node names and addresses: the shared
//! design leaves its monospace to each computer, and what Linux has looks like a
//! terminal beside Plex. The regular faces keep every character they have, because people
//! write anything in a letter; the medium and semibold of Korean, Japanese and
//! Chinese keep those in common use.
//!
//! Every face is cut, and a cut face carries no name table: the faces reserve
//! their names under the OFL, which a modified copy may not
//! use, and the window finds its faces by the names it gives them itself.

use crate::util::{Result, at, put};
use allsorts::binary::read::ReadScope;
use allsorts::font::{Font, MatchingPresentation};
use allsorts::subset::{CmapTarget, SubsetProfile, subset};
use allsorts::tables::OpenTypeFont;
use allsorts::tag;
use std::path::Path;

fn read(path: &Path) -> Result<Vec<u8>> {
    std::fs::read(path).map_err(at(path))
}

/// The tables a cut face keeps: what a valid font needs, less its name.
const KEPT: [u32; 6] = [tag::CMAP, tag::HEAD, tag::HHEA, tag::HMTX, tag::MAXP, tag::POST];

/// `font` cut to the characters of `wanted`, keeping the tables a valid font
/// needs and a Unicode character map, and no name.
fn cut(font: &[u8], wanted: impl Iterator<Item = char>) -> Result<Vec<u8>> {
    let scope = ReadScope::new(font).read::<OpenTypeFont<'_>>().map_err(|e| e.to_string())?;
    let p = scope.table_provider(0).map_err(|e| e.to_string())?;
    let mut f = Font::new(Box::new(p)).map_err(|e| e.to_string())?;
    let mut glyphs: Vec<u16> = wanted.map(|c| f.lookup_glyph_index(c, MatchingPresentation::NotRequired, None).0).filter(|g| *g != 0).collect();
    glyphs.push(0);
    glyphs.sort_unstable();
    glyphs.dedup();
    subset(&f.font_table_provider, &glyphs, &SubsetProfile::Custom(KEPT.to_vec()), CmapTarget::Unicode).map_err(|e| e.to_string())
}

/// How far IBM Plex Sans stands over and under its line. The window puts each face in
/// the middle of the row by its own two figures; with the same ones the characters of
/// Japanese and Chinese stand on the line of the letters and figures between them, and
/// make no row taller.
const LEVEL: [i16; 3] = [1025, -275, 0];

/// `font` (of 1000 units, as every Plex) with the ascent, descent and gap of [`LEVEL`].
fn level(mut font: Vec<u8>) -> Result<Vec<u8>> {
    let word = |b: &[u8], at: usize| b.get(at..at + 4).and_then(|w| w.try_into().ok()).map(u32::from_be_bytes).ok_or("a font cut short");
    let tables = usize::from(u16::from_be_bytes([*font.get(4).ok_or("no font")?, *font.get(5).ok_or("no font")?]));
    let record = (0..tables).map(|i| 12 + 16 * i).find(|r| font.get(*r..r + 4) == Some(b"hhea")).ok_or("a font without hhea")?;
    let (start, len) = (word(&font, record + 8)? as usize, word(&font, record + 12)? as usize);
    let table = font.get_mut(start..start + len).ok_or("a font cut short")?;
    for (at, v) in [4, 6, 8].into_iter().zip(LEVEL) {
        table.get_mut(at..at + 2).ok_or("a short hhea")?.copy_from_slice(&v.to_be_bytes());
    }
    let sum = table.chunks(4).fold(0_u32, |sum, c| {
        let mut w = [0; 4];
        w.iter_mut().zip(c).for_each(|(to, from)| *to = *from);
        sum.wrapping_add(u32::from_be_bytes(w))
    });
    font.get_mut(record + 4..record + 8).ok_or("a font cut short")?.copy_from_slice(&sum.to_be_bytes());
    Ok(font)
}

/// The characters of the double-byte codes whose first byte is in `rows`: those of the
/// national set. Below 0xA1 a second byte is one of Big5's, and of the others only of
/// the rare characters added to them later.
fn rows(encoding: &'static encoding_rs::Encoding, rows: std::ops::RangeInclusive<u8>) -> Vec<char> {
    let from = if encoding == encoding_rs::BIG5 { 0x40 } else { 0xA1 };
    let codes = rows.flat_map(|row| (from..=0xFE_u8).map(move |at| [row, at]));
    codes.filter_map(|c| encoding.decode_without_bom_handling_and_without_replacement(&c)?.chars().next()).filter(|c| *c >= '\u{2000}').collect()
}

/// The characters of the medium and semibold faces of a language: the `common` ones,
/// which hold nearly every word people write, and the few others of the window's own
/// words in it. The titles of plugins and of what they show are in these faces, so the
/// window's words alone are not enough. A rarer one falls back to the regular face.
fn heavy(common: Vec<char>, words: &str, of: impl Fn(char) -> bool) -> Vec<char> {
    let mut s: Vec<char> = common.into_iter().chain(words.chars()).filter(|c| of(*c)).collect();
    s.sort_unstable();
    s.dedup();
    s
}

/// The 2,350 syllables of KS X 1001.
fn heavy_syllables() -> Vec<char> {
    heavy(rows(encoding_rs::EUC_KR, 0xB0..=0xC8), include_str!("../../catalog.txt"), |c| ('\u{AC00}'..='\u{D7A3}').contains(&c))
}

/// Latin text: Basic Latin, Latin-1, and the punctuation the window's words use.
fn latin() -> impl Iterator<Item = char> {
    (' '..='~').chain('\u{A0}'..='\u{FF}').chain('\u{2010}'..='\u{205E}').chain(['\u{20AC}', '\u{2122}', '\u{2190}', '\u{2192}', '\u{2212}', '\u{FFFD}'])
}

/// Every character a face has from `first` on.
fn every(first: char) -> impl Iterator<Item = char> {
    first..='\u{2FFFF}'
}

/// The words of the window and of its manual in the language `code`.
fn words(code: &str) -> Result<String> {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("..");
    let mut all = String::from_utf8_lossy(&read(&root.join(format!("words/{code}.txt")))?).into_owned();
    let pages = root.join("manual").join(code);
    for page in std::fs::read_dir(&pages).map_err(at(&pages))?.flatten() {
        all.push_str(&String::from_utf8_lossy(&read(&page.path())?));
    }
    Ok(all)
}

/// The marks of Korean, Japanese and Chinese text.
fn marks() -> impl Iterator<Item = char> {
    ('\u{3000}'..'\u{3040}').chain(['\u{2026}', '\u{b7}', '\u{203b}'])
}

/// Makes every font into `out` from the folder `whole`, which holds them as their makers
/// give them: IBM Plex Sans, its KR, JP, SC and TC as `IBMPlexSans*-Regular.ttf`,
/// `-Medium.ttf` and `-SemiBold.ttf`, and `IBMPlexMono-Regular.ttf`.
///
/// # Errors
/// When a source font is missing or cannot be read.
pub(crate) fn make(whole: &Path, out: &Path) -> Result {
    let face = |name: &str, weight: &str| read(&whole.join(format!("{name}-{weight}.ttf")));
    let weights = [("Regular", "400"), ("Medium", "500"), ("SemiBold", "600")];
    for (weight, number) in weights {
        put(&out.join(format!("Plex-{number}.ttf")), &cut(&face("IBMPlexSans", weight)?, every(' '))?, 0o644)?;
    }
    put(&out.join("Mono-400.ttf"), &cut(&face("IBMPlexMono", "Regular")?, latin())?, 0o644)?;
    let korean: Vec<char> = marks().chain('\u{3131}'..'\u{3190}').collect();
    for (weight, number) in weights {
        let syllables = if number == "400" { ('\u{AC00}'..='\u{D7A3}').collect() } else { heavy_syllables() };
        let font = cut(&face("IBMPlexSansKR", weight)?, syllables.into_iter().chain(korean.iter().copied()))?;
        put(&out.join(format!("PlexKR-{number}.ttf")), &font, 0o644)?;
    }
    let languages =
        [("JP", "ja", encoding_rs::EUC_JP, 0xB0..=0xCF), ("SC", "zh-Hans", encoding_rs::GBK, 0xB0..=0xD7), ("TC", "zh-Hant", encoding_rs::BIG5, 0xA4..=0xC6)];
    for (name, code, encoding, common) in languages {
        for (weight, number) in weights {
            let font = face(&format!("IBMPlexSans{name}"), weight)?;
            let font = if number == "400" {
                cut(&font, every('\u{2000}'))?
            } else {
                let common = heavy(rows(encoding, common.clone()), &words(code)?, |c| c >= '\u{2000}');
                cut(&font, common.into_iter().chain(marks()).chain('\u{3040}'..'\u{3130}').chain('\u{FF00}'..'\u{FFF0}'))?
            };
            put(&out.join(format!("Plex{name}-{number}.ttf")), &level(font)?, 0o644)?;
        }
        // The language's name in itself, for the list of languages in any language.
        let name_of = match name {
            "JP" => "日本語",
            "SC" => "简体中文",
            _ => "繁體中文",
        };
        put(&out.join(format!("Name{name}.ttf")), &level(cut(&face(&format!("IBMPlexSans{name}"), "Regular")?, name_of.chars())?)?, 0o644)?;
    }
    Ok(())
}

/// Makes one font for the folder of a look (`spec/look.md`) from the whole `font`:
/// its Latin letters, or its Hangul with the marks that go with it.
///
/// # Errors
/// When the font is missing or cannot be read.
pub(crate) fn cut_one(font: &Path, latin_letters: bool, out: &Path) -> Result {
    let hangul = ('\u{AC00}'..='\u{D7A3}').chain('\u{3000}'..'\u{3040}').chain('\u{3131}'..'\u{3190}');
    let whole = read(font)?;
    let part = if latin_letters { cut(&whole, latin())? } else { cut(&whole, hangul)? };
    put(out, &part, 0o644)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_catalogue_syllables_are_each_once() {
        let s = heavy_syllables();
        assert!(s.contains(&'연') && s.contains(&'결') && !s.contains(&'a'));
        assert!(s.windows(2).all(|w| w.first() < w.get(1)));
        assert_eq!(rows(encoding_rs::EUC_KR, 0xB0..=0xC8).len(), 2350);
    }
}
