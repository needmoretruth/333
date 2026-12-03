//! The fonts, carried inside the program (all SIL Open Font License 1.1, see
//! `fonts/`): Atkinson Hyperlegible Next for text, Noto Sans KR for Hangul,
//! Fraunces for the 333 mark. `fonts/make-fonts.py` builds them. No system font
//! is read, so the window looks the same on every desktop.

use egui::{FontData, FontDefinitions, FontFamily};
use std::sync::Arc;

const TEXT: &[u8] = include_bytes!("../../fonts/Atkinson-400.ttf");
const TEXT_STRONG: &[u8] = include_bytes!("../../fonts/Atkinson-600.ttf");
const HANGUL: &[u8] = include_bytes!("../../fonts/NotoSansKR-Regular.otf");
const HANGUL_STRONG: &[u8] = include_bytes!("../../fonts/NotoSansKR-SemiBold.otf");
const MARK: &[u8] = include_bytes!("../../fonts/Fraunces-Mark.ttf");

/// The semibold family: names, the state line, buttons.
#[must_use]
pub fn strong() -> FontFamily {
    FontFamily::Name("strong".into())
}

/// The family of the 333 mark (digits only).
#[must_use]
pub fn mark() -> FontFamily {
    FontFamily::Name("mark".into())
}

/// Every font and family the window uses.
#[must_use]
pub fn definitions() -> FontDefinitions {
    let mut fonts = FontDefinitions::empty();
    let faces = [("text", TEXT), ("text-strong", TEXT_STRONG), ("hangul", HANGUL), ("hangul-strong", HANGUL_STRONG), ("mark", MARK)];
    for (name, bytes) in faces {
        fonts.font_data.insert(name.into(), Arc::new(FontData::from_static(bytes)));
    }
    let family = |faces: &[&str]| faces.iter().map(|f| (*f).to_string()).collect::<Vec<_>>();
    fonts.families.insert(FontFamily::Proportional, family(&["text", "hangul"]));
    fonts.families.insert(strong(), family(&["text-strong", "hangul-strong", "hangul"]));
    fonts.families.insert(mark(), family(&["mark", "text-strong"]));
    fonts.families.insert(FontFamily::Monospace, family(&["text", "hangul"]));
    fonts
}
