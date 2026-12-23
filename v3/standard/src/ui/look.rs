//! How the app looks, as one set of values: its colours, fonts, sizes, corners
//! and lines, how the first screen is laid out, its light and how it moves. The
//! same screens are drawn with another set and are another look; what a look
//! says can only change what is seen, never what the node does or what the
//! screen tells of it.
//!
//! [`STANDARD`] is the app's own, read from the shared design (`super::tokens`).

use super::tokens::{self, Tokens};
use egui::{Color32, CornerRadius, Painter, Pos2, Rect, Shape, Stroke, StrokeKind, Vec2, pos2, vec2};

/// A theme's colours by the names of the shared design, red, green, blue and alpha.
pub type Colours = &'static [(&'static str, [u8; 4])];
/// A theme's shadows by the names of the shared design.
pub type Shadows = &'static [(&'static str, &'static [tokens::Layer])];
/// A theme's shares by the names of the shared design.
pub type Shares = &'static [(&'static str, f32)];

/// The 3 the figure 333 is made of.
#[derive(Debug)]
pub struct Three {
    /// Its outline: points from the top left, `false` for the control point of a curve.
    pub outline: &'static [(f32, f32, bool)],
    /// The size of the outline.
    pub size: Vec2,
    /// The room between two 3s for their height.
    pub between: f32,
}

impl Three {
    /// How wide a 3 is for its height.
    #[must_use]
    pub const fn wide(&self) -> f32 {
        self.size.x / self.size.y
    }

    /// How wide the whole figure is for its height.
    #[must_use]
    pub const fn ratio(&self) -> f32 {
        3.0 * self.wide() + 2.0 * self.between
    }
}

/// One look, whole.
#[derive(Debug)]
pub struct Look {
    /// Its name on the command line (`--look`).
    pub word: &'static str,
    /// The light theme, then the dark one.
    pub colours: [Colours; 2],
    /// See [`Look::colours`].
    pub shadows: [Shadows; 2],
    /// See [`Look::colours`].
    pub shares: [Shares; 2],
    /// The fonts of each family, the first that has a letter draws it.
    pub faces: Faces,
    /// Text of a row.
    pub text: f32,
    /// Explanations, small buttons, the choices of a tray.
    pub label: f32,
    /// Second lines, labels of figures, state words.
    pub meta: f32,
    /// Section names.
    pub section: f32,
    /// Figures of a card.
    pub figure: f32,
    /// The title of a first-run step.
    pub hero: f32,
    /// The title of a page of the manual.
    pub page_title: f32,
    /// A row with a switch.
    pub row: f32,
    /// Buttons and fields.
    pub control: f32,
    /// Small buttons, the language tray, the theme switch.
    pub control_sm: f32,
    /// The header.
    pub header: f32,
    /// Space between sections.
    pub gap_card: f32,
    /// The inner margin of a card, left and right.
    pub card_x: i8,
    /// The widest a page of rows grows.
    pub page_width: f32,
    /// The corners of cards and lists.
    pub card: Corner,
    /// The corners of buttons and fields.
    pub knob: Corner,
    /// The corners of small buttons, tags and the trays' choices.
    pub small: Corner,
    /// Whether what is round in the shared design (a switch, a mark, a tray) is
    /// round, or cut as the rest.
    pub round: bool,
    /// What holds the rows of a section together.
    pub hold: Hold,
    /// What fills the one thing the screen asks for.
    pub fill: Fill,
    /// Where the ways to the pages and the connection are.
    pub chrome: Chrome,
    /// The 3 of the figure.
    pub three: Three,
    /// The first screen's picture.
    pub picture: Picture,
    /// Words of the catalogue another picture says in its own way: the key
    /// asked for, and the one said.
    pub words: &'static [(&'static str, &'static str)],
}

impl PartialEq for Look {
    fn eq(&self, other: &Self) -> bool {
        self.word == other.word
    }
}

impl Eq for Look {}

/// The font files (their names in `super::fonts`) of each family.
#[derive(Debug)]
pub struct Faces {
    /// Text.
    pub text: &'static [&'static str],
    /// Buttons and the names of rows.
    pub medium: &'static [&'static str],
    /// Headings.
    pub strong: &'static [&'static str],
    /// Names of nodes and addresses.
    pub mono: &'static [&'static str],
}

/// The corners of a box.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Corner {
    /// Rounded by this radius.
    Round(u8),
    /// The top left and the bottom right cut off this far from the corner.
    Cut(u8),
}

/// What holds the rows of a section together.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Hold {
    /// A raised card with a hairline edge.
    Card,
    /// A line down their left from the section's name, on the bare ground.
    Rail,
}

/// What fills the main button, a switch that is on and a picked mark.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Fill {
    /// The N's planes with their light and shadow (`super::face`).
    Facets,
    /// One colour.
    Flat,
}

/// Where the ways to the pages and the connection are.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Chrome {
    /// Words in the header beside the lockup.
    Header,
    /// The connection in a line across the top of every page; the ways down the
    /// left, or along the foot of a narrow window.
    Line,
}

/// The first screen's picture and its values.
#[derive(Debug)]
pub enum Picture {
    /// A light in the figure 333 for each prayer (`screen::home::paint`).
    Lights(Lights),
    /// A pillar on the ground of the figure for each believer (`screen::home::pillars`).
    Pillars(Pillars),
}

/// How the picture moves.
#[derive(Clone, Copy, Debug, Default)]
pub struct Motion {
    /// Seconds this node's prayer goes to a believer, and until the next one leaves.
    pub flight: f32,
    /// See [`Motion::flight`].
    pub after: f32,
    /// Seconds an arrival glows after.
    pub arrival: f32,
    /// The spring to a light's place or a pillar's height, and what stills it.
    pub spring: f32,
    /// See [`Motion::spring`].
    pub still: f32,
    /// Whether each stays in its place when a round ends, and only its height changes.
    pub stands: bool,
}

/// The dark ground's own colours in the picture of lights; on paper it is drawn
/// from the theme.
#[derive(Debug)]
pub struct Lights {
    /// The movement.
    pub motion: Motion,
    /// The ground of the picture.
    pub ground: Color32,
    /// The tray that says whose prayers are shown, the picked half and its words.
    pub tray: Color32,
    /// See [`Lights::tray`].
    pub pill: Color32,
    /// See [`Lights::tray`].
    pub pill_ink: Color32,
    /// The prayer under the title.
    pub quote: Color32,
    /// A light from its deepest to its brightest, and its heart.
    pub warm: [Color32; 2],
    /// See [`Lights::warm`].
    pub heart: Color32,
    /// A light that is off, this node's when it is, and an empty seat.
    pub dim: Color32,
    /// See [`Lights::dim`].
    pub off: Color32,
    /// See [`Lights::dim`].
    pub seat: Color32,
}

/// The pillars, seen from above and beside.
#[derive(Debug)]
pub struct Pillars {
    /// The movement.
    pub motion: Motion,
    /// The colours in the light theme, then in the dark one.
    pub stone: [Stone; 2],
    /// Where one stands: how far the ground is turned and tipped (radians) and
    /// how far off it is (heights of the figure), in a wide window.
    pub wide: View,
    /// The same in a narrow one.
    pub narrow: View,
    /// How high a pillar of all 333 rounds is while a few stand there, and in a crowd.
    pub few: f32,
    /// See [`Pillars::few`].
    pub many: f32,
    /// The size of the title under the picture, wide and narrow.
    pub title: [f32; 2],
}

/// The colours of the pillars.
#[derive(Clone, Copy, Debug)]
pub struct Stone {
    /// A believer's pillar.
    pub shaft: Color32,
    /// Its top.
    pub tip: Color32,
    /// The pillar and the way of this node's prayer.
    pub mine: Color32,
    /// The white of a top that is lit.
    pub heart: Color32,
    /// The lines and seats of the ground.
    pub ground: Color32,
}

/// Where the ground is seen from.
#[derive(Clone, Copy, Debug)]
pub struct View {
    /// How far it is turned.
    pub yaw: f32,
    /// How far it is tipped: 0 from its edge, a quarter turn from above.
    pub pitch: f32,
    /// How far off it is.
    pub far: f32,
}

impl Look {
    /// The look named `word`.
    #[must_use]
    pub fn of_word(word: &str) -> Option<&'static Self> {
        [&STANDARD, &super::anon::ANON].into_iter().find(|l| l.word == word)
    }

    /// The colours of its light or dark theme.
    #[must_use]
    pub fn tokens(&'static self, dark: bool) -> Tokens {
        tokens::of(self, dark)
    }

    /// The ink of a text to read: words that matter stand out of it by their ink
    /// where the face has no heavier weight.
    #[must_use]
    pub fn body(&self, t: &Tokens) -> Color32 {
        if self.faces.strong == self.faces.text { t.ink.lerp_to_gamma(t.dim, 0.55) } else { t.ink }
    }

    /// A small mark at `at`, as round as the rest of the look.
    pub fn dot(&self, p: &Painter, at: Pos2, radius: f32, colour: Color32) {
        if self.round {
            p.circle_filled(at, radius, colour);
        } else {
            p.rect_filled(Rect::from_center_size(at, Vec2::splat(radius * 1.8)), 0.0, colour);
        }
    }

    /// The key of the catalogue it says for `key`.
    #[must_use]
    pub fn says(&self, key: &'static str) -> &'static str {
        self.words.iter().find(|(k, _)| *k == key).map_or(key, |(_, said)| said)
    }

    /// How its picture moves.
    #[must_use]
    pub const fn motion(&self) -> Motion {
        match &self.picture {
            Picture::Lights(l) => l.motion,
            Picture::Pillars(p) => p.motion,
        }
    }

    /// The corners of a box that is round at its ends in the shared design, `half` its height.
    #[must_use]
    pub const fn end(&self, half: u8) -> Corner {
        if self.round { Corner::Round(half) } else { self.small }
    }
}

/// The box `rect` with its top left and bottom right cut off `by`, clockwise.
fn cut(rect: Rect, by: f32) -> Vec<Pos2> {
    let by = by.min(rect.width() / 2.0).min(rect.height() / 2.0);
    vec![
        pos2(rect.left() + by, rect.top()),
        rect.right_top(),
        pos2(rect.right(), rect.bottom() - by),
        pos2(rect.right() - by, rect.bottom()),
        rect.left_bottom(),
        pos2(rect.left(), rect.top() + by),
    ]
}

impl Corner {
    /// For what the toolkit draws itself, which knows round corners only.
    #[must_use]
    pub const fn radius(self) -> CornerRadius {
        match self {
            Self::Round(r) => CornerRadius::same(r),
            Self::Cut(_) => CornerRadius::ZERO,
        }
    }

    /// The same corners `by` points further out.
    #[must_use]
    pub const fn out(self, by: u8) -> Self {
        match self {
            Self::Round(r) => Self::Round(r.saturating_add(by)),
            Self::Cut(c) => Self::Cut(c.saturating_add(by / 2)),
        }
    }

    /// `rect` filled.
    pub fn fill(self, p: &Painter, rect: Rect, colour: Color32) {
        p.add(self.filled(rect, colour));
    }

    /// `rect` filled, as a shape.
    pub fn filled(self, rect: Rect, colour: Color32) -> Shape {
        match self {
            Self::Round(_) => Shape::rect_filled(rect, self.radius(), colour),
            Self::Cut(c) => Shape::convex_polygon(cut(rect, f32::from(c)), colour, Stroke::NONE),
        }
    }

    /// A line around `rect`, inside it or outside.
    pub fn line(self, p: &Painter, rect: Rect, line: Stroke, kind: StrokeKind) {
        p.add(self.lined(rect, line, kind));
    }

    /// A line around `rect` as a shape.
    pub fn lined(self, rect: Rect, line: Stroke, kind: StrokeKind) -> Shape {
        match self {
            Self::Round(_) => Shape::rect_stroke(rect, self.radius(), line, kind),
            Self::Cut(c) => {
                let half = line.width / 2.0;
                let rect = match kind {
                    StrokeKind::Inside => rect.shrink(half),
                    StrokeKind::Middle => rect,
                    StrokeKind::Outside => rect.expand(half),
                };
                Shape::closed_line(cut(rect, f32::from(c)), line)
            }
        }
    }
}

/// The outline of the 3 of IBM Plex Sans KR Bold (SIL Open Font License 1.1), as
/// the font holds it: points in font units from the top left, `false` for the
/// control point of a curve.
const PLEX_THREE: [(f32, f32, bool); 56] = [
    (246.0, 288.0, true),
    (302.0, 288.0, false),
    (353.0, 245.0, false),
    (353.0, 213.0, true),
    (353.0, 206.0, true),
    (353.0, 168.0, false),
    (304.0, 122.0, false),
    (259.0, 122.0, true),
    (217.0, 122.0, false),
    (143.0, 165.0, false),
    (117.0, 205.0, true),
    (23.0, 117.0, true),
    (43.0, 91.0, false),
    (89.0, 48.0, false),
    (147.0, 17.0, false),
    (219.0, 0.0, false),
    (264.0, 0.0, true),
    (320.0, 0.0, false),
    (411.0, 26.0, false),
    (476.0, 75.0, false),
    (511.0, 143.0, false),
    (511.0, 185.0, true),
    (511.0, 218.0, false),
    (490.0, 272.0, false),
    (453.0, 312.0, false),
    (405.0, 337.0, false),
    (378.0, 342.0, true),
    (378.0, 348.0, true),
    (409.0, 354.0, false),
    (462.0, 381.0, false),
    (501.0, 423.0, false),
    (523.0, 480.0, false),
    (523.0, 516.0, true),
    (523.0, 563.0, false),
    (485.0, 639.0, false),
    (415.0, 693.0, false),
    (317.0, 722.0, false),
    (258.0, 722.0, true),
    (205.0, 722.0, false),
    (123.0, 700.0, false),
    (62.0, 663.0, false),
    (17.0, 615.0, false),
    (0.0, 588.0, true),
    (111.0, 502.0, true),
    (134.0, 545.0, false),
    (201.0, 600.0, false),
    (258.0, 600.0, true),
    (309.0, 600.0, false),
    (366.0, 549.0, false),
    (366.0, 505.0, true),
    (366.0, 499.0, true),
    (366.0, 456.0, false),
    (301.0, 413.0, false),
    (244.0, 413.0, true),
    (181.0, 413.0, true),
    (181.0, 288.0, true),
];
/// The app's own look: the shared design of the NMT ecosystem.
pub static STANDARD: Look = Look {
    word: "standard",
    colours: tokens::SHARED.0,
    shadows: tokens::SHARED.1,
    shares: tokens::SHARED.2,
    faces: Faces {
        text: &["text", "hangul"],
        medium: &["text-medium", "hangul-medium", "hangul"],
        strong: &["text-strong", "hangul-strong", "hangul"],
        mono: &["mono", "text", "hangul"],
    },
    text: tokens::TEXT,
    label: tokens::LABEL,
    meta: tokens::META,
    section: tokens::SECTION,
    figure: tokens::FIGURE,
    hero: tokens::HERO,
    page_title: tokens::PAGE_TITLE,
    row: tokens::ROW,
    control: tokens::CONTROL,
    control_sm: tokens::CONTROL_SM,
    header: tokens::HEADER,
    gap_card: tokens::GAP_CARD,
    card_x: tokens::CARD_X,
    page_width: tokens::PAGE_WIDTH,
    card: Corner::Round(tokens::RADIUS_CARD),
    knob: Corner::Round(tokens::RADIUS_CONTROL),
    small: Corner::Round(tokens::RADIUS_SM),
    round: true,
    hold: Hold::Card,
    fill: Fill::Facets,
    chrome: Chrome::Header,
    three: Three { outline: &PLEX_THREE, size: vec2(523.0, 722.0), between: 0.12 },
    picture: Picture::Lights(Lights {
        motion: Motion { flight: 1.15, after: 0.14, arrival: 0.9, spring: 46.0, still: 7.4, stands: false },
        ground: Color32::from_rgb(12, 10, 9),
        tray: Color32::from_rgb(30, 26, 23),
        pill: Color32::from_rgb(82, 51, 32),
        pill_ink: Color32::from_rgb(255, 148, 66),
        quote: Color32::from_rgb(255, 170, 96),
        warm: [Color32::from_rgb(255, 122, 40), Color32::from_rgb(255, 200, 134)],
        heart: Color32::from_rgb(255, 246, 232),
        dim: Color32::from_rgb(128, 116, 107),
        off: Color32::from_rgb(150, 138, 128),
        seat: Color32::from_rgb(206, 186, 170),
    }),
    words: &[],
};

#[cfg(test)]
mod tests {
    use super::*;

    /// How far apart two opaque colours are to the eye (WCAG).
    fn contrast(a: Color32, b: Color32) -> f32 {
        let part = |v: u8| {
            let v = f32::from(v) / 255.0;
            if v <= 0.039_28 { v / 12.92 } else { ((v + 0.055) / 1.055).powf(2.4) }
        };
        let of = |c: Color32| 0.2126 * part(c.r()) + 0.7152 * part(c.g()) + 0.0722 * part(c.b());
        let (a, b) = (of(a), of(b));
        (a.max(b) + 0.05) / (a.min(b) + 0.05)
    }

    #[test]
    fn every_look_can_be_read_in_both_themes() {
        for look in [&STANDARD, &super::super::anon::ANON] {
            assert_eq!(Look::of_word(look.word), Some(look));
            for t in [look.tokens(false), look.tokens(true)] {
                for (name, ink, on, least) in [
                    ("ink", t.ink, t.ground, 7.0),
                    ("ink on a card", t.ink, t.surface, 7.0),
                    ("dim", t.dim, t.ground, 4.5),
                    ("seal ink", t.seal_ink, t.ground, 4.5),
                    ("on seal", t.on_seal, t.seal, 4.5),
                    ("bad", t.bad, t.ground, 4.5),
                    ("quiet", t.quiet, t.ground, 4.5),
                ] {
                    assert!(contrast(ink, on) >= least, "{} dark={} {name}: {}", look.word, t.dark, contrast(ink, on));
                }
            }
        }
    }

    #[test]
    fn a_cut_box_stays_in_its_box() {
        let r = Rect::from_min_size(pos2(4.0, 6.0), vec2(40.0, 10.0));
        let points = cut(r, 20.0);
        assert!(points.len() == 6 && points.iter().all(|p| r.expand(0.01).contains(*p)));
    }
}
