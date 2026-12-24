//! The fonts a plugin brings: every letter is read and drawn once here, in the
//! process of its own, so that one made to break its reader never gets to the window.

use n333_plugin::limits;
use skrifa::instance::{LocationRef, Size};
use skrifa::outline::{DrawSettings, OutlinePen};
use skrifa::{FontRef, MetadataProvider};
use std::fs;
use std::path::Path;

/// Draws nothing and says how much was asked of it.
#[derive(Default)]
struct Lines(u64);

impl OutlinePen for Lines {
    fn move_to(&mut self, _: f32, _: f32) {
        self.0 += 1;
    }
    fn line_to(&mut self, _: f32, _: f32) {
        self.0 += 1;
    }
    fn quad_to(&mut self, _: f32, _: f32, _: f32, _: f32) {
        self.0 += 1;
    }
    fn curve_to(&mut self, _: f32, _: f32, _: f32, _: f32, _: f32, _: f32) {
        self.0 += 1;
    }
    fn close(&mut self) {}
}

/// The most lines one letter may have: far more than any that is read.
const LINES: u64 = 20_000;

/// Whether the file `name` in `dir` is a font the window can draw with.
pub(crate) fn check(dir: &Path, name: &str) -> Result<(), String> {
    let wrong = |why: &str| format!("{name}: {why}");
    let at = dir.join(name);
    if fs::metadata(&at).map_err(|e| wrong(&e.to_string()))?.len() > limits::FONT {
        return Err(wrong(&format!("a font has at most {} MB", limits::FONT >> 20)));
    }
    let bytes = fs::read(&at).map_err(|e| wrong(&e.to_string()))?;
    let font = FontRef::from_index(&bytes, 0).map_err(|_| wrong("not a TTF or OTF font"))?;
    let letters = font.outline_glyphs();
    let mut drawn = 0u32;
    for (_, id) in font.charmap().mappings() {
        let Some(g) = letters.get(id) else { continue };
        let mut lines = Lines::default();
        g.draw(DrawSettings::unhinted(Size::unscaled(), LocationRef::default()), &mut lines).map_err(|e| wrong(&e.to_string()))?;
        if lines.0 > LINES {
            return Err(wrong("a letter of it is too large to draw"));
        }
        drawn += 1;
    }
    if drawn == 0 {
        return Err(wrong("a font without letters"));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used, reason = "a test stops where it fails")]
    use super::*;

    #[test]
    fn a_font_is_read_through_and_a_broken_one_refused() {
        let ours = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../standard/fonts");
        check(&ours, "Plex-400.ttf").unwrap();
        let d = std::env::temp_dir().join(format!("333-plugin-fonts-{}", std::process::id()));
        fs::create_dir_all(&d).unwrap();
        fs::write(d.join("a.ttf"), b"no font").unwrap();
        assert!(check(&d, "a.ttf").unwrap_err().contains("not a TTF"));
        // One cut short, or with bytes changed, is refused or read, and never panics.
        let whole = fs::read(ours.join("Plex-400.ttf")).unwrap();
        for i in 0..200usize {
            let mut b = whole.clone();
            let at = i * 7919 % b.len();
            b.iter_mut().skip(at).take(64).for_each(|x| *x ^= 0xa5);
            b.truncate(whole.len() - i * whole.len() / 400);
            fs::write(d.join("b.ttf"), &b).unwrap();
            let _ = check(&d, "b.ttf");
        }
        fs::remove_dir_all(&d).unwrap();
    }
}
