//! The board's modules: what `add` and `remove` put in or take out.
//!
//! The default firmware is the node alone, headless and in English. Two kinds
//! of module go on top, each where it costs least:
//!
//! - `screen` is code (the OLED and the BOOT button): a second firmware built
//!   with the `screen` feature, written over the app as `update` does, so the
//!   identity and journal stay. A board without a screen carries none of it.
//! - a language (`ko`) is data: a pack of words and the letters they need
//!   (`n333_zero::lang`), put in over the cable and kept by the board beside its
//!   settings. No firmware is rebuilt or rewritten for a language, and any number
//!   of languages can be made without the board's code knowing them.
//!
//! The computer keeps the list of what it added in the module's folder, so that
//! `flash` and `update` write the firmware with the screen when it was added,
//! and `setup` puts the language back after it empties the board.

use crate::cable::Cable;
use n333_zero::lang::{KO, Pack};
use std::io;
use std::path::{Path, PathBuf};

/// The screen module.
pub(crate) const SCREEN: &str = "screen";
/// The languages there are packs of: code, words, letters.
const LANGUAGES: &[(&str, &str, &[n333_zero::lang::Glyph])] = &[("ko", KO, n333_zero::hangul::SMALL)];
/// The board's cable name for a language pack (the firmware's `LANG`).
const LANG: &str = "lang";

/// What the firmware on a board has beside the node, as its `status` says.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct Parts {
    /// The screen is in the firmware.
    pub screen: bool,
    /// The language pack the board holds.
    pub language: Option<String>,
}

impl Parts {
    /// The parts in the lines of a `status` answer. A firmware without the
    /// screen says nothing of one.
    pub(crate) fn said(status: &[(String, String)]) -> Self {
        let Some((_, screen)) = status.iter().find(|(k, _)| k == "screen") else { return Self::default() };
        let code = screen.split(' ').find_map(|w| w.strip_prefix("pack=")).filter(|c| *c != "en");
        Self { screen: true, language: code.map(String::from) }
    }

    /// As one word, for the state value: `-`, `screen` or `screen,ko`.
    pub(crate) fn word(&self) -> String {
        match (&self.language, self.screen) {
            (Some(code), true) => format!("{SCREEN},{code}"),
            (None, true) => SCREEN.into(),
            _ => "-".into(),
        }
    }

    /// Keeps them as the list `flash`, `update` and `setup` go by. The board is
    /// asked, for the list alone was wrong for a board another computer had set
    /// up: an update wrote the firmware without the screen over one with it.
    ///
    /// # Errors
    /// When the list cannot be written.
    pub(crate) fn keep(&self, dir: &Path) -> io::Result<()> {
        let list: Vec<String> = self.screen.then(|| SCREEN.to_string()).into_iter().chain(self.language.clone()).collect();
        if list == added(dir) { Ok(()) } else { keep(dir, &list) }
    }
}

/// What the board's `status` says of its memory and storage, as the one line the
/// window shows it from (the state value `board-holds`): free memory now and at the
/// start, inside the chip and beside it, and the blocks of its journal.
#[must_use]
pub(crate) fn holds(status: &[(String, String)]) -> String {
    let line = |key: &str| status.iter().find(|(k, _)| k == key).map(|(_, v)| v.as_str());
    let kept = |words: &str, keys: &[&str]| -> Vec<String> {
        words.split(' ').filter(|w| w.split_once('=').is_some_and(|(k, n)| keys.contains(&k) && n.parse::<u64>().is_ok())).map(String::from).collect()
    };
    let mut out = kept(line("heap").unwrap_or_default(), &["free", "psram", "boot", "boot-psram"]);
    out.extend(kept(line("journal").unwrap_or_default(), &["blocks", "of"]));
    if out.is_empty() { "-".into() } else { out.join(" ") }
}

/// The modules added to the boards of the computer at `dir`, one a line.
fn list_file(dir: &Path) -> PathBuf {
    dir.join("parts.txt")
}

/// The modules added, in the order they were.
#[must_use]
pub(crate) fn added(dir: &Path) -> Vec<String> {
    std::fs::read_to_string(list_file(dir)).map(|t| t.lines().map(str::trim).filter(|l| !l.is_empty()).map(String::from).collect()).unwrap_or_default()
}

/// Keeps `parts` as the modules added.
fn keep(dir: &Path, parts: &[String]) -> io::Result<()> {
    std::fs::create_dir_all(dir)?;
    let mut text = parts.join("\n");
    text.push('\n');
    std::fs::write(list_file(dir), text)
}

/// The firmware image names: with the screen when it was added.
#[must_use]
pub(crate) fn images(dir: &Path) -> (&'static str, &'static str) {
    images_with(added(dir).iter().any(|p| p == SCREEN))
}

/// The firmware image names, with the screen or without.
#[must_use]
pub(crate) const fn images_with(screen: bool) -> (&'static str, &'static str) {
    if screen { ("zero-screen-full.bin", "zero-screen-app.bin") } else { ("zero-full.bin", "zero-app.bin") }
}

/// The pack of language `code`.
///
/// # Errors
/// When there is no such language, or a word needs a letter it lacks.
pub(crate) fn pack(code: &str) -> io::Result<Pack> {
    let (_, text, font) = LANGUAGES.iter().find(|(c, ..)| *c == code).ok_or_else(|| io::Error::other(format!("no language {code}: there is {}", names())))?;
    Pack::build(code, text, font).map_err(|c| io::Error::other(format!("the {code} pack has no letter {c}")))
}

fn names() -> String {
    LANGUAGES.iter().map(|(c, ..)| *c).collect::<Vec<_>>().join(", ")
}

/// Puts language `code` into the board (`None`: takes the language out).
///
/// # Errors
/// When the firmware has no screen, or the board refuses the pack.
pub(crate) fn put_language(cable: &mut Cable, code: Option<&str>) -> io::Result<String> {
    let slot = match code {
        Some(c) => pack(c)?.to_slot().ok_or_else(|| io::Error::other(format!("the {c} pack is too big for the board")))?,
        None => Vec::new(),
    };
    cable.put(LANG, &slot)
}

/// Notes `part` as added (true) or removed.
///
/// # Errors
/// When the list cannot be written.
pub(crate) fn note(dir: &Path, part: &str, on: bool) -> io::Result<()> {
    let mut parts: Vec<String> = added(dir).into_iter().filter(|p| p != part).collect();
    if on {
        parts.push(part.to_string());
    }
    keep(dir, &parts)
}

/// The language added, if one was.
#[must_use]
pub(crate) fn language(dir: &Path) -> Option<String> {
    added(dir).into_iter().find(|p| p != SCREEN)
}

/// Whether `part` names a module there is.
#[must_use]
pub(crate) fn known(part: &str) -> bool {
    part == SCREEN || LANGUAGES.iter().any(|(c, ..)| *c == part)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_language_makes_a_pack_the_board_takes() -> Result<(), String> {
        for (code, ..) in LANGUAGES {
            let p = pack(code).map_err(|e| e.to_string())?;
            let slot = p.to_slot().ok_or("too big")?;
            assert!(slot.len() <= n333_zero::cable::MAX_ITEM && Pack::from_slot(&slot).is_some());
        }
        Ok(())
    }

    #[test]
    fn the_board_says_what_it_has() {
        let said = |v: &str| Parts::said(&[("heap".into(), "free=1".into()), ("screen".into(), v.into())]);
        assert_eq!(said("panel=1 language=Pack pack=ko").word(), "screen,ko");
        assert_eq!(said("panel=0 language=English pack=en").word(), "screen");
        assert_eq!(Parts::said(&[]).word(), "-");
    }

    #[test]
    fn the_board_says_what_it_holds() {
        let said = |lines: &[(&str, &str)]| holds(&lines.iter().map(|(k, v)| ((*k).into(), (*v).into())).collect::<Vec<_>>());
        let all = said(&[("heap", "free=90112 psram=8000000 low=3 boot=120000 boot-psram=8300000"), ("journal", "blocks=9 of=206"), ("uptime", "77")]);
        assert_eq!(all, "free=90112 psram=8000000 boot=120000 boot-psram=8300000 blocks=9 of=206");
        assert_eq!(said(&[("heap", "free=x\nready 0")]), "-", "only numbers go on");
    }

    #[test]
    fn the_list_chooses_the_image_and_the_language() -> Result<(), String> {
        let dir = std::env::temp_dir().join(format!("n333-esp32-parts-{}", std::process::id()));
        let e = |e: io::Error| e.to_string();
        assert_eq!(images(&dir).1, "zero-app.bin");
        note(&dir, SCREEN, true).map_err(e)?;
        note(&dir, "ko", true).map_err(e)?;
        assert_eq!((images(&dir).1, language(&dir).as_deref()), ("zero-screen-app.bin", Some("ko")));
        note(&dir, "ko", false).map_err(e)?;
        assert_eq!(language(&dir), None);
        std::fs::remove_dir_all(&dir).map_err(|e| e.to_string())
    }
}
