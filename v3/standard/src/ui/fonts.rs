//! The fonts, carried inside the program (all SIL Open Font License 1.1, see
//! `fonts/`): the NMT ecosystem's faces, as the333.dev and every NMT site draw
//! them. IBM Plex Sans for Latin text, IBM Plex Sans KR for Hangul, Liberation
//! Mono for node names and addresses. `n333-pack fonts` builds them. No system
//! font is read, so the window looks the same on every desktop.

use super::look::Look;
use egui::{FontData, FontDefinitions, FontFamily};
use std::sync::Arc;

const TEXT: &[u8] = include_bytes!("../../fonts/Plex-400.ttf");
const TEXT_MEDIUM: &[u8] = include_bytes!("../../fonts/Plex-500.ttf");
const TEXT_STRONG: &[u8] = include_bytes!("../../fonts/Plex-600.ttf");
const HANGUL: &[u8] = include_bytes!("../../fonts/PlexKR-400.ttf");
const HANGUL_MEDIUM: &[u8] = include_bytes!("../../fonts/PlexKR-500.ttf");
const HANGUL_STRONG: &[u8] = include_bytes!("../../fonts/PlexKR-600.ttf");
const MONO: &[u8] = include_bytes!("../../fonts/Mono-400.ttf");
const ORBIT: &[u8] = include_bytes!("../../fonts/Orbit-400.ttf");
const CHAKRA: &[u8] = include_bytes!("../../fonts/Chakra-400.ttf");
const PLEX_MONO: &[u8] = include_bytes!("../../fonts/PlexMono-400.ttf");

/// The name a look calls each file by, and the file.
const FILES: [(&str, &[u8]); 10] = [
    ("text", TEXT),
    ("text-medium", TEXT_MEDIUM),
    ("text-strong", TEXT_STRONG),
    ("hangul", HANGUL),
    ("hangul-medium", HANGUL_MEDIUM),
    ("hangul-strong", HANGUL_STRONG),
    ("mono", MONO),
    ("orbit", ORBIT),
    ("chakra", CHAKRA),
    ("plex-mono", PLEX_MONO),
];

/// The semibold family (600): headings, the state line, figures.
#[must_use]
pub fn strong() -> FontFamily {
    FontFamily::Name("strong".into())
}

/// The medium family (500): buttons and the names of rows, as the shared
/// design sets them.
#[must_use]
pub fn medium() -> FontFamily {
    FontFamily::Name("medium".into())
}

/// The figures' family: the shared design's stat figures are its text face at
/// 600.
#[must_use]
pub fn figure() -> FontFamily {
    strong()
}

/// Every family of `look`, and the fonts they need.
#[must_use]
pub fn definitions(look: &Look) -> FontDefinitions {
    let mut fonts = FontDefinitions::empty();
    let f = &look.faces;
    for (family, names) in [(FontFamily::Proportional, f.text), (medium(), f.medium), (strong(), f.strong), (FontFamily::Monospace, f.mono)] {
        for (name, bytes) in FILES.iter().filter(|(n, _)| names.contains(n)) {
            fonts.font_data.entry((*name).into()).or_insert_with(|| Arc::new(FontData::from_static(bytes)));
        }
        fonts.families.insert(family, names.iter().map(|n| (*n).to_string()).collect());
    }
    fonts
}

#[cfg(test)]
mod tests {
    use super::*;
    use skrifa::{FontRef, MetadataProvider};

    fn lacks(font: &[u8], text: &str) -> Vec<char> {
        let charmap = FontRef::new(font).map(|f| f.charmap()).ok();
        let mut out: Vec<char> =
            text.chars().filter(|c| ('\u{AC00}'..='\u{D7A3}').contains(c)).filter(|c| charmap.as_ref().and_then(|m| m.map(*c)).is_none()).collect();
        out.dedup();
        out
    }

    #[test]
    fn every_look_names_fonts_there_are() {
        for look in [&super::super::look::STANDARD, &super::super::anon::ANON] {
            let made = definitions(look);
            assert!(made.families.values().flatten().all(|n| made.font_data.contains_key(n)), "{}", look.word);
        }
    }

    /// The medium and semibold faces keep only the syllables of the window's
    /// words (a smaller package), so a new Korean word needs `n333-pack fonts`
    /// again: else it shows in the regular weight where the rest is heavier.
    #[test]
    fn the_korean_faces_draw_every_word_of_the_window() {
        let mut catalog = include_str!("../../catalog.txt").to_string();
        for s in crate::manual::pages(crate::catalog::Lang::Ko).iter().flat_map(|p| &p.sections) {
            catalog.push_str(&s.title);
            for b in s.brief.iter().chain(&s.more) {
                catalog.push_str(&crate::manual::words(b));
            }
        }
        assert_eq!(lacks(ORBIT, &catalog), Vec::<char>::new(), "the second look draws them all in its own face");
        // What only a look with pillars says is never in these.
        let catalog: String = catalog.lines().filter(|l| !l.starts_with("pillar.")).collect();
        assert!(lacks(HANGUL, "가힣똠").is_empty(), "the regular face keeps every syllable");
        assert_eq!(lacks(HANGUL_STRONG, &catalog), Vec::<char>::new(), "run n333-pack fonts again");
        assert_eq!(lacks(HANGUL_MEDIUM, &catalog), Vec::<char>::new(), "run n333-pack fonts again");
    }
}
