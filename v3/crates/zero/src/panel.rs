//! The picture on the board's 128x64 one-colour OLED, drawn in memory.
//!
//! Taken from OfflineCoin's firmware (`firmware/src/screen.rs`, same owner,
//! Apache-2.0) without its I2C part: the firmware sends [`Picture::page`] rows
//! to the panel, and the computer turns the same picture into a PNG (the
//! screen tests), so what is checked here is what the panel shows. Latin
//! letters come from embedded-graphics' fonts; any others from the glyphs of
//! the language pack the board holds ([`crate::lang`]), if it holds one.

use crate::lang::Glyph;
use alloc::vec::Vec;
use embedded_graphics::mono_font::ascii::{FONT_5X8, FONT_6X10, FONT_7X13, FONT_7X13_BOLD, FONT_10X20};
use embedded_graphics::mono_font::{MonoFont, MonoTextStyle};
use embedded_graphics::pixelcolor::BinaryColor;
use embedded_graphics::prelude::*;
use embedded_graphics::text::{Baseline, Text};

/// Columns of the panel.
pub const WIDTH: usize = 128;
/// Rows of eight pixels the panel's memory is written in.
pub const PAGES: usize = 8;
/// Pixel rows of the panel.
pub const HEIGHT: usize = PAGES * 8;
/// Everything is drawn one pixel inside the panel, so the picture can move by a
/// pixel and no spot of a panel that runs for months stays lit all the time.
pub const ROOM: i32 = 127;
const ROOM_DOWN: i32 = 63;
const SHIFT_EVERY_MS: u64 = 3 * 60_000;
const SHIFTS: [(i32, i32); 4] = [(0, 0), (1, 0), (1, 1), (0, 1)];
/// What ends words cut short at the edge.
const CUT: &str = "..";

/// The sizes of letters.
#[derive(Clone, Copy, Debug)]
pub enum Font {
    /// 5x8 Latin. A pack's letters are 13 rows in every size.
    Small,
    /// 6x10 Latin.
    Regular,
    /// 7x13 Latin.
    Reading,
    /// 10x20 Latin, for numbers seen from across a room.
    Big,
}

impl Font {
    fn latin(self) -> &'static MonoFont<'static> {
        match self {
            Font::Small => &FONT_5X8,
            Font::Regular => &FONT_6X10,
            Font::Reading => &FONT_7X13,
            Font::Big => &FONT_10X20,
        }
    }
}

/// Pixels across of `text` in `font`, its other letters from `glyphs`.
#[must_use]
pub fn width(text: &str, font: Font, glyphs: &[Glyph]) -> i32 {
    text.chars().map(|letter| width_of(letter, font, glyphs)).sum()
}

fn width_of(letter: char, font: Font, glyphs: &[Glyph]) -> i32 {
    if letter.is_ascii() { i32::try_from(font.latin().character_size.width).unwrap_or(0) } else { glyph(letter, glyphs).map_or(0, |g| i32::from(g.1)) }
}

fn glyph(letter: char, glyphs: &[Glyph]) -> Option<&Glyph> {
    glyphs.binary_search_by_key(&letter, |g| g.0).ok().and_then(|i| glyphs.get(i))
}

/// The picture, in the panel's own layout: a byte per column of eight rows.
pub struct Picture {
    pixels: [u8; WIDTH * PAGES],
    shift: (i32, i32),
    /// Lit pixels drawn past the room, which a shift would cut off.
    spilled: u32,
    /// Texts cut short with `CUT` since asked.
    cut: u32,
    /// Letters with no glyph, drawn as nothing.
    missing: u32,
    /// The language pack's glyphs, sorted (none for English).
    glyphs: Vec<Glyph>,
}

impl Default for Picture {
    fn default() -> Self {
        Self { pixels: [0; WIDTH * PAGES], shift: (0, 0), spilled: 0, cut: 0, missing: 0, glyphs: Vec::new() }
    }
}

impl OriginDimensions for Picture {
    fn size(&self) -> Size {
        Size::new(128, 64)
    }
}

impl DrawTarget for Picture {
    type Color = BinaryColor;
    type Error = core::convert::Infallible;

    fn draw_iter<I: IntoIterator<Item = Pixel<BinaryColor>>>(&mut self, pixels: I) -> Result<(), Self::Error> {
        for Pixel(point, color) in pixels {
            self.pixel(point.x, point.y, color.is_on());
        }
        Ok(())
    }
}

impl Picture {
    /// Draws letters that are not ASCII with `glyphs` (a pack's, sorted).
    pub fn set_glyphs(&mut self, glyphs: Vec<Glyph>) {
        self.glyphs = glyphs;
    }

    /// Pixels across of `text` in `font`.
    #[must_use]
    pub fn width(&self, text: &str, font: Font) -> i32 {
        width(text, font, &self.glyphs)
    }

    /// Blank.
    pub fn clear(&mut self) {
        self.pixels.fill(0);
    }

    /// Picks where the picture sits at `now_ms`: it moves a pixel every few minutes.
    pub fn shift_for(&mut self, now_ms: u64) {
        let i = usize::try_from(now_ms / SHIFT_EVERY_MS % 4).unwrap_or(0);
        self.shift = SHIFTS.get(i).copied().unwrap_or((0, 0));
    }

    /// How many texts were cut short since last asked (the tests allow it
    /// only where a line is meant to end in `..`, as a long identity's).
    pub fn take_cut(&mut self) -> u32 {
        core::mem::take(&mut self.cut)
    }

    /// Lit pixels drawn past the room and letters without a glyph since the last
    /// ask: both zero when everything drawn is seen.
    pub fn take_faults(&mut self) -> (u32, u32) {
        (core::mem::take(&mut self.spilled), core::mem::take(&mut self.missing))
    }

    /// Lights or clears one pixel, `(0, 0)` top left.
    pub fn pixel(&mut self, x: i32, y: i32, on: bool) {
        self.spilled += u32::from(on && (x >= ROOM || y >= ROOM_DOWN || x < 0 || y < 0));
        let (x, y) = (x + self.shift.0, y + self.shift.1);
        let (Ok(x @ 0..WIDTH), Ok(y @ 0..HEIGHT)) = (usize::try_from(x), usize::try_from(y)) else { return };
        if let Some(byte) = self.pixels.get_mut(y / 8 * WIDTH + x) {
            let bit = 1 << (y % 8);
            if on { *byte |= bit } else { *byte &= !bit }
        }
    }

    /// Whether the panel's pixel at `(x, y)` is lit (the shift included).
    #[must_use]
    pub fn lit(&self, x: usize, y: usize) -> bool {
        x < WIDTH && self.pixels.get(y / 8 * WIDTH + x).is_some_and(|b| b >> (y % 8) & 1 == 1)
    }

    /// One row of eight pixels across the panel, as the panel takes it.
    #[must_use]
    pub fn page(&self, page: usize) -> &[u8] {
        self.pixels.get(page * WIDTH..(page + 1) * WIDTH).unwrap_or_default()
    }

    /// Draws `text` from its top left corner; returns where it ended.
    pub fn text(&mut self, x: i32, y: i32, text: &str, font: Font) -> i32 {
        self.text_before(x, y, text, font, i32::MAX)
    }

    /// As [`Picture::text`], for words of any length: what would pass `end` stops
    /// early and ends in two dots, so a person sees it was cut.
    pub fn text_before(&mut self, x: i32, y: i32, text: &str, font: Font, end: i32) -> i32 {
        if x.saturating_add(self.width(text, font)) <= end {
            return self.letters(x, y, text, font, end);
        }
        self.cut += 1;
        let x = self.letters(x, y, text, font, end.saturating_sub(self.width(CUT, font)));
        self.letters(x, y, CUT, font, end)
    }

    fn letters(&mut self, mut x: i32, y: i32, text: &str, font: Font, end: i32) -> i32 {
        let style = MonoTextStyle::new(font.latin(), BinaryColor::On);
        // A pack's letters stand on the same line as the Latin ones beside them.
        let drop = if matches!(font, Font::Reading) { 1 } else { -1 };
        let mut buf = [0u8; 4];
        for letter in text.chars() {
            let advance = width_of(letter, font, &self.glyphs);
            if x + advance > end {
                break;
            }
            if letter.is_ascii() {
                let _ = Text::with_baseline(letter.encode_utf8(&mut buf), Point::new(x, y), style, Baseline::Top).draw(self);
            } else {
                self.glyph(x, y + drop, letter);
            }
            x += advance;
        }
        x
    }

    fn glyph(&mut self, x: i32, y: i32, letter: char) {
        let Some(&(_, _, rows)) = glyph(letter, &self.glyphs) else {
            self.missing += 1;
            return;
        };
        for (dy, bits) in (0..).zip(rows.iter()) {
            for dx in 0..16 {
                if bits & (0x8000 >> dx) != 0 {
                    self.pixel(x + dx, y + dy, true);
                }
            }
        }
    }

    /// The number a person reads from across a room: bold digits 26 rows tall,
    /// or [`Font::Big`] ones when they would pass the edge.
    pub fn number(&mut self, x: i32, y: i32, digits: &str) {
        const ADVANCE: i32 = 14;
        if x + ADVANCE * i32::try_from(digits.len()).unwrap_or(i32::MAX / ADVANCE) > ROOM {
            self.text_before(x, y + 3, digits, Font::Big, ROOM);
            return;
        }
        let mut buf = [0u8; 4];
        for (at, digit) in (x..).step_by(14).zip(digits.chars()) {
            let mut small = Small::default();
            let style = MonoTextStyle::new(&FONT_7X13_BOLD, BinaryColor::On);
            let _ = Text::with_baseline(digit.encode_utf8(&mut buf), Point::zero(), style, Baseline::Top).draw(&mut small);
            small.twice(|dx, dy| self.pixel(at + dx, y + dy, true));
        }
    }

    /// A line across the room, solid to `done` of `of` and dotted after it.
    pub fn rule(&mut self, y: i32, done: u64, of: u64) {
        let reach = i64::from(ROOM - 1) * i64::try_from(done.min(of)).unwrap_or(0) / i64::try_from(of.max(1)).unwrap_or(1);
        for x in 0..ROOM {
            let solid = done > 0 && i64::from(x) <= reach;
            self.pixel(x, y, solid || x % 3 == 0);
            if solid {
                self.pixel(x, y + 1, true);
            }
        }
    }

    /// A mark for each of `of` pages at the right edge, the one of `page` full.
    pub fn dots(&mut self, y: i32, page: u64, of: u64) {
        for i in 0..of {
            let left = ROOM - 6 * i32::try_from(of - i).unwrap_or(0) + 2;
            for (dx, dy) in (0..4).flat_map(|dy| (0..4).map(move |dx| (dx, dy))) {
                let corner = (dx == 0 || dx == 3) && (dy == 0 || dy == 3);
                let edge = dx == 0 || dx == 3 || dy == 0 || dy == 3;
                self.pixel(left + dx, y + dy, !corner && (i == page || edge));
            }
        }
    }
}

/// One letter of 7x13, to be drawn twice as large.
#[derive(Default)]
struct Small([u8; 13]);

impl OriginDimensions for Small {
    fn size(&self) -> Size {
        Size::new(7, 13)
    }
}

impl DrawTarget for Small {
    type Color = BinaryColor;
    type Error = core::convert::Infallible;

    fn draw_iter<I: IntoIterator<Item = Pixel<BinaryColor>>>(&mut self, pixels: I) -> Result<(), Self::Error> {
        for Pixel(at, color) in pixels {
            if color.is_on()
                && (0..7).contains(&at.x)
                && let Some(row) = usize::try_from(at.y).ok().and_then(|y| self.0.get_mut(y))
            {
                *row |= 1 << at.x;
            }
        }
        Ok(())
    }
}

impl Small {
    fn on(&self, x: i32, y: i32) -> bool {
        (0..7).contains(&x) && usize::try_from(y).ok().and_then(|y| self.0.get(y)).is_some_and(|row| row >> x & 1 == 1)
    }

    /// Lights the pixels of the letter at twice its size, its slopes smoothed
    /// (the Scale2x rule: a corner takes the colour of the two sides it joins).
    fn twice(&self, mut light: impl FnMut(i32, i32)) {
        for (x, y) in (0..13).flat_map(|y| (0..7).map(move |x| (x, y))) {
            let here = self.on(x, y);
            let (up, right, left, down) = (self.on(x, y - 1), self.on(x + 1, y), self.on(x - 1, y), self.on(x, y + 1));
            let corner = |a: bool, b: bool, c: bool, d: bool| if a == b && a != c && b != d { a } else { here };
            for (dx, dy, on) in [
                (0, 0, corner(left, up, down, right)),
                (1, 0, corner(up, right, left, down)),
                (0, 1, corner(down, left, right, up)),
                (1, 1, corner(right, down, up, left)),
            ] {
                if on {
                    light(2 * x + dx, 2 * y + dy);
                }
            }
        }
    }
}
