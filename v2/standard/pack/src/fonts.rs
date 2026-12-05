//! The fonts 333 Standard carries, made from the same OFL sources as the 333
//! site. Atkinson Hyperlegible Next (regular and semibold) is the text face:
//! letters that cannot be mistaken for one another, which matters in addresses
//! and identities. Fraunces, cut to the digits at weight 560, draws the 333 mark
//! as the site does. Noto Sans KR is the Korean face: the regular keeps every
//! Hangul syllable and is cut from the static Noto Sans KR Regular of the same
//! Noto CJK release, the semibold keeps the syllables of the window's own
//! words and is an instance of the variable collection at weight 600 (there is
//! no static 600).
//!
//! Why: allsorts writes an instance with every subroutine inlined into each
//! glyph (a subroutine of a variable font may hold blends), which made the
//! regular three times larger (1.7 to 5.0 MB) and the semibold of KS X 1001's
//! 2,350 syllables 0.85 MB. Its subsetter keeps the subroutines a static font
//! already has, and the semibold only ever draws the window's words.

use crate::util::{Result, at, put};
use allsorts::binary::read::ReadScope;
use allsorts::font::{Font, MatchingPresentation};
use allsorts::font_data::{DynamicFontTableProvider, FontData};
use allsorts::subset::{CmapTarget, SubsetProfile, subset, whole_font};
use allsorts::tables::variable_fonts::fvar::FvarTable;
use allsorts::tables::{Fixed, FontTableProvider, OpenTypeFont};
use std::path::Path;

/// The face of the Noto Sans CJK collection that is Korean.
const NOTO_KR: usize = 1;

fn read(path: &Path) -> Result<Vec<u8>> {
    std::fs::read(path).map_err(at(path))
}

fn provider<'a>(data: &'a [u8], index: usize) -> Result<DynamicFontTableProvider<'a>> {
    let font = ReadScope::new(data).read::<FontData<'_>>().map_err(|e| e.to_string())?;
    font.table_provider(index).map_err(|e| e.to_string())
}

/// A static instance of a variable font at `at` (axis tag, value); the other
/// axes stay at their defaults.
fn instance(provider: &impl FontTableProvider, at: &[(&[u8; 4], f32)]) -> Result<Vec<u8>> {
    let fvar = provider.read_table_data(allsorts::tag::FVAR).map_err(|e| e.to_string())?;
    let fvar = ReadScope::new(&fvar).read::<FvarTable<'_>>().map_err(|e| e.to_string())?;
    let tuple: Vec<Fixed> = fvar
        .axes()
        .map(|axis| at.iter().find(|(tag, _)| u32::from_be_bytes(**tag) == axis.axis_tag).map_or(axis.default_value, |(_, v)| Fixed::from(*v)))
        .collect();
    allsorts::variations::instance(provider, &tuple).map(|(bytes, _)| bytes).map_err(|e| e.to_string())
}

/// `font` cut to the characters of `wanted`, keeping the tables a valid font
/// needs and a Unicode character map.
fn cut(font: &[u8], wanted: impl Iterator<Item = char>) -> Result<Vec<u8>> {
    let scope = ReadScope::new(font).read::<OpenTypeFont<'_>>().map_err(|e| e.to_string())?;
    let p = scope.table_provider(0).map_err(|e| e.to_string())?;
    let mut f = Font::new(Box::new(p)).map_err(|e| e.to_string())?;
    let mut glyphs: Vec<u16> = wanted.map(|c| f.lookup_glyph_index(c, MatchingPresentation::NotRequired, None).0).filter(|g| *g != 0).collect();
    glyphs.push(0);
    glyphs.sort_unstable();
    glyphs.dedup();
    subset(&f.font_table_provider, &glyphs, &SubsetProfile::Minimal, CmapTarget::Unicode).map_err(|e| e.to_string())
}

/// The window's words.
const CATALOG: &str = include_str!("../../catalog.txt");

/// The Hangul syllables of the window's own words. The semibold face draws only
/// those (names, the state line, buttons); a syllable it lacks falls back to the
/// regular face, and the window's test of its fonts fails on any word of the
/// catalogue the semibold cannot draw, so a new word means running this again.
fn catalog_syllables() -> Vec<char> {
    let mut s: Vec<char> = CATALOG.chars().filter(|c| ('\u{AC00}'..='\u{D7A3}').contains(c)).collect();
    s.sort_unstable();
    s.dedup();
    s
}

/// Makes every font into `out`: `noto` is the variable Noto Sans CJK collection,
/// `noto_kr` the static Noto Sans KR Regular of the same release.
///
/// # Errors
/// When a source font is missing or cannot be read.
pub(crate) fn make(site: &Path, noto: &Path, noto_kr: &Path, out: &Path) -> Result {
    for weight in ["400", "600"] {
        let data = read(&site.join(format!("atkinson-{weight}.woff2")))?;
        let p = provider(&data, 0)?;
        let tags = p.table_tags().ok_or("no table list")?;
        put(&out.join(format!("Atkinson-{weight}.ttf")), &whole_font(&p, &tags).map_err(|e| e.to_string())?, 0o644)?;
    }
    let data = read(&site.join("fraunces.woff2"))?;
    let fixed = instance(&provider(&data, 0)?, &[(b"wght", 560.0), (b"opsz", 24.0), (b"SOFT", 0.0), (b"WONK", 0.0)])?;
    put(&out.join("Fraunces-Mark.ttf"), &cut(&fixed, '0'..='9')?, 0o644)?;
    let marks: Vec<char> = ('\u{3000}'..'\u{3040}').chain('\u{3131}'..'\u{3190}').chain(['\u{2026}', '\u{b7}', '\u{203b}']).collect();
    let regular = read(noto_kr)?;
    put(&out.join("NotoSansKR-Regular.otf"), &cut(&regular, ('\u{AC00}'..='\u{D7A3}').chain(marks.iter().copied()))?, 0o644)?;
    let semibold = instance(&provider(&read(noto)?, NOTO_KR)?, &[(b"wght", 600.0)])?;
    put(&out.join("NotoSansKR-SemiBold.otf"), &cut(&semibold, catalog_syllables().into_iter().chain(marks))?, 0o644)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_catalogue_syllables_are_each_once() {
        let s = catalog_syllables();
        assert!(s.contains(&'연') && s.contains(&'결') && !s.contains(&'a'));
        assert!(s.windows(2).all(|w| w.first() < w.get(1)));
    }
}
