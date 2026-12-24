//! The fonts, carried inside the program (all SIL Open Font License 1.1, see
//! `fonts/`): the NMT ecosystem's faces, as the333.dev and every NMT site draw
//! them. IBM Plex Sans for Latin text, IBM Plex Sans KR for Hangul, Liberation
//! Mono for node names and addresses. `n333-pack fonts` builds them. No system
//! font is read, so the window looks the same on every desktop.

use egui::{FontData, FontDefinitions, FontFamily};
use std::sync::Arc;

const TEXT: &[u8] = include_bytes!("../../fonts/Plex-400.ttf");
const TEXT_MEDIUM: &[u8] = include_bytes!("../../fonts/Plex-500.ttf");
const TEXT_STRONG: &[u8] = include_bytes!("../../fonts/Plex-600.ttf");
const HANGUL: &[u8] = include_bytes!("../../fonts/PlexKR-400.ttf");
const HANGUL_MEDIUM: &[u8] = include_bytes!("../../fonts/PlexKR-500.ttf");
const HANGUL_STRONG: &[u8] = include_bytes!("../../fonts/PlexKR-600.ttf");
const MONO: &[u8] = include_bytes!("../../fonts/Mono-400.ttf");

/// The name each file is called by, and the file.
const FILES: [(&str, &[u8]); 7] = [
    ("text", TEXT),
    ("text-medium", TEXT_MEDIUM),
    ("text-strong", TEXT_STRONG),
    ("hangul", HANGUL),
    ("hangul-medium", HANGUL_MEDIUM),
    ("hangul-strong", HANGUL_STRONG),
    ("mono", MONO),
];

/// The families of a look as its file names them, and the app's own fonts of each:
/// the first that has a letter draws it, so they stand behind a look's.
pub(super) const FAMILIES: [(&str, &[&str]); 4] = [
    ("text", &["text", "hangul"]),
    ("medium", &["text-medium", "hangul-medium", "hangul"]),
    ("strong", &["text-strong", "hangul-strong", "hangul"]),
    ("mono", &["mono", "text", "hangul"]),
];

/// The app's own fonts of the family `name`.
pub(super) fn carried(name: &str) -> Option<&'static [&'static str]> {
    FAMILIES.iter().find(|(n, _)| *n == name).map(|(_, names)| *names)
}

/// The file called `name`.
pub(super) fn bytes(name: &str) -> Option<&'static [u8]> {
    FILES.iter().find(|(n, _)| *n == name).map(|(_, b)| *b)
}

/// The app's own text, whatever look is worn: for what must be read in any.
#[must_use]
pub fn plain() -> FontFamily {
    FontFamily::Name("plain".into())
}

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

/// `fonts` with the app's own behind them, in these `families` ([`FAMILIES`]).
pub(super) fn with(mut fonts: FontDefinitions, families: Vec<Vec<String>>) -> FontDefinitions {
    for (name, bytes) in FILES {
        fonts.font_data.insert(name.into(), Arc::new(FontData::from_static(bytes)));
    }
    let own = FAMILIES.map(|(_, names)| names.iter().map(|n| (*n).to_string()).collect::<Vec<_>>());
    let [text, ..] = own.clone();
    fonts.families.insert(plain(), text);
    let all = [FontFamily::Proportional, medium(), strong(), FontFamily::Monospace];
    let mut given = families.into_iter();
    for (family, names) in all.into_iter().zip(own) {
        fonts.families.insert(family, given.next().filter(|n| !n.is_empty()).unwrap_or(names));
    }
    fonts
}

/// The fonts of the app's own look.
#[must_use]
pub fn own() -> FontDefinitions {
    with(FontDefinitions::empty(), Vec::new())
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
        // What only another look says, and what is said of looks, is in the regular face.
        let catalog: String = catalog.lines().filter(|l| !l.starts_with("pillar.") && !l.starts_with("looks.")).collect();
        assert!(lacks(HANGUL, "가힣똠").is_empty(), "the regular face keeps every syllable");
        assert_eq!(lacks(HANGUL_STRONG, &catalog), Vec::<char>::new(), "run n333-pack fonts again");
        assert_eq!(lacks(HANGUL_MEDIUM, &catalog), Vec::<char>::new(), "run n333-pack fonts again");
    }
}

/// `fonts` with those of plugins, `added`, behind every family, for the letters none
/// of its own has. Each was read through when it was opened.
#[must_use]
pub fn behind(mut fonts: FontDefinitions, added: &[std::path::PathBuf]) -> FontDefinitions {
    for at in added {
        if let Ok(bytes) = std::fs::read(at) {
            let name = at.to_string_lossy().into_owned();
            fonts.font_data.insert(name.clone(), Arc::new(FontData::from_owned(bytes)));
            fonts.families.values_mut().for_each(|f| f.push(name.clone()));
        }
    }
    fonts
}
