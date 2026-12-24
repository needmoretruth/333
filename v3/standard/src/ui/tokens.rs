//! Colours and sizes: the NMT ecosystem's shared tokens, as `ui build` of the
//! shared design writes them for a window drawn in Rust (`shared.rs`, resolved
//! at the width the window opens at), the same values the333.dev and every NMT
//! site draw with. A token changed there reaches the window at its next build;
//! a name the window reads and the copy lacks fails to compile (the sizes) or
//! fails a test (the colours). Gradients are drawn from these colours in
//! `face.rs`; shadows and the page light are read as the shared copy gives them.

use super::look::{Look, Picture};
use super::shared::{SIZES, TIMES};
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
#[cfg(test)]
const fn radius(name: &str) -> u8 {
    size(name) as u8
}

/// The inline padding of a small button (`nmt-btn` size sm).
pub const PAD_SM: f32 = size("s-3");

/// Space between rows of a section and around small things.
pub const GAP: f32 = size("s-2");
/// The margin of the page.
pub const PAGE: i8 = margin("s-5");
/// How long a control takes to change (a switch's knob, a hover).
pub const DUR: f32 = seconds("dur");
/// How long the ring around the state light grows when the state changes.
pub const RING_SECONDS: f64 = seconds("heavy-dur") as f64;

/// One theme's colours, each named for its use here; the shared token it is
/// read from is in [`read`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Tokens {
    /// The look they are a theme of, with its sizes and shapes.
    pub look: &'static Look,
    /// Whether this is the dark theme.
    pub dark: bool,
    /// Whether the picture's ground is dark, so that its light is added to it.
    pub night: bool,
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

/// What `both` holds for the light or the dark theme.
fn side<T>(both: &[T; 2], dark: bool) -> &T {
    let [light, night] = both;
    if dark { night } else { light }
}

/// What casts a shadow.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Casts {
    /// A card.
    Card,
    /// The main button at rest.
    Button,
    /// The main button pressed.
    Pressed,
}

/// The shadow under `what`, as layers; none when the look has none.
#[must_use]
pub fn shadow(t: &Tokens, what: Casts) -> &'static [Layer] {
    let [card, button, pressed] = &side(&t.look.themes, t.dark).shadows;
    match what {
        Casts::Card => card,
        Casts::Button => button,
        Casts::Pressed => pressed,
    }
}

/// How strong the two washes of light at the top left of a page are.
#[must_use]
pub fn page_light(t: &Tokens) -> [f32; 2] {
    side(&t.look.themes, t.dark).page_light
}

/// One theme of `look`.
pub(super) fn of(look: &'static Look, dark: bool) -> Tokens {
    let theme = side(&look.themes, dark);
    // A name no look can lack: they are all in the format's own list, which a test sees to.
    let pick = |name: &str| theme.colours.iter().find(|(n, _)| *n == name).map_or(Color32::from_rgb(255, 0, 255), |(_, c)| *c);
    let ground = match &look.picture {
        Picture::Lights(l) => side(&l.lamps, dark).ground,
        Picture::Pillars(_) => pick("page"),
    };
    Tokens {
        look,
        dark,
        night: luma(ground) < 0.2,
        ground: pick("page"),
        surface: pick("card"),
        raised: pick("fill"),
        raised_strong: pick("fill-strong"),
        edge: pick("line"),
        edge_strong: pick("line-strong"),
        control: pick("line-control"),
        ink: pick("text"),
        dim: pick("text-soft"),
        faint: pick("text-faint"),
        on_ink: pick("text-inverse"),
        seal: pick("accent"),
        seal_edge: pick("accent-line"),
        seal_ink: pick("accent-text"),
        on_seal: pick("on-accent"),
        seal_tint: pick("accent-glow"),
        ring: pick("focus"),
        picked: pick("picked"),
        picked_edge: pick("picked-line"),
        quiet: pick("wait-text"),
        quiet_soft: pick("wait-fill"),
        quiet_line: pick("wait-line"),
        bad: pick("bad-text"),
        bad_soft: pick("bad-fill"),
        facets: theme.planes,
        dot_good: pick("good-dot"),
        dot_wait: pick("wait-dot"),
        dot_bad: pick("bad-dot"),
    }
}

/// How light a colour is, 0 to 1.
fn luma(c: Color32) -> f32 {
    (0.2126 * f32::from(c.r()) + 0.7152 * f32::from(c.g()) + 0.0722 * f32::from(c.b())) / 255.0
}

#[cfg(test)]
mod tests {
    use super::super::look::file::COLOURS;
    use super::super::look::{Corner, standard};
    use super::super::shared::{DARK, DARK_SHADOWS, DARK_SHARES, LIGHT, LIGHT_SHADOWS, LIGHT_SHARES};
    use super::*;

    /// The app's own look is the shared design: a token changed there says here
    /// which line of `looks/standard/look.toml` to change.
    #[test]
    fn the_own_look_is_the_shared_design() {
        let look = standard();
        let shared = [(LIGHT, LIGHT_SHADOWS, LIGHT_SHARES), (DARK, DARK_SHADOWS, DARK_SHARES)];
        for ((theme, name), (colours, shadows, shares)) in look.themes.iter().zip(["light", "dark"]).zip(shared) {
            let of = |token: &str| {
                let [r, g, b, a] = colours.iter().find(|(n, _)| *n == token).map_or([255, 0, 255, 255], |(_, c)| *c);
                Color32::from_rgba_unmultiplied(r, g, b, a)
            };
            for ((key, token), (named, colour)) in COLOURS.iter().zip(&theme.colours) {
                assert_eq!((key, *colour), (named, of(token)), "{name}.{key} is {token}");
            }
            assert_eq!(theme.planes, ["facet-1", "facet-2", "facet-3", "facet-4", "facet-5"].map(of));
            for (layers, token) in theme.shadows.iter().zip(["elev-1", "n-face-lift", "n-face-lift-press"]) {
                assert_eq!(Some(&layers[..]), shadows.iter().find(|(n, _)| *n == token).map(|(_, l)| *l), "{name} {token}");
            }
            assert_eq!(theme.page_light, ["glow-core", "glow-wide"].map(|k| shares.iter().find(|(n, _)| *n == k).map_or(-1.0, |(_, v)| *v)));
        }
        let sizes = [
            (look.text, "t-row"),
            (look.label, "t-label"),
            (look.meta, "t-meta"),
            (look.section, "t-h4"),
            (look.figure, "t-figure"),
            (look.hero, "t-title"),
            (look.page_title, "t-h1"),
            (look.row, "h-xl"),
            (look.control, "h-md"),
            (look.control_sm, "h-sm"),
            (look.header, "hdr"),
            (look.gap_card, "s-7"),
            (f32::from(look.card_x), "s-5"),
            (look.page_width, "w-read"),
        ];
        for (is, token) in sizes {
            assert_eq!(Some(is), SIZES.iter().find(|(n, _)| *n == token).map(|(_, v)| *v), "{token}");
        }
        assert_eq!([look.card, look.knob, look.small], ["r-lg", "r-md", "r-sm"].map(|t| Corner::Round(radius(t))));
    }

    #[test]
    fn every_colour_a_screen_asks_for_is_in_the_format() {
        for t in [standard().tokens(false), standard().tokens(true)] {
            assert!(!format!("{t:?}").contains("#FF_00_FF"), "a name is missing from the format");
            assert_ne!((t.ground, t.quiet_line, t.dot_bad), (Color32::from_rgb(255, 0, 255), t.ground, t.ground));
        }
        let own = include_str!("tokens.rs");
        for name in own.split("pick(\"").skip(1).filter_map(|s| s.split('"').next()) {
            assert!(COLOURS.iter().any(|(n, _)| *n == name) || name.starts_with('\\'), "{name}");
        }
    }
}
