//! How the app looks, as one set of values: its colours, fonts, sizes, corners
//! and lines, how the window is laid out, its light and how it moves. The same
//! screens are drawn with another set and are another look; what a look says can
//! only change what is seen, never what the node does or what the screen tells
//! of it.
//!
//! A look is a folder with a `look.toml` (`v3/spec/look.md`), read by [`file`].
//! [`standard`] is the app's own, written in the same format
//! (`looks/standard/look.toml`).

mod assets;
mod check;
pub mod file;

use super::tokens::{self, Tokens};
use crate::catalog::{Lang, tr};
use egui::{Color32, CornerRadius, Painter, Pos2, Rect, Shape, Stroke, StrokeKind, Vec2, vec2};
use std::sync::LazyLock;

/// The colours, shadows and light of the light theme or the dark one, by the names
/// of the format.
#[derive(Clone, Debug, Default)]
pub struct Palette {
    /// The colours; [`file::COLOURS`] has their names.
    pub colours: Vec<(&'static str, Color32)>,
    /// The accent in five steps, the lightest first.
    pub planes: [Color32; 5],
    /// What a card casts, and the main button at rest and pressed.
    pub shadows: [Vec<tokens::Layer>; 3],
    /// How strong the two washes of light at the top left of a page are.
    pub page_light: [f32; 2],
}

/// The 3 the figure 333 is made of.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Three {
    /// Its outline: points from the top left, `false` for the control point of a curve.
    pub outline: Vec<(f32, f32, bool)>,
    /// The size of the outline.
    pub size: Vec2,
    /// The room between two 3s for their height.
    pub between: f32,
}

impl Three {
    /// How wide a 3 is for its height.
    #[must_use]
    pub fn wide(&self) -> f32 {
        self.size.x / self.size.y
    }

    /// How wide the whole figure is for its height.
    #[must_use]
    pub fn ratio(&self) -> f32 {
        3.0 * self.wide() + 2.0 * self.between
    }
}

/// One look, whole.
#[derive(Clone, Debug, Default)]
pub struct Look {
    /// The light theme, then the dark one.
    pub themes: [Palette; 2],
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
    /// The title of a page of the manual, and of any page with a large one.
    pub page_title: f32,
    /// The sentence under the picture, in a wide window and a narrow one.
    pub sentence: [f32; 2],
    /// A row with a switch.
    pub row: f32,
    /// Buttons and fields.
    pub control: f32,
    /// Small buttons, the language tray, the theme switch.
    pub control_sm: f32,
    /// The header, and the line of the connection.
    pub header: f32,
    /// Space between sections.
    pub gap_card: f32,
    /// The inner margin of a card, left and right.
    pub card_x: i8,
    /// The widest a page of rows grows.
    pub page_width: f32,
    /// How wide a hairline is.
    pub line: f32,
    /// The corners of cards and lists.
    pub card: Corner,
    /// The corners of buttons and fields.
    pub knob: Corner,
    /// The corners of small buttons, tags and the trays' choices.
    pub small: Corner,
    /// Whether what is round in the shared design (a switch, a mark, a tray) is
    /// round, or as the corners are.
    pub round: bool,
    /// What holds the rows of a section together.
    pub hold: Hold,
    /// What fills the one thing the screen asks for.
    pub fill: Fill,
    /// Where the ways to the pages are.
    pub menu: Menu,
    /// Whether the connection is said in a line across the top of every page, not
    /// only under the picture of the first screen.
    pub connection: bool,
    /// How a page begins.
    pub heads: Heads,
    /// Whether words that matter stand out by their ink, not by a heavier face.
    pub by_ink: bool,
    /// Whether the first screen says what is so now and leaves the rest to the
    /// answers under "What is 333?".
    pub brief: bool,
    /// The 3 of the figure.
    pub three: Three,
    /// The first screen's picture.
    pub picture: Picture,
    /// What the look says of its picture in its own words, by the language's code.
    pub words: Vec<(&'static str, Vec<(&'static str, String)>)>,
    /// The picture behind the pages, if it has one.
    pub backdrop: Option<Backdrop>,
}

impl PartialEq for Look {
    fn eq(&self, other: &Self) -> bool {
        std::ptr::eq(self, other)
    }
}

impl Eq for Look {}

/// How the picture behind the pages lies there; its pixels are in [`file::Worn`].
#[derive(Clone, Copy, Debug)]
pub struct Backdrop {
    /// How much of it shows in the light theme and in the dark one.
    pub strength: [f32; 2],
    /// Whether it repeats at its own size, not once across the window.
    pub tile: bool,
    /// How far it steps back under words that lie on the page itself.
    pub clear: f32,
}

/// Which corners of a cut box are cut: top left, top right, bottom right, bottom left.
pub type Cuts = [bool; 4];

/// The corners of a box.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Corner {
    /// Rounded by this radius.
    Round(u8),
    /// Some of them cut off this far from the corner.
    Cut(u8, Cuts),
}

impl Default for Corner {
    fn default() -> Self {
        Self::Round(0)
    }
}

/// What holds the rows of a section together.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Hold {
    /// A raised card with a hairline edge.
    #[default]
    Card,
    /// A line down their left from the section's name, on the bare ground.
    Rail,
    /// Nothing: the rows on the bare ground.
    Plain,
}

/// What fills the main button, a switch that is on and a picked mark.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Fill {
    /// The N's planes with their light and shadow (`super::face`).
    #[default]
    Facets,
    /// One colour.
    Flat,
}

/// Where the ways to the pages are.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Menu {
    /// Words in the header beside the lockup.
    #[default]
    Top,
    /// Down the left, or along the foot of a narrow window.
    Side,
    /// Along the foot of every window.
    Bottom,
}

/// How a page begins.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Heads {
    /// Its name over its first card, as over any other.
    #[default]
    Card,
    /// Its name, large.
    Large,
    /// Its name, large, and what it is about drawn from the node's own figures.
    Drawing,
}

/// The first screen's picture and its values.
#[derive(Clone, Debug)]
pub enum Picture {
    /// A light in the figure 333 for each prayer (`screen::home::paint`).
    Lights(Lights),
    /// A pillar on the ground of the figure for each believer (`screen::home::pillars`).
    Pillars(Pillars),
}

impl Default for Picture {
    fn default() -> Self {
        Self::Lights(Lights::default())
    }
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
    /// Whether each stays in its place when a round ends.
    pub stands: bool,
}

/// The picture of lights.
#[derive(Clone, Debug, Default)]
pub struct Lights {
    /// The movement.
    pub motion: Motion,
    /// Its colours in the light theme, then in the dark one.
    pub lamps: [Lamp; 2],
    /// Whether a light can be pulled with the pointer.
    pub pull: bool,
    /// Whether a light is round, or a square.
    pub round: bool,
    /// How large a light is, for the room it has.
    pub size: f32,
    /// How strong its glow is.
    pub glow: f32,
}

/// The colours of the picture of lights.
#[derive(Clone, Copy, Debug, Default)]
pub struct Lamp {
    /// The ground of the picture.
    pub ground: Color32,
    /// A light from its deepest to its brightest, and its heart.
    pub warm: [Color32; 2],
    /// See [`Lamp::warm`].
    pub heart: Color32,
    /// A light that is off, this node's when it is, and an empty seat.
    pub dim: Color32,
    /// See [`Lamp::dim`].
    pub off: Color32,
    /// See [`Lamp::dim`].
    pub seat: Color32,
    /// How strongly an empty seat is drawn.
    pub seats: f32,
    /// The light added to the ground around the figure: shares of red, green and blue.
    pub haze: [f32; 3],
    /// The tray that says whose prayers are shown, the picked half, its edge and its words.
    pub tray: Color32,
    /// See [`Lamp::tray`].
    pub pill: Color32,
    /// See [`Lamp::tray`].
    pub pill_line: Color32,
    /// See [`Lamp::tray`].
    pub pill_ink: Color32,
    /// The prayer under the title.
    pub quote: Color32,
}

/// The pillars, seen from above and beside.
#[derive(Clone, Debug, Default)]
pub struct Pillars {
    /// The movement.
    pub motion: Motion,
    /// The colours in the light theme, then in the dark one.
    pub stone: [Stone; 2],
    /// Whether the ground turns with the pointer.
    pub turn: bool,
    /// Where one stands: how far the ground is turned and tipped (radians) and
    /// how far off it is (heights of the figure), in a wide window.
    pub wide: View,
    /// The same in a narrow one.
    pub narrow: View,
    /// How high a pillar of all 333 rounds is while a few stand there, and in a crowd.
    pub few: f32,
    /// See [`Pillars::few`].
    pub many: f32,
}

/// The colours of the pillars.
#[derive(Clone, Copy, Debug, Default)]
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
#[derive(Clone, Copy, Debug, Default)]
pub struct View {
    /// How far it is turned.
    pub yaw: f32,
    /// How far it is tipped: 0 from its edge, a quarter turn from above.
    pub pitch: f32,
    /// How far off it is.
    pub far: f32,
}

/// What a look can say of its picture in its own words: the name in the format, and
/// the catalogue's text for a picture of lights and for one of pillars.
pub const SAID: [(&str, &str, &str); 6] = [
    ("light", "home.light", "pillar.light"),
    ("light-mine", "home.light_mine", "pillar.light_mine"),
    ("late", "home.late", "pillar.late"),
    ("late-one", "home.late_one", "pillar.late_one"),
    ("sample", "home.sample", "pillar.sample"),
    ("path", "", "pillar.path"),
];

/// The app's own look, read once from the file it carries.
#[must_use]
pub fn standard() -> &'static Look {
    static OWN: LazyLock<Look> = LazyLock::new(file::own);
    &OWN
}

impl Look {
    /// The colours of its light or dark theme.
    #[must_use]
    pub fn tokens(&'static self, dark: bool) -> Tokens {
        tokens::of(self, dark)
    }

    /// The ink of a text to read: words that matter stand out of it by their ink
    /// where the face has no heavier weight.
    #[must_use]
    pub fn body(&self, t: &Tokens) -> Color32 {
        if self.by_ink { t.ink.lerp_to_gamma(t.dim, 0.55) } else { t.ink }
    }

    /// A small mark at `at`, as round as the rest of the look.
    pub fn dot(&self, p: &Painter, at: Pos2, radius: f32, colour: Color32) {
        if self.round {
            p.circle_filled(at, radius, colour);
        } else {
            p.rect_filled(Rect::from_center_size(at, Vec2::splat(radius * 1.8)), 0.0, colour);
        }
    }

    /// What it says of its picture, `name` as in [`SAID`]; `{}` marks are not filled yet.
    #[must_use]
    pub fn says(&'static self, lang: Lang, name: &str) -> &'static str {
        // One a plugin adds has no words for a look's own picture.
        let code = if let Lang::Added(_) = lang { "en" } else { lang.code() };
        let own = self.words.iter().find(|(c, _)| *c == code).map_or(&[][..], |(_, own)| own);
        if let Some((_, said)) = own.iter().find(|(n, _)| *n == name) {
            return said;
        }
        let key = SAID.iter().find(|(n, ..)| *n == name).map_or("", |(_, lights, pillars)| match &self.picture {
            Picture::Lights(_) => lights,
            Picture::Pillars(_) => pillars,
        });
        if key.is_empty() { "" } else { tr(lang, key) }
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

    /// The corners of a small mark that is not round, cut `by` where corners are cut.
    #[must_use]
    pub const fn nick(&self, by: u8) -> Corner {
        match self.small {
            Corner::Cut(_, which) => Corner::Cut(by, which),
            Corner::Round(r) => Corner::Round(if r < by { r } else { by }),
        }
    }
}

/// The box `rect` with the corners `which` cut off `by`, clockwise from the top left.
fn cut(rect: Rect, by: f32, which: Cuts) -> Vec<Pos2> {
    let by = by.min(rect.width() / 2.0).min(rect.height() / 2.0);
    let corners = [
        (rect.left_top(), vec2(0.0, by), vec2(by, 0.0)),
        (rect.right_top(), vec2(-by, 0.0), vec2(0.0, by)),
        (rect.right_bottom(), vec2(0.0, -by), vec2(-by, 0.0)),
        (rect.left_bottom(), vec2(by, 0.0), vec2(0.0, -by)),
    ];
    let mut out = Vec::with_capacity(8);
    for ((at, before, after), off) in corners.into_iter().zip(which) {
        if off && by > 0.0 {
            out.extend([at + before, at + after]);
        } else {
            out.push(at);
        }
    }
    out
}

impl Corner {
    /// For what the toolkit draws itself, which knows round corners only.
    #[must_use]
    pub const fn radius(self) -> CornerRadius {
        match self {
            Self::Round(r) => CornerRadius::same(r),
            Self::Cut(..) => CornerRadius::ZERO,
        }
    }

    /// The same corners `by` points further out.
    #[must_use]
    pub const fn out(self, by: u8) -> Self {
        match self {
            Self::Round(r) => Self::Round(r.saturating_add(by)),
            Self::Cut(c, which) => Self::Cut(c.saturating_add(by / 2), which),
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
            Self::Cut(c, which) => Shape::convex_polygon(cut(rect, f32::from(c), which), colour, Stroke::NONE),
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
            Self::Cut(c, which) => {
                let half = line.width / 2.0;
                let rect = match kind {
                    StrokeKind::Inside => rect.shrink(half),
                    StrokeKind::Middle => rect,
                    StrokeKind::Outside => rect.expand(half),
                };
                Shape::closed_line(cut(rect, f32::from(c), which), line)
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use egui::pos2;

    #[test]
    fn a_cut_box_stays_in_its_box() {
        let r = Rect::from_min_size(pos2(4.0, 6.0), vec2(40.0, 10.0));
        for which in [[true, false, true, false], [true; 4], [false; 4], [false, true, false, false]] {
            let points = cut(r, 20.0, which);
            assert!(points.len() == 4 + which.iter().filter(|w| **w).count() && points.iter().all(|p| r.expand(0.01).contains(*p)));
        }
    }
}
