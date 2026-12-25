//! The fonts, carried inside the program (all SIL Open Font License 1.1, see
//! `fonts/`): the NMT ecosystem's faces, as the333.dev and every NMT site draw
//! them. IBM Plex Sans for Latin, Cyrillic and Greek text, IBM Plex Sans KR for
//! Hangul, Liberation Mono for node names and addresses. `n333-pack fonts` builds
//! them. No system font is read, so the window looks the same on every desktop.
//!
//! These stand in every window. The large faces of Japanese and Chinese and those of
//! other scripts ([`MORE`]) are taken up only when the window is in that language, or
//! when a letter or a name on the screen has a character of theirs ([`wanted`]): until
//! then they are pages of the program's file nobody has read.

use crate::catalog::Lang;
use egui::{FontData, FontDefinitions, FontFamily, FontId, LayerId, Shape};
use skrifa::{FontRef, MetadataProvider};
use std::collections::HashSet;
use std::path::PathBuf;
use std::sync::Arc;

macro_rules! file {
    ($name:literal) => {
        include_bytes!(concat!("../../fonts/", $name, ".ttf"))
    };
}

/// The name each file of every window is called by, and the file.
const FILES: [(&str, &[u8]); 10] = [
    ("text", file!("Plex-400")),
    ("text-medium", file!("Plex-500")),
    ("text-strong", file!("Plex-600")),
    ("hangul", file!("PlexKR-400")),
    ("hangul-medium", file!("PlexKR-500")),
    ("hangul-strong", file!("PlexKR-600")),
    ("mono", file!("Mono-400")),
    // The languages' names in themselves, for the list of languages.
    ("name-ja", file!("NameJP")),
    ("name-hans", file!("NameSC")),
    ("name-hant", file!("NameTC")),
];

/// The files taken up when they are needed. Those of Japanese and Chinese have three
/// weights; the lighter one stands behind the heavier, which keeps the characters in
/// common use.
const MORE: [(&str, &[u8]); 14] = [
    ("ja", file!("PlexJP-400")),
    ("ja-medium", file!("PlexJP-500")),
    ("ja-strong", file!("PlexJP-600")),
    ("hans", file!("PlexSC-400")),
    ("hans-medium", file!("PlexSC-500")),
    ("hans-strong", file!("PlexSC-600")),
    ("hant", file!("PlexTC-400")),
    ("hant-medium", file!("PlexTC-500")),
    ("hant-strong", file!("PlexTC-600")),
    ("arabic", file!("PlexArabic-400")),
    ("hebrew", file!("PlexHebrew-400")),
    ("thai", file!("PlexThai-400")),
    ("devanagari", file!("PlexDevanagari-400")),
    ("emoji", file!("NotoEmoji")),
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
    FILES.iter().chain(&MORE).find(|(n, _)| *n == name).map(|(_, b)| *b)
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

/// The face a language is written in, when those of every window do not have it.
#[must_use]
const fn face(lang: Lang) -> Option<&'static str> {
    match lang {
        Lang::Ja => Some("ja"),
        Lang::Hans => Some("hans"),
        Lang::Hant => Some("hant"),
        _ => None,
    }
}

/// `fonts` as the window draws with them in `lang`: the face of the language before
/// Hangul, the faces letters on the screen asked for ([`wanted`]) after it, and those
/// of plugins, `added`, behind every family, for the letters none of the app's has.
/// Each of a plugin was read through when it was opened.
#[must_use]
pub fn dressed(mut fonts: FontDefinitions, lang: Lang, taken: &[&'static str], added: &[PathBuf]) -> FontDefinitions {
    let own = face(lang);
    let faces: Vec<&str> = own.into_iter().chain(taken.iter().copied().filter(|f| Some(*f) != own)).collect();
    for (family, names) in &mut fonts.families {
        let weight = if *family == medium() {
            "-medium"
        } else if *family == strong() {
            "-strong"
        } else {
            ""
        };
        // A look moves its letters to one line: these go where it moved the app's text.
        let off = names.iter().find(|n| n.starts_with("text")).and_then(|n| fonts.font_data.get(n)).map_or(0.0, |d| d.tweak.y_offset_factor);
        let mut stand = |name: String| -> Option<String> {
            let bytes = bytes(&name)?;
            let called = if off == 0.0 { name } else { format!("{name}:{off:.3}") };
            fonts.font_data.entry(called.clone()).or_insert_with(|| {
                let mut data = FontData::from_static(bytes);
                data.tweak.y_offset_factor = off;
                Arc::new(data)
            });
            Some(called)
        };
        let mut both = |face: &str| -> Vec<String> {
            let heavy = if weight.is_empty() { None } else { stand(format!("{face}{weight}")) };
            heavy.into_iter().chain(stand(face.to_string())).collect()
        };
        let mut faces = faces.iter().map(|f| both(f));
        let first = if own.is_some() { faces.next() } else { None }.unwrap_or_default();
        let behind: Vec<String> = faces.flatten().collect();
        let hangul = names.iter().position(|n| n.starts_with("hangul")).unwrap_or(names.len());
        names.splice(hangul..hangul, first);
        names.extend(behind);
        names.extend(["name-ja", "name-hans", "name-hant"].into_iter().filter_map(|n| stand(n.into())));
    }
    for at in added {
        if let Ok(bytes) = std::fs::read(at) {
            let name = at.to_string_lossy().into_owned();
            fonts.font_data.insert(name.clone(), Arc::new(FontData::from_owned(bytes)));
            fonts.families.values_mut().for_each(|f| f.push(name.clone()));
        }
    }
    fonts
}

/// The characters of the texts drawn in this frame that a face of [`MORE`] could be
/// needed for, without those `known` from before, which now has them.
fn new_letters(ctx: &egui::Context, known: &mut HashSet<char>) -> Vec<char> {
    fn read(shape: &Shape, known: &mut HashSet<char>, out: &mut Vec<char>) {
        match shape {
            Shape::Text(t) => out.extend(t.galley.text().chars().filter(|c| *c > '\u{58F}' && !('\u{AC00}'..='\u{D7A3}').contains(c) && known.insert(*c))),
            Shape::Vec(all) => all.iter().for_each(|s| read(s, known, out)),
            _ => {}
        }
    }
    let layers: Vec<LayerId> = ctx.memory(|m| m.layer_ids().chain([LayerId::background()]).collect());
    let mut out = Vec::new();
    ctx.graphics(|g| layers.iter().filter_map(|l| g.get(*l)).flat_map(egui::layers::PaintList::all_entries).for_each(|s| read(&s.shape, known, &mut out)));
    out
}

/// The faces to take up for what this frame drew: of each character no font of the
/// window has, the face that has it. A character of several languages is drawn as the
/// window's own does; with kana beside it as Japanese does.
pub fn wanted(ctx: &egui::Context, lang: Lang, known: &mut HashSet<char>) -> Vec<&'static str> {
    let new = new_letters(ctx, known);
    if new.is_empty() {
        return Vec::new();
    }
    let id = FontId::proportional(14.0);
    let lacking: Vec<char> = ctx.fonts_mut(|f| new.into_iter().filter(|c| !f.has_glyph(&id, *c)).collect());
    let han = match lang {
        Lang::Ja => ["ja", "hans", "hant"],
        Lang::Hant | Lang::Ko => ["hant", "ja", "hans"],
        _ if lacking.iter().any(|c| ('\u{3040}'..'\u{3100}').contains(c)) => ["ja", "hans", "hant"],
        _ => ["hans", "hant", "ja"],
    };
    let faces = han.into_iter().chain(["emoji", "arabic", "hebrew", "thai", "devanagari"]);
    let maps: Vec<_> = faces.filter_map(|f| Some((f, FontRef::new(bytes(f)?).ok()?.charmap()))).collect();
    let mut out = Vec::new();
    for c in lacking {
        if let Some((face, _)) = maps.iter().find(|(_, map)| map.map(c).is_some_and(|g| g.to_u32() != 0)).filter(|(f, _)| !out.contains(f)) {
            out.push(*face);
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn lacks(font: &str, text: &str, from: char) -> Vec<char> {
        let charmap = bytes(font).and_then(|b| FontRef::new(b).ok()).map(|f| f.charmap());
        let lacking = |c: &char| charmap.as_ref().and_then(|m| m.map(*c)).is_none();
        let mut out: Vec<char> = text.chars().filter(|c| *c >= from).filter(lacking).collect();
        out.sort_unstable();
        out.dedup();
        out
    }

    /// Every word of the window and of its manual in `lang`. What only another look says,
    /// and what is said of looks, may be in the regular face.
    fn words(lang: Lang) -> String {
        let mut all = String::new();
        for (key, text) in crate::catalog::every(lang) {
            if !key.starts_with("pillar.") && !key.starts_with("looks.") {
                all.push_str(text);
            }
        }
        for s in crate::manual::pages(lang).iter().flat_map(|p| &p.sections) {
            all.push_str(&s.title);
            for b in s.brief.iter().chain(&s.more) {
                all.push_str(&crate::manual::words(b));
            }
        }
        all
    }

    /// The medium and semibold faces of Korean, Japanese and Chinese keep only the
    /// characters in common use (a smaller package). A word with another needs
    /// `n333-pack fonts` again: else it shows in the regular weight where the rest is
    /// heavier.
    #[test]
    fn the_faces_draw_every_word_of_the_window() {
        assert!(lacks("hangul", "\u{AC00}\u{D7A3}\u{B620}", ' ').is_empty(), "the regular face keeps every syllable");
        for (lang, face, from) in
            [(Lang::Ko, "hangul", '\u{AC00}'), (Lang::Ja, "ja", '\u{3000}'), (Lang::Hans, "hans", '\u{3000}'), (Lang::Hant, "hant", '\u{3000}')]
        {
            for weight in ["", "-medium", "-strong"] {
                assert_eq!(lacks(&format!("{face}{weight}"), &words(lang), from), Vec::<char>::new(), "{face}{weight}: run n333-pack fonts again");
            }
        }
        for lang in Lang::ALL {
            let text: String = words(lang).chars().filter(|c| *c < '\u{3000}').collect();
            for weight in ["", "-medium", "-strong"] {
                let mut left = lacks(&format!("text{weight}"), &text, '\u{A1}');
                left.retain(|c| face(lang).or(Some("hangul")).is_none_or(|f| !lacks(f, &c.to_string(), ' ').is_empty()));
                assert_eq!(left, Vec::<char>::new(), "no face draws these of {}", lang.code());
            }
        }
    }

    /// A face is taken up when a letter on the screen needs it, and none before.
    #[test]
    fn a_face_comes_with_the_first_letter_that_needs_it() {
        let ctx = egui::Context::default();
        let mut known = HashSet::new();
        ctx.set_fonts(dressed(own(), Lang::En, &[], &[]));
        let mut draw = |lang, words: &str| {
            let mut out = Vec::new();
            let full = ctx.run_ui(egui::RawInput::default(), |ui| {
                ui.label(words);
                out = wanted(ui.ctx(), lang, &mut known);
            });
            full.drop_without_applying_deltas();
            out
        };
        assert!(draw(Lang::En, "Settings \u{D55C}\u{AD6D}\u{C5B4} \u{420}\u{443}\u{441} \u{65E5}\u{672C}\u{8A9E}").is_empty());
        assert_eq!(draw(Lang::En, "\u{304A}\u{65E9}\u{3046}"), ["ja"]);
        assert_eq!(draw(Lang::En, "\u{795D}\u{4F60}"), ["hans"]);
        assert_eq!(draw(Lang::Ko, "\u{5929}"), ["hant"]);
        assert_eq!(draw(Lang::En, "\u{1F64F} \u{5E9}"), ["emoji", "hebrew"]);
        assert!(draw(Lang::En, "\u{1F64F}").is_empty(), "asked for once");
    }
}
