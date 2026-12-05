//! Colours and sizes. The colours are the 333 site's own, read from the one file
//! that defines them for both (site/assets/tokens.css): each there is
//! `light-dark(light, dark)`, so a colour changed for the site changes here at
//! the next build. Flat colours only: no gradient, no shadow.

use egui::Color32;
use std::sync::LazyLock;

/// Body text.
pub const TEXT: f32 = 14.0;
/// Second lines, labels of figures, state words.
pub const META: f32 = 13.0;
/// Section names.
pub const SECTION: f32 = 17.0;
/// Figures under the state line.
pub const FIGURE: f32 = 40.0;
/// The state line at the top.
pub const HERO: f32 = 26.0;
/// The 333 mark.
pub const MARK: f32 = 15.0;
/// A row with a switch.
pub const ROW: f32 = 44.0;
/// Buttons and fields.
pub const CONTROL: f32 = 34.0;
/// The header.
pub const HEADER: f32 = 60.0;
/// Space between rows of a section and around small things.
pub const GAP: f32 = 8.0;
/// Space between sections.
pub const GAP_CARD: f32 = 28.0;
/// The margin of the page.
pub const PAGE: i8 = 24;
/// The inner margin of a section's rows, left and right.
pub const CARD_X: i8 = 0;
/// Corner radius of panels.
pub const RADIUS_CARD: u8 = 2;
/// Corner radius of buttons and fields.
pub const RADIUS_CONTROL: u8 = 6;
/// How long the ring around the state light grows when the state changes.
pub const RING_SECONDS: f64 = 0.9;
/// The widest the page grows; a wider window keeps it centred.
pub const PAGE_WIDTH: f32 = 600.0;

/// One theme's colours.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Tokens {
    /// Whether this is the dark theme.
    pub dark: bool,
    /// Behind everything.
    pub ground: Color32,
    /// Fields, trays, a row pointed at.
    pub raised: Color32,
    /// Hairlines between rows.
    pub edge: Color32,
    /// Outlines of controls.
    pub edge_strong: Color32,
    /// Text, and the rule over a section.
    pub ink: Color32,
    /// Second lines.
    pub dim: Color32,
    /// Labels of figures, what is unavailable.
    pub faint: Color32,
    /// Text on ink.
    pub on_ink: Color32,
    /// The seal: the mark, in touch and running, a switch that is on, the main button.
    pub seal: Color32,
    /// Words and links in the seal's colour, readable on the ground.
    pub seal_ink: Color32,
    /// Text and knobs on the seal.
    pub on_seal: Color32,
    /// Starting, waiting; a warning to read before going on.
    pub quiet: Color32,
    /// Lost, failed.
    pub bad: Color32,
}

/// The site's tokens, built into the program.
const CSS: &str = include_str!("../../../../site/assets/tokens.css");

/// The `(light, dark)` colours of `--name` in `css`.
fn pair(css: &str, name: &str) -> Option<(Color32, Color32)> {
    let start = css.find(&format!("--{name}: light-dark("))? + name.len() + 15;
    let inner = &css[start..start + css[start..].find(')')?];
    let (light, dark) = inner.split_once(',')?;
    Some((hex(light.trim())?, hex(dark.trim())?))
}

/// `#rrggbb` as a colour.
fn hex(text: &str) -> Option<Color32> {
    let digits = text.strip_prefix('#').filter(|d| d.len() == 6)?;
    let byte = |i: usize| u8::from_str_radix(&digits[i..i + 2], 16).ok();
    Some(Color32::from_rgb(byte(0)?, byte(2)?, byte(4)?))
}

/// Both themes read from `css`; a name it lacks is magenta, which a test forbids.
fn read(css: &str) -> (Tokens, Tokens) {
    let get = |name: &str| pair(css, name).unwrap_or((Color32::from_rgb(255, 0, 255), Color32::from_rgb(255, 0, 255)));
    let theme = |dark: bool| {
        let pick = |name: &str| {
            let (light, night) = get(name);
            if dark { night } else { light }
        };
        Tokens {
            dark,
            ground: pick("ground"),
            raised: pick("raised"),
            edge: pick("rule"),
            edge_strong: pick("rule-strong"),
            ink: pick("ink"),
            dim: pick("dim"),
            faint: pick("faint"),
            on_ink: pick("on-ink"),
            seal: pick("seal"),
            seal_ink: pick("seal-ink"),
            on_seal: pick("on-seal"),
            quiet: pick("quiet"),
            bad: pick("bad"),
        }
    };
    (theme(false), theme(true))
}

static THEMES: LazyLock<(Tokens, Tokens)> = LazyLock::new(|| read(CSS));

/// The light theme.
#[must_use]
pub fn light() -> Tokens {
    THEMES.0
}

/// The dark theme.
#[must_use]
pub fn dark() -> Tokens {
    THEMES.1
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Every colour the window uses is in the site's file, in both themes.
    #[test]
    fn every_colour_comes_from_the_site() {
        let magenta = Color32::from_rgb(255, 0, 255);
        for t in [light(), dark()] {
            let all = [t.ground, t.raised, t.edge, t.edge_strong, t.ink, t.dim, t.faint, t.on_ink, t.seal, t.seal_ink, t.on_seal, t.quiet, t.bad];
            assert!(!all.contains(&magenta), "a name is missing from tokens.css");
        }
        assert_eq!(light().ground, Color32::WHITE);
        assert_ne!(light().ink, dark().ink);
    }
}
