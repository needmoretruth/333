//! The fonts, carried inside the program (all SIL Open Font License 1.1, see
//! `fonts/`): Wanted Sans for text, Latin and Hangul, as on the 333 site, and
//! Martian Mono for node names and addresses. `n333-pack fonts` builds them. No
//! system font is read, so the window looks the same on every desktop.

use egui::{FontData, FontDefinitions, FontFamily};
use std::sync::Arc;

const TEXT: &[u8] = include_bytes!("../../fonts/WantedSans-400.ttf");
const TEXT_STRONG: &[u8] = include_bytes!("../../fonts/WantedSans-600.ttf");
const HANGUL: &[u8] = include_bytes!("../../fonts/WantedSans-Hangul-400.ttf");
const HANGUL_STRONG: &[u8] = include_bytes!("../../fonts/WantedSans-Hangul-600.ttf");
const MONO: &[u8] = include_bytes!("../../fonts/MartianMono-400.ttf");
const FIGURE: &[u8] = include_bytes!("../../fonts/WantedSans-Figure.ttf");

/// The semibold family: names, the state line, buttons.
#[must_use]
pub fn strong() -> FontFamily {
    FontFamily::Name("strong".into())
}

/// The figures' family: digits at weight 800, as the site's counts.
#[must_use]
pub fn figure() -> FontFamily {
    FontFamily::Name("figure".into())
}

/// Every font and family the window uses.
#[must_use]
pub fn definitions() -> FontDefinitions {
    let mut fonts = FontDefinitions::empty();
    let faces = [("text", TEXT), ("text-strong", TEXT_STRONG), ("hangul", HANGUL), ("hangul-strong", HANGUL_STRONG), ("mono", MONO), ("figure", FIGURE)];
    for (name, bytes) in faces {
        fonts.font_data.insert(name.into(), Arc::new(FontData::from_static(bytes)));
    }
    let family = |faces: &[&str]| faces.iter().map(|f| (*f).to_string()).collect::<Vec<_>>();
    fonts.families.insert(FontFamily::Proportional, family(&["text", "hangul"]));
    fonts.families.insert(strong(), family(&["text-strong", "hangul-strong", "hangul"]));
    fonts.families.insert(figure(), family(&["figure", "text-strong", "hangul-strong", "hangul"]));
    fonts.families.insert(FontFamily::Monospace, family(&["mono", "text", "hangul"]));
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

    /// The semibold face keeps only the syllables of the window's words (a
    /// smaller package), so a new Korean word needs `n333-pack fonts` again:
    /// else it shows in the regular weight where the rest is semibold.
    #[test]
    fn the_korean_faces_draw_every_word_of_the_window() {
        let catalog = include_str!("../../catalog.txt");
        assert!(lacks(HANGUL, "가힣똠").is_empty(), "the regular face keeps every syllable");
        assert_eq!(lacks(HANGUL_STRONG, catalog), Vec::<char>::new(), "run n333-pack fonts again");
    }
}
