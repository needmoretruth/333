//! The fonts 333 Standard carries, the NMT ecosystem's faces as its sites draw
//! them (the shared design's `--font-ui` and `--font-mono`), so the window reads
//! like the333.dev and every NMT product. IBM Plex Sans draws Latin text and
//! IBM Plex Sans KR the Hangul (the sites' "NMT Hangul" is the same face, cut
//! into pages); Liberation Mono, the monospace the sites fall to on Linux,
//! draws node names and addresses. The Latin faces are instances of the sites'
//! variable file at weight 400, 500 and 600; the Hangul regular keeps every
//! syllable, the medium and semibold only the syllables of the window's own
//! words.
//!
//! Every face is cut, and a cut face carries no name table: the faces reserve
//! their names under the OFL (Plex, Liberation), which a modified copy may not
//! use, and the window finds its faces by the names it gives them itself.

use crate::util::{Result, at, put};
use allsorts::binary::read::ReadScope;
use allsorts::font::{Font, MatchingPresentation};
use allsorts::font_data::{DynamicFontTableProvider, FontData};
use allsorts::subset::{CmapTarget, SubsetProfile, subset};
use allsorts::tables::variable_fonts::fvar::FvarTable;
use allsorts::tables::{Fixed, FontTableProvider, OpenTypeFont};
use allsorts::tag;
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

/// The window's words.
const CATALOG: &str = include_str!("../../catalog.txt");

/// The words of the manual's Korean pages, whose headings are semibold too.
const MANUAL: [&str; 17] = [
    include_str!("../../manual/ko/archive.md"),
    include_str!("../../manual/ko/backup.md"),
    include_str!("../../manual/ko/believer.md"),
    include_str!("../../manual/ko/connection.md"),
    include_str!("../../manual/ko/duties.md"),
    include_str!("../../manual/ko/encryption.md"),
    include_str!("../../manual/ko/esp32.md"),
    include_str!("../../manual/ko/finding.md"),
    include_str!("../../manual/ko/meeting-point.md"),
    include_str!("../../manual/ko/modules.md"),
    include_str!("../../manual/ko/name.md"),
    include_str!("../../manual/ko/node.md"),
    include_str!("../../manual/ko/prayer.md"),
    include_str!("../../manual/ko/running.md"),
    include_str!("../../manual/ko/tags.md"),
    include_str!("../../manual/ko/update.md"),
    include_str!("../../manual/ko/what.md"),
];

/// The Hangul syllables of the window's own words. The medium and semibold faces
/// draw only those (names, the state line, buttons); a syllable they lack falls
/// back to the regular face, and the window's test of its fonts fails on any word of the
/// catalogue the semibold cannot draw, so a new word means running this again.
fn catalog_syllables() -> Vec<char> {
    let mut s: Vec<char> = std::iter::once(CATALOG).chain(MANUAL).flat_map(str::chars).filter(|c| ('\u{AC00}'..='\u{D7A3}').contains(c)).collect();
    s.sort_unstable();
    s.dedup();
    s
}

/// Latin text: Basic Latin, Latin-1, and the punctuation the window's words use.
fn latin() -> impl Iterator<Item = char> {
    (' '..='~').chain('\u{A0}'..='\u{FF}').chain('\u{2010}'..='\u{205E}').chain(['\u{20AC}', '\u{2122}', '\u{2190}', '\u{2192}', '\u{2212}', '\u{FFFD}'])
}

/// Makes every font into `out`: `site` is the site's font folder (the shared
/// design's copy, `site/assets/fonts`), `korean` a folder holding the whole IBM
/// Plex Sans KR (`IBMPlexSansKR-Regular.ttf`, `-Medium.ttf`, `-SemiBold.ttf`)
/// and `mono` the whole Liberation Mono regular (`LiberationMono-Regular.ttf`).
///
/// # Errors
/// When a source font is missing or cannot be read.
pub(crate) fn make(site: &Path, korean: &Path, mono: &Path, out: &Path) -> Result {
    let plex = read(&site.join("plex/ibm-plex-sans-latin-wght-normal.woff2"))?;
    for (weight, name) in [(400.0, "Plex-400.ttf"), (500.0, "Plex-500.ttf"), (600.0, "Plex-600.ttf")] {
        put(&out.join(name), &cut(&instance(&provider(&plex, 0)?, &[(b"wght", weight)])?, latin())?, 0o644)?;
    }
    put(&out.join("Mono-400.ttf"), &cut(&read(mono)?, latin())?, 0o644)?;
    let marks: Vec<char> = ('\u{3000}'..'\u{3040}').chain('\u{3131}'..'\u{3190}').chain(['\u{2026}', '\u{b7}', '\u{203b}']).collect();
    let regular = read(&korean.join("IBMPlexSansKR-Regular.ttf"))?;
    put(&out.join("PlexKR-400.ttf"), &cut(&regular, ('\u{AC00}'..='\u{D7A3}').chain(marks.iter().copied()))?, 0o644)?;
    for (file, name) in [("IBMPlexSansKR-Medium.ttf", "PlexKR-500.ttf"), ("IBMPlexSansKR-SemiBold.ttf", "PlexKR-600.ttf")] {
        put(&out.join(name), &cut(&read(&korean.join(file))?, catalog_syllables().into_iter().chain(marks.iter().copied()))?, 0o644)?;
    }
    Ok(())
}

/// Makes the fonts of the window's second look into `out`: Hangul from the whole
/// Orbit (`orbit`), Latin from the whole Chakra Petch Regular (`latin_face`), whose
/// strokes are as thick, and names of nodes from the whole IBM Plex Mono Regular
/// (`mono`). Orbit's own Latin is as wide as its Hangul and its N reads as another
/// letter.
///
/// # Errors
/// When a source font is missing or cannot be read.
pub(crate) fn make_second(orbit: &Path, latin_face: &Path, mono: &Path, out: &Path) -> Result {
    let hangul = ('\u{AC00}'..='\u{D7A3}').chain('\u{3000}'..'\u{3040}').chain('\u{3131}'..'\u{3190}');
    put(&out.join("Orbit-400.ttf"), &cut(&read(orbit)?, hangul)?, 0o644)?;
    put(&out.join("Chakra-400.ttf"), &cut(&read(latin_face)?, latin())?, 0o644)?;
    put(&out.join("PlexMono-400.ttf"), &cut(&read(mono)?, latin())?, 0o644)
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
