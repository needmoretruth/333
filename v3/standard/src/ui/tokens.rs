//! Colours and sizes: the NMT ecosystem's shared tokens, as `ui build` of the
//! shared design writes them for a window drawn in Rust (`shared.rs`, resolved
//! at the width the window opens at), the same values the333.dev and every NMT
//! site draw with. A token changed there reaches the window at its next build;
//! a name the window reads and the copy lacks fails to compile (the sizes) or
//! fails a test (the colours). Gradients are drawn from these colours in
//! `face.rs`; shadows and the page light are read as the shared copy gives them.

use super::look::{Colours, Look, Shadows, Shares};
use super::shared::{DARK, DARK_SHADOWS, DARK_SHARES, LIGHT, LIGHT_SHADOWS, LIGHT_SHARES, SIZES, TIMES};
use egui::Color32;

/// Whether two names are the same, in a constant.
const fn same(a: &str, b: &str) -> bool {
    let (mut a, mut b) = (a.as_bytes(), b.as_bytes());
    loop {
        match (a, b) {
            ([], []) => return true,
            ([x, rest_a @ ..], [y, rest_b @ ..]) if *x == *y => (a, b) = (rest_a, rest_b),
            _ => return false,
        }
    }
}

/// The length token `name`, in pixels; a name the copy lacks stops the build.
const fn size(name: &str) -> f32 {
    let mut rest = SIZES;
    while let [(key, value), more @ ..] = rest {
        if same(key, name) {
            return *value;
        }
        rest = more;
    }
    missing()
}

/// The timing token `name`, in seconds; a name the copy lacks stops the build.
const fn seconds(name: &str) -> f32 {
    let mut rest = TIMES;
    while let [(key, ms), more @ ..] = rest {
        if same(key, name) {
            return *ms as f32 / 1000.0;
        }
        rest = more;
    }
    missing()
}

/// Reached only while compiling a token the shared copy lacks: every caller
/// is a constant, so this stops the build, never the window.
#[allow(clippy::panic, reason = "only ever evaluated at compile time, where it is the build's error")]
const fn missing() -> f32 {
    panic!("a token the shared copy lacks")
}

/// A length token that is a whole number of pixels, as an inner margin takes it.
const fn margin(name: &str) -> i8 {
    size(name) as i8
}

/// A radius token, as a corner takes it.
const fn radius(name: &str) -> u8 {
    size(name) as u8
}

/// The inline padding of a small button (`nmt-btn` size sm).
pub const PAD_SM: f32 = size("s-3");

/// Text of a row (the shared row's name).
pub const TEXT: f32 = size("t-row");
/// Explanations, small buttons, the choices of a tray (the shared label size).
pub const LABEL: f32 = size("t-label");
/// Second lines, labels of figures, state words.
pub const META: f32 = size("t-meta");
/// Section names.
pub const SECTION: f32 = size("t-h4");
/// Figures under the state line (the shared stat figure).
pub const FIGURE: f32 = size("t-figure");
/// The state line at the top, and the title of a first-run step.
pub const HERO: f32 = size("t-title");
/// The title of a page of the manual.
pub const PAGE_TITLE: f32 = size("t-h1");
/// A row with a switch.
pub const ROW: f32 = size("h-xl");
/// Buttons and fields.
pub const CONTROL: f32 = size("h-md");
/// Small buttons, the language tray, the theme switch.
pub const CONTROL_SM: f32 = size("h-sm");
/// The header.
pub const HEADER: f32 = size("hdr");
/// Space between rows of a section and around small things.
pub const GAP: f32 = size("s-2");
/// Space between sections.
pub const GAP_CARD: f32 = size("s-7");
/// The margin of the page.
pub const PAGE: i8 = margin("s-5");
/// The inner margin of a card, left and right.
pub const CARD_X: i8 = margin("s-5");
/// Corner radius of cards and lists.
pub const RADIUS_CARD: u8 = radius("r-lg");
/// Corner radius of buttons and fields.
pub const RADIUS_CONTROL: u8 = radius("r-md");
/// Corner radius of small buttons, tags and the trays' choices.
pub const RADIUS_SM: u8 = radius("r-sm");
/// How long a control takes to change (a switch's knob, a hover).
pub const DUR: f32 = seconds("dur");
/// How long the ring around the state light grows when the state changes.
pub const RING_SECONDS: f64 = seconds("heavy-dur") as f64;
/// The widest the page grows; a wider window keeps it centred.
pub const PAGE_WIDTH: f32 = size("w-read");

/// One theme's colours, each named for its use here; the shared token it is
/// read from is in [`read`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Tokens {
    /// The look they are a theme of, with its sizes and shapes.
    pub look: &'static Look,
    /// Whether this is the dark theme.
    pub dark: bool,
    /// Behind everything (`page`).
    pub ground: Color32,
    /// Cards and lists (`surface-raised`).
    pub surface: Color32,
    /// Fields, trays, a row pointed at (`fill`).
    pub raised: Color32,
    /// A pressed or hovered tray, the track of a switch that is off (`fill-strong`).
    pub raised_strong: Color32,
    /// Hairlines between rows, the edge of a card (`edge`).
    pub edge: Color32,
    /// Outlines of quiet controls (`edge-strong`).
    pub edge_strong: Color32,
    /// The edge of a field and of a round mark (`edge-control`).
    pub control: Color32,
    /// Text (`fg-strong`).
    pub ink: Color32,
    /// Second lines (`fg-muted`).
    pub dim: Color32,
    /// Labels of figures, what is unavailable (`fg-hint`).
    pub faint: Color32,
    /// Text on ink (`inverse-fg`).
    pub on_ink: Color32,
    /// The ecosystem's orange: the main button, a switch that is on, the node
    /// that is praying (`n-face-flat`).
    pub seal: Color32,
    /// The orange's edge on a filled control (`n-face-edge`).
    pub seal_edge: Color32,
    /// Words and links in the orange, readable on the ground (`mark-text`).
    pub seal_ink: Color32,
    /// Text and knobs on the orange (`n-face-ink`).
    pub on_seal: Color32,
    /// The glow around a field being typed in (`n-face-tint`).
    pub seal_tint: Color32,
    /// The focus ring (`ring`).
    pub ring: Color32,
    /// The picked choice of a tray (`selected`) and its edge (`edge-picked`).
    pub picked: Color32,
    /// The edge of the picked choice of a tray.
    pub picked_edge: Color32,
    /// Starting, waiting; a warning to read before going on (`n-yellow-ink`).
    pub quiet: Color32,
    /// The ground of a warning (`n-yellow-soft`).
    pub quiet_soft: Color32,
    /// The edge of a warning's banner (`n-yellow-line`).
    pub quiet_line: Color32,
    /// Lost, failed (`n-red-ink`).
    pub bad: Color32,
    /// The ground of a failure (`n-red-soft`).
    pub bad_soft: Color32,
    /// The N's five oranges, lightest first (`facet-1` to `facet-5`): the face of
    /// the one thing the screen asks for is drawn from them.
    pub facets: [Color32; 5],
    /// The dot of a state that is fine (`n-green`), waiting (`n-yellow`) or failed (`n-red`).
    pub dot_good: Color32,
    /// See [`Tokens::dot_good`].
    pub dot_wait: Color32,
    /// See [`Tokens::dot_good`].
    pub dot_bad: Color32,
}

/// One layer of a shadow: inset, offset x and y, blur, spread, colour.
pub use super::shared::ShadowLayer as Layer;

/// The shared design's colours, shadows and shares, each the light theme's and the dark one's.
pub(super) const SHARED: ([Colours; 2], [Shadows; 2], [Shares; 2]) = ([LIGHT, DARK], [LIGHT_SHADOWS, DARK_SHADOWS], [LIGHT_SHARES, DARK_SHARES]);

/// What `both` holds for the light or the dark theme.
fn side<T: Copy>(both: [T; 2], dark: bool) -> T {
    let [light, night] = both;
    if dark { night } else { light }
}

/// The shadow `name` of the theme (`elev-1`, `n-face-lift`), as layers; none when the look has none.
#[must_use]
pub fn shadow(t: &Tokens, name: &str) -> &'static [Layer] {
    side(t.look.shadows, t.dark).iter().find(|(n, _)| *n == name).map_or(&[], |(_, layers)| layers)
}

/// The share `name` of the theme (`glow-core`), 0 to 1; 0 when the look has none.
#[must_use]
pub fn share(t: &Tokens, name: &str) -> f32 {
    side(t.look.shares, t.dark).iter().find(|(n, _)| *n == name).map_or(0.0, |(_, v)| *v)
}

/// The colour `name` of `ground`; a name the copy lacks is magenta, which a test forbids.
fn colour(ground: &[(&str, [u8; 4])], name: &str) -> Color32 {
    ground.iter().find(|(n, _)| *n == name).map_or(Color32::from_rgb(255, 0, 255), |(_, [r, g, b, a])| Color32::from_rgba_unmultiplied(*r, *g, *b, *a))
}

/// One theme of `look`, read by the names of the shared design.
pub(super) fn of(look: &'static Look, dark: bool) -> Tokens {
    let ground = side(look.colours, dark);
    let pick = |name: &str| colour(ground, name);
    Tokens {
        look,
        dark,
        ground: pick("page"),
        surface: pick("surface-raised"),
        raised: pick("fill"),
        raised_strong: pick("fill-strong"),
        edge: pick("edge"),
        edge_strong: pick("edge-strong"),
        control: pick("edge-control"),
        ink: pick("fg-strong"),
        dim: pick("fg-muted"),
        faint: pick("fg-hint"),
        on_ink: pick("inverse-fg"),
        seal: pick("n-face-flat"),
        seal_edge: pick("n-face-edge"),
        seal_ink: pick("mark-text"),
        on_seal: pick("n-face-ink"),
        seal_tint: pick("n-face-tint"),
        ring: pick("ring"),
        picked: pick("selected"),
        picked_edge: pick("edge-picked"),
        quiet: pick("n-yellow-ink"),
        quiet_soft: pick("n-yellow-soft"),
        quiet_line: pick("n-yellow-line"),
        bad: pick("n-red-ink"),
        bad_soft: pick("n-red-soft"),
        facets: [pick("facet-1"), pick("facet-2"), pick("facet-3"), pick("facet-4"), pick("facet-5")],
        dot_good: pick("n-green"),
        dot_wait: pick("n-yellow"),
        dot_bad: pick("n-red"),
    }
}

#[cfg(test)]
mod tests {
    use super::super::anon::ANON;
    use super::super::look::STANDARD;
    use super::*;

    /// Every colour the window uses is in the shared copy, in both themes.
    #[test]
    fn every_colour_comes_from_the_shared_tokens() {
        let magenta = Color32::from_rgb(255, 0, 255);
        for t in [STANDARD.tokens(false), STANDARD.tokens(true), ANON.tokens(false), ANON.tokens(true)] {
            let all = [
                t.ground,
                t.surface,
                t.raised,
                t.raised_strong,
                t.edge,
                t.edge_strong,
                t.control,
                t.ink,
                t.dim,
                t.faint,
                t.on_ink,
                t.seal,
                t.seal_edge,
                t.seal_ink,
                t.on_seal,
                t.seal_tint,
                t.ring,
                t.picked,
                t.picked_edge,
                t.quiet,
                t.quiet_soft,
                t.quiet_line,
                t.bad,
                t.bad_soft,
                t.dot_good,
                t.dot_wait,
                t.dot_bad,
            ];
            assert!(!t.facets.contains(&magenta), "a facet is missing from the look");
            assert!(!all.contains(&magenta), "a name is missing from the look");
        }
        // The page of needmoretruth.com, not white.
        assert_eq!(STANDARD.tokens(false).ground, Color32::from_rgb(244, 243, 241));
        assert_ne!(STANDARD.tokens(false).ink, STANDARD.tokens(true).ink);
    }

    /// The face's lift and the cards' shadow come from the shared copy in both themes.
    #[test]
    fn the_shadows_come_from_the_shared_tokens() {
        for t in [STANDARD.tokens(false), STANDARD.tokens(true)] {
            assert!(shadow(&t, "n-face-lift").iter().any(|(inset, ..)| *inset), "the face's light along its top");
            assert!(shadow(&t, "n-face-lift").iter().any(|(inset, ..)| !*inset), "the face's shadow under it");
            assert!(!shadow(&t, "elev-1").is_empty());
        }
        assert!(share(&STANDARD.tokens(true), "glow-core") > share(&STANDARD.tokens(false), "glow-core"), "the page light is stronger on the dark ground");
    }
}
