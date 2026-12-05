//! The fonts 333 Standard carries, made from the same OFL sources as the 333
//! site. Wanted Sans is the text face, Latin and Hangul drawn as one family, so
//! the window reads like the site; Martian Mono draws node names and addresses.
//! The Latin faces are instances of the site's variable files at weight 400 and
//! 600, and the figures' digits at 800. The Hangul regular keeps every syllable and the semibold only the
//! syllables of the window's own words, both instances of the whole variable
//! Wanted Sans (the site carries only the syllables of its own pages).

use crate::util::{Result, at, put};
use allsorts::binary::read::ReadScope;
use allsorts::font::{Font, MatchingPresentation};
use allsorts::font_data::{DynamicFontTableProvider, FontData};
use allsorts::subset::{CmapTarget, SubsetProfile, subset};
use allsorts::tables::variable_fonts::fvar::FvarTable;
use allsorts::tables::{Fixed, FontTableProvider, OpenTypeFont};
use std::path::Path;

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

/// Makes every font into `out`: `site` is the site's font folder, `wanted` the
/// whole variable Wanted Sans (WantedSansVariable.ttf).
///
/// # Errors
/// When a source font is missing or cannot be read.
pub(crate) fn make(site: &Path, wanted: &Path, out: &Path) -> Result {
    let latin = read(&site.join("wanted-sans-latin.woff2"))?;
    for (weight, name) in [(400.0, "WantedSans-400.ttf"), (600.0, "WantedSans-600.ttf")] {
        put(&out.join(name), &instance(&provider(&latin, 0)?, &[(b"wght", weight)])?, 0o644)?;
    }
    // The figures (believers, neighbours) at the weight the site gives its counts.
    let heavy = instance(&provider(&latin, 0)?, &[(b"wght", 800.0)])?;
    put(&out.join("WantedSans-Figure.ttf"), &cut(&heavy, ('0'..='9').chain(",.%~\u{2013} ".chars()))?, 0o644)?;
    let mono = read(&site.join("martian-mono.woff2"))?;
    put(&out.join("MartianMono-400.ttf"), &instance(&provider(&mono, 0)?, &[(b"wght", 400.0), (b"wdth", 100.0)])?, 0o644)?;
    let marks: Vec<char> = ('\u{3000}'..'\u{3040}').chain('\u{3131}'..'\u{3190}').chain(['\u{2026}', '\u{b7}', '\u{203b}']).collect();
    let whole = read(wanted)?;
    let regular = instance(&provider(&whole, 0)?, &[(b"wght", 400.0)])?;
    put(&out.join("WantedSans-Hangul-400.ttf"), &cut(&regular, ('\u{AC00}'..='\u{D7A3}').chain(marks.iter().copied()))?, 0o644)?;
    let semibold = instance(&provider(&whole, 0)?, &[(b"wght", 600.0)])?;
    put(&out.join("WantedSans-Hangul-600.ttf"), &cut(&semibold, catalog_syllables().into_iter().chain(marks))?, 0o644)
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
