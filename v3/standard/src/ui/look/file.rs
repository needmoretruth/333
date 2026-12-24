//! Reads a look: the folder with its `look.toml`, its fonts and its pictures
//! (`v3/spec/look.md`). A value that is missing or wrong is the app's own instead,
//! and each is told in a line, so no file can keep the window from being drawn.

use super::assets::{self, Font};
use super::{Backdrop, Corner, Cuts, Fill, Heads, Hold, Lamp, Lights, Look, Menu, Motion, Palette, Picture, Pillars, SAID, Stone, Three, View, check};
use crate::catalog::{Lang, say, tr};
use crate::ui::fonts;
use crate::ui::tokens::Layer;
use egui::{Color32, ColorImage, FontDefinitions};
use std::path::{Path, PathBuf};
use toml_edit::{Document, Item, TableLike, Value};

/// The newest format this app reads.
pub const FORMAT: i64 = 1;
/// The file of a look's values.
pub const FILE: &str = "look.toml";
/// The most a file of values may hold.
const MOST: u64 = 128 * 1024;
/// The longest sentence a look says of its picture.
const LONGEST: usize = 240;

/// The colours of a theme: the name in the format, and the shared token the app's own is.
pub const COLOURS: [(&str, &str); 27] = [
    ("page", "page"),
    ("card", "surface-raised"),
    ("fill", "fill"),
    ("fill-strong", "fill-strong"),
    ("line", "edge"),
    ("line-strong", "edge-strong"),
    ("line-control", "edge-control"),
    ("text", "fg-strong"),
    ("text-soft", "fg-muted"),
    ("text-faint", "fg-hint"),
    ("text-inverse", "inverse-fg"),
    ("accent", "n-face-flat"),
    ("accent-line", "n-face-edge"),
    ("accent-text", "mark-text"),
    ("on-accent", "n-face-ink"),
    ("accent-glow", "n-face-tint"),
    ("focus", "ring"),
    ("picked", "selected"),
    ("picked-line", "edge-picked"),
    ("wait-text", "n-yellow-ink"),
    ("wait-fill", "n-yellow-soft"),
    ("wait-line", "n-yellow-line"),
    ("bad-text", "n-red-ink"),
    ("bad-fill", "n-red-soft"),
    ("good-dot", "n-green"),
    ("wait-dot", "n-yellow"),
    ("bad-dot", "n-red"),
];

/// The colours that may let through what is under them.
const THIN: [&str; 3] = ["fill", "fill-strong", "accent-glow"];

/// One thing to say of a look's file.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Note {
    /// The line of `look.toml`, where one is to blame.
    pub line: Option<usize>,
    /// What is said, a key of the catalogue, and what fills it.
    key: &'static str,
    values: Vec<String>,
    /// Whether something is wrong, not only left out.
    pub wrong: bool,
}

impl Note {
    /// Something to say that is no line of the file.
    #[must_use]
    pub fn plain(key: &'static str, values: &[&str]) -> Self {
        Self::wrong(key, values)
    }

    pub(super) fn wrong(key: &'static str, values: &[&str]) -> Self {
        Self { line: None, key, values: values.iter().map(|v| (*v).to_string()).collect(), wrong: true }
    }

    /// The names and values it is about.
    pub fn about(&self) -> impl Iterator<Item = &str> {
        self.values.iter().map(String::as_str)
    }

    /// The note in words, with its place in the file.
    #[must_use]
    pub fn say(&self, lang: Lang) -> String {
        // Why a file cannot be used is a key of the catalogue too.
        let values: Vec<&str> = self.values.iter().map(|v| if v.starts_with("looks.bad.") { tr(lang, v) } else { v.as_str() }).collect();
        // The places and names in it are no figures: its lines break as any others do.
        let what = say(lang, self.key, &values).replace(crate::catalog::NO_BREAK, " ");
        match self.line {
            Some(n) => say(lang, "looks.at", &[FILE, &n.to_string(), &what]).replace(crate::catalog::NO_BREAK, " "),
            None => what,
        }
    }
}

/// A look read and ready to be worn.
pub struct Worn {
    /// Its values.
    pub look: Look,
    /// Its fonts, with the app's behind them.
    pub fonts: FontDefinitions,
    /// The picture behind the pages in the light theme and in the dark one.
    pub backs: [Option<ColorImage>; 2],
    /// What there is to say of its file.
    pub notes: Vec<Note>,
}

/// A colour as the format writes it.
#[must_use]
pub(super) fn hex(c: Color32) -> String {
    let [r, g, b, a] = c.to_srgba_unmultiplied();
    if a == 255 { format!("#{r:02x}{g:02x}{b:02x}") } else { format!("#{r:02x}{g:02x}{b:02x}{a:02x}") }
}

/// `#rrggbb` or `#rrggbbaa` as its four parts.
fn parts_of(text: &str) -> Option<[u8; 4]> {
    let digits = text.strip_prefix('#').filter(|d| d.is_ascii() && matches!(d.len(), 6 | 8))?;
    let part = |i: usize| digits.get(i..i + 2).map_or(Some(255), |d| u8::from_str_radix(d, 16).ok());
    Some([part(0)?, part(2)?, part(4)?, part(6)?])
}

fn colour_of(text: &str) -> Option<Color32> {
    parts_of(text).map(|[r, g, b, a]| Color32::from_rgba_unmultiplied(r, g, b, a))
}

/// A table of the file: its name, and the keys asked for.
struct Table<'a> {
    name: String,
    of: Option<&'a dyn TableLike>,
    line: Option<usize>,
    asked: Vec<&'static str>,
}

/// Why a value cannot be used: the key of the catalogue and what fills it.
type Why = (&'static str, Vec<String>);

/// The file being read.
struct Reader<'a> {
    text: &'a str,
    notes: Vec<Note>,
}

#[allow(clippy::cast_possible_truncation, reason = "values of a drawing")]
fn number_of(v: &Value) -> Option<f32> {
    #[allow(clippy::cast_precision_loss, reason = "a whole number in a range far below")]
    v.as_float().or_else(|| v.as_integer().map(|n| n as f64)).map(|n| n as f32).filter(|n| n.is_finite())
}

fn numbers<const N: usize>(v: &Value) -> Option<[f32; N]> {
    let all: Option<Vec<f32>> = v.as_array()?.iter().map(number_of).collect();
    all?.try_into().ok()
}

fn ranged(low: f32, high: f32) -> Vec<String> {
    vec![low.to_string(), high.to_string()]
}

impl<'a> Reader<'a> {
    fn line(&self, at: Option<std::ops::Range<usize>>) -> Option<usize> {
        self.text.get(..at?.start).map(|before| before.matches('\n').count() + 1)
    }

    fn table(&self, name: &str, of: Option<&'a Item>) -> Table<'a> {
        let line = of.and_then(|i| self.line(i.span()));
        Table { name: name.into(), of: of.and_then(Item::as_table_like), line, asked: Vec::new() }
    }

    /// The table `key` inside `t`.
    fn inner(&mut self, t: &mut Table<'a>, key: &'static str) -> Table<'a> {
        t.asked.push(key);
        let name = Self::path(t, key);
        let new = self.table(&name, t.of.and_then(|of| of.get(key)));
        if new.of.is_none() && t.of.is_some_and(|of| of.contains_key(key)) {
            self.notes.push(Note { line: new.line, key: "looks.table", values: vec![name], wrong: true });
        }
        new
    }

    fn path(t: &Table<'_>, key: &str) -> String {
        if t.name.is_empty() { key.to_string() } else { format!("{}.{key}", t.name) }
    }

    /// The value of `key`, read by `read`; `own` where it is missing or cannot be used.
    fn get<T>(&mut self, t: &mut Table<'a>, key: &'static str, own: T, read: impl FnOnce(&Value) -> Result<T, Why>) -> T {
        self.maybe(t, key, read).unwrap_or_else(|missing| {
            if missing {
                self.left(t, key);
            }
            own
        })
    }

    /// Says that `key` is not there, or once that all of its table is not.
    fn left(&mut self, t: &Table<'a>, key: &str) {
        let what = if t.of.is_some() { Self::path(t, key) } else { t.name.clone() };
        let note = Note { line: t.line, key: "looks.missing", values: vec![what], wrong: false };
        if !self.notes.contains(&note) {
            self.notes.push(note);
        }
    }

    /// The value of `key`; whether it is missing where there is none, nothing being said of that.
    fn maybe<T>(&mut self, t: &mut Table<'a>, key: &'static str, read: impl FnOnce(&Value) -> Result<T, Why>) -> Result<T, bool> {
        t.asked.push(key);
        let Some(item) = t.of.and_then(|of| of.get(key)) else { return Err(true) };
        let out = item.as_value().ok_or(("looks.value", Vec::new())).and_then(read);
        out.map_err(|(said, rest)| {
            let values = std::iter::once(Self::path(t, key)).chain(rest).collect();
            self.notes.push(Note { line: self.line(item.span()), key: said, values, wrong: true });
            false
        })
    }

    fn num(&mut self, t: &mut Table<'a>, key: &'static str, (low, high): (f32, f32), own: f32) -> f32 {
        self.get(t, key, own, |v| number_of(v).filter(|n| (low..=high).contains(n)).ok_or_else(|| ("looks.number", ranged(low, high))))
    }

    /// A whole number of points small enough for a corner or a margin.
    fn small(&mut self, t: &mut Table<'a>, key: &'static str, range: (f32, f32), own: u8) -> u8 {
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss, reason = "the ranges asked for are within a byte")]
        let whole = self.num(t, key, range, f32::from(own)).round() as u8;
        whole
    }

    fn many<const N: usize>(&mut self, t: &mut Table<'a>, key: &'static str, (low, high): (f32, f32), own: [f32; N]) -> [f32; N] {
        self.get(t, key, own, |v| {
            numbers(v).filter(|all| all.iter().all(|n| (low..=high).contains(n))).ok_or_else(|| {
                let mut rest = vec![N.to_string()];
                rest.extend(ranged(low, high));
                ("looks.numbers", rest)
            })
        })
    }

    fn yes(&mut self, t: &mut Table<'a>, key: &'static str, own: bool, [no, yes]: [&'static str; 2]) -> bool {
        self.kind(t, key, own, &[(no, false), (yes, true)])
    }

    fn kind<T: Copy>(&mut self, t: &mut Table<'a>, key: &'static str, own: T, all: &[(&'static str, T)]) -> T {
        self.get(t, key, own, |v| {
            let names = || vec![all.iter().map(|(n, _)| format!("\"{n}\"")).collect::<Vec<_>>().join(", ")];
            v.as_str().and_then(|w| all.iter().find(|(n, _)| *n == w)).map(|(_, k)| *k).ok_or_else(|| ("looks.kind", names()))
        })
    }

    fn colour(&mut self, t: &mut Table<'a>, key: &'static str, own: Color32, thin: bool) -> Color32 {
        self.get(t, key, own, |v| {
            let c = v.as_str().and_then(colour_of).ok_or(("looks.colour", Vec::new()))?;
            if thin || c.is_opaque() { Ok(c) } else { Err(("looks.opaque", Vec::new())) }
        })
    }

    /// Whatever of `t` was not asked for, with the nearest name that is.
    fn rest(&mut self, t: &Table<'a>) {
        let Some(of) = t.of else { return };
        for (key, _) in of.iter().filter(|(k, _)| !t.asked.contains(k)) {
            let line = of.get_key_value(key).and_then(|(k, _)| self.line(k.span()));
            let near = t.asked.iter().map(|k| (apart(k, key), *k)).min().filter(|(d, _)| *d <= 3 && *d < key.chars().count());
            let short: String = key.chars().take(40).collect();
            let (said, values) = match near {
                Some((_, k)) => ("looks.near", vec![Self::path(t, &short), k.to_string()]),
                None => ("looks.unknown", vec![Self::path(t, &short)]),
            };
            self.notes.push(Note { line, key: said, values, wrong: true });
        }
    }
}

/// How many letters two names are apart.
fn apart(a: &str, b: &str) -> usize {
    let b: Vec<char> = b.chars().take(64).collect();
    let mut row: Vec<usize> = (0..=b.len()).collect();
    for (i, x) in a.chars().enumerate() {
        let mut before = i;
        let mut left = i + 1;
        if let Some(first) = row.first_mut() {
            *first = left;
        }
        for (cell, y) in row.iter_mut().skip(1).zip(&b) {
            let new = (before + usize::from(x != *y)).min(left + 1).min(*cell + 1);
            before = std::mem::replace(cell, new);
            left = new;
        }
    }
    row.last().copied().unwrap_or(0)
}

/// The layers of a shadow.
fn layers(v: &Value) -> Result<Vec<Layer>, Why> {
    let bad = || ("looks.layers", Vec::new());
    let all = v.as_array().filter(|a| a.len() <= 4).ok_or_else(bad)?;
    let one = |v: &Value| -> Option<Layer> {
        let t = v.as_inline_table()?;
        let known = ["inside", "x", "y", "blur", "spread", "colour"];
        if t.iter().any(|(k, _)| !known.contains(&k)) {
            return None;
        }
        let n = |key: &str| t.get(key).map_or(Some(0.0), |v| number_of(v).filter(|n| n.abs() <= 60.0));
        let inside = t.get("inside").map_or(Some(false), Value::as_bool)?;
        let c = t.get("colour")?.as_str().and_then(parts_of)?;
        Some((inside, [n("x")?, n("y")?, n("blur")?.max(0.0), n("spread")?], c))
    };
    all.iter().map(one).collect::<Option<Vec<_>>>().ok_or_else(bad)
}

impl<'a> Reader<'a> {
    fn palette(&mut self, t: &mut Table<'a>, own: &Palette) -> Palette {
        let colours = COLOURS
            .iter()
            .map(|(name, _)| {
                let base = own.colours.iter().find(|(n, _)| n == name).map_or(Color32::TRANSPARENT, |(_, c)| *c);
                (*name, self.colour(t, name, base, THIN.contains(name)))
            })
            .collect();
        let planes = self.get(t, "planes", own.planes, |v| {
            let all: Option<Vec<Color32>> = v.as_array().and_then(|a| a.iter().map(|v| v.as_str().and_then(colour_of).filter(Color32::is_opaque)).collect());
            all.and_then(|a| a.try_into().ok()).ok_or(("looks.planes", Vec::new()))
        });
        let [card, rest, press] = &own.shadows;
        Palette {
            colours,
            planes,
            shadows: [
                self.get(t, "shadow", card.clone(), layers),
                self.get(t, "button-shadow", rest.clone(), layers),
                self.get(t, "button-shadow-pressed", press.clone(), layers),
            ],
            page_light: self.many(t, "page-light", (0.0, 0.4), own.page_light),
        }
    }

    fn sizes(&mut self, t: &mut Table<'a>, look: &mut Look) {
        look.text = self.num(t, "text", (13.0, 22.0), look.text);
        look.label = self.num(t, "label", (12.0, 20.0), look.label);
        look.meta = self.num(t, "small", (12.0, 18.0), look.meta);
        look.section = self.num(t, "section", (14.0, 30.0), look.section);
        look.figure = self.num(t, "figure", (20.0, 60.0), look.figure);
        look.hero = self.num(t, "title", (16.0, 44.0), look.hero);
        look.page_title = self.num(t, "page-title", (18.0, 48.0), look.page_title);
        look.sentence = self.many(t, "sentence", (18.0, 48.0), look.sentence);
        look.row = self.num(t, "row", (48.0, 88.0), look.row);
        look.control = self.num(t, "control", (44.0, 60.0), look.control);
        look.control_sm = self.num(t, "control-small", (34.0, 52.0), look.control_sm);
        look.header = self.num(t, "header", (48.0, 88.0), look.header);
        look.gap_card = self.num(t, "section-gap", (16.0, 72.0), look.gap_card);
        look.card_x = i8::try_from(self.small(t, "card-margin", (14.0, 36.0), look.card_x.unsigned_abs())).unwrap_or(20);
        look.page_width = self.num(t, "page-width", (560.0, 960.0), look.page_width);
        look.line = self.num(t, "line", (0.5, 3.0), look.line);
    }

    fn corners(&mut self, t: &mut Table<'a>, look: &mut Look) {
        let was = |c: Corner| match c {
            Corner::Round(r) | Corner::Cut(r, _) => r,
        };
        let cut = self.yes(t, "style", matches!(look.card, Corner::Cut(..)), ["round", "cut"]);
        let which = if cut || t.of.is_some_and(|of| of.contains_key("cut")) {
            self.get(t, "cut", [true, false, true, false], |v| {
                let names = ["top-left", "top-right", "bottom-right", "bottom-left"];
                let bad = || ("looks.corners", Vec::new());
                let all: Vec<&str> = v.as_array().ok_or_else(bad)?.iter().map(|v| v.as_str().unwrap_or("")).collect();
                if all.iter().all(|c| names.contains(c)) { Ok(names.map(|n| all.contains(&n))) } else { Err(bad()) }
            })
        } else {
            Cuts::default()
        };
        let make = |by: u8| if cut { Corner::Cut(by, which) } else { Corner::Round(by) };
        look.card = make(self.small(t, "card", (0.0, 28.0), was(look.card)));
        look.knob = make(self.small(t, "button", (0.0, 28.0), was(look.knob)));
        look.small = make(self.small(t, "small", (0.0, 18.0), was(look.small)));
    }

    fn frame(&mut self, t: &mut Table<'a>, look: &mut Look) {
        look.menu = self.kind(t, "menu", look.menu, &[("top", Menu::Top), ("side", Menu::Side), ("bottom", Menu::Bottom)]);
        look.connection = self.yes(t, "connection", look.connection, ["words", "line"]);
        look.hold = self.kind(t, "rows", look.hold, &[("card", Hold::Card), ("rail", Hold::Rail), ("plain", Hold::Plain)]);
        look.heads = self.kind(t, "heads", look.heads, &[("card", Heads::Card), ("large", Heads::Large), ("drawing", Heads::Drawing)]);
        look.round = !self.yes(t, "marks", !look.round, ["round", "square"]);
        look.fill = self.kind(t, "accent", look.fill, &[("planes", Fill::Facets), ("flat", Fill::Flat)]);
        look.by_ink = self.yes(t, "emphasis", look.by_ink, ["weight", "ink"]);
        look.brief = self.yes(t, "sentences", look.brief, ["full", "short"]);
    }

    fn three(&mut self, t: &mut Table<'a>, dir: Option<&Path>, own: &Three) -> Three {
        let between = self.num(t, "between", (0.03, 0.5), own.between);
        let narrow =
            self.maybe(t, "narrow", |v| number_of(v).filter(|n| (0.5..=1.5).contains(n)).ok_or_else(|| ("looks.number", ranged(0.5, 1.5)))).unwrap_or(1.0);
        let why = |e: assets::Bad| ("looks.three", vec![e.to_string()]);
        let from_font = self.maybe(t, "font", |v| {
            let font = font_of(v).ok_or(("looks.font", Vec::new()))?;
            assets::font(dir, &font).and_then(|bytes| assets::three_of(&bytes, &font)).map_err(why)
        });
        let read = match from_font {
            Ok(outline) => Some(outline),
            Err(missing) => {
                let drawn =
                    self.maybe(t, "outline", |v| v.as_str().filter(|d| d.len() < 20_000).and_then(assets::outline_of).ok_or(("looks.outline", Vec::new())));
                if missing && drawn.as_ref().is_err_and(|m| *m) {
                    self.left(t, "font");
                }
                drawn.ok()
            }
        };
        let Some((outline, size)) = read else { return Three { between, ..own.clone() } };
        let outline: Vec<_> = outline.into_iter().map(|(x, y, on)| (x * narrow, y, on)).collect();
        Three { outline, size: egui::vec2(size.x * narrow, size.y), between }
    }

    fn motion(&mut self, t: &mut Table<'a>, own: Motion) -> Motion {
        Motion {
            flight: self.num(t, "flight", (0.2, 4.0), own.flight),
            after: self.num(t, "after", (0.0, 1.0), own.after),
            arrival: self.num(t, "arrival", (0.1, 4.0), own.arrival),
            spring: self.num(t, "spring", (4.0, 160.0), own.spring),
            still: self.num(t, "still", (2.0, 24.0), own.still),
            stands: own.stands,
        }
    }
}

/// The colour `name` of a theme.
fn of(p: &Palette, name: &str) -> Color32 {
    p.colours.iter().find(|(n, _)| *n == name).map_or(Color32::GRAY, |(_, c)| *c)
}

/// What a light is drawn in where the look does not say: the theme's own colours.
fn lamp_from(p: &Palette) -> Lamp {
    let [heart, bright, _, deep, _] = p.planes;
    Lamp {
        ground: of(p, "page"),
        warm: [deep, bright],
        heart,
        dim: of(p, "text-faint"),
        off: of(p, "text-faint"),
        seat: of(p, "text"),
        seats: 0.18,
        haze: [0.0; 3],
        tray: of(p, "fill"),
        pill: of(p, "card"),
        pill_line: of(p, "picked-line"),
        pill_ink: of(p, "text"),
        quote: of(p, "accent-text"),
    }
}

/// The same for a pillar.
fn stone_from(p: &Palette) -> Stone {
    let [heart, ..] = p.planes;
    let accent = of(p, "accent");
    Stone { shaft: of(p, "text-soft"), tip: accent, mine: accent, heart, ground: of(p, "text-faint") }
}

impl<'a> Reader<'a> {
    fn lamp(&mut self, t: &mut Table<'a>, own: Lamp) -> Lamp {
        Lamp {
            ground: self.colour(t, "ground", own.ground, false),
            warm: [self.colour(t, "deep", own.warm[0], false), self.colour(t, "bright", own.warm[1], false)],
            heart: self.colour(t, "heart", own.heart, false),
            dim: self.colour(t, "off", own.dim, false),
            off: self.colour(t, "mine-off", own.off, false),
            seat: self.colour(t, "seat", own.seat, false),
            seats: self.num(t, "seats", (0.0, 1.0), own.seats),
            haze: self.many(t, "haze", (0.0, 0.4), own.haze),
            tray: self.colour(t, "tray", own.tray, true),
            pill: self.colour(t, "pill", own.pill, true),
            pill_line: self.colour(t, "pill-line", own.pill_line, true),
            pill_ink: self.colour(t, "pill-text", own.pill_ink, false),
            quote: self.colour(t, "quote", own.quote, false),
        }
    }

    fn stone(&mut self, t: &mut Table<'a>, own: Stone) -> Stone {
        Stone {
            shaft: self.colour(t, "pillar", own.shaft, false),
            tip: self.colour(t, "tip", own.tip, false),
            mine: self.colour(t, "mine", own.mine, false),
            heart: self.colour(t, "heart", own.heart, false),
            ground: self.colour(t, "ground", own.ground, false),
        }
    }

    fn view(&mut self, t: &mut Table<'a>, key: &'static str, own: View) -> View {
        let [yaw, pitch, far] = self.get(t, key, [own.yaw, own.pitch, own.far], |v| {
            let good = |[yaw, pitch, far]: &[f32; 3]| yaw.abs() <= 1.2 && (0.35..=1.4).contains(pitch) && (1.8..=8.0).contains(far);
            numbers(v).filter(good).ok_or(("looks.view", Vec::new()))
        });
        View { yaw, pitch, far }
    }

    fn picture(&mut self, t: &mut Table<'a>, themes: &mut [Table<'a>; 2], palettes: &[Palette; 2], own: &Picture) -> Picture {
        #[derive(Clone, Copy, PartialEq)]
        enum Kind {
            Lights,
            Pillars,
        }
        let was = if matches!(own, Picture::Lights(_)) { Kind::Lights } else { Kind::Pillars };
        let kind = self.kind(t, "kind", was, &[("lights", Kind::Lights), ("pillars", Kind::Pillars)]);
        let ([light, dark], [day, night]) = (themes, palettes);
        if kind == Kind::Lights {
            let base = if let Picture::Lights(l) = own { l.clone() } else { Lights { round: true, size: 1.0, glow: 1.0, ..Lights::default() } };
            let mut motion = self.motion(t, base.motion);
            motion.stands = self.yes(t, "waits", base.motion.stands, ["around", "in-place"]);
            let pull = self.yes(t, "drag", base.pull, ["none", "pull"]);
            return Picture::Lights(Lights {
                motion,
                // Where nothing keeps a light, nothing can bring it back.
                pull: pull && !motion.stands,
                round: !self.yes(t, "shape", !base.round, ["round", "square"]),
                size: self.num(t, "size", (0.5, 1.8), base.size),
                glow: self.num(t, "glow", (0.0, 1.5), base.glow),
                lamps: [self.lamp(light, lamp_from(day)), self.lamp(dark, lamp_from(night))],
            });
        }
        let motion = Motion { flight: 1.0, after: 0.1, arrival: 1.4, spring: 52.0, still: 7.0, stands: true };
        let tall = |own: f32| (own, (0.05, 1.0));
        let ((few, few_in), (many, many_in)) = (tall(0.62), tall(0.15));
        Picture::Pillars(Pillars {
            motion: self.motion(t, motion),
            turn: self.yes(t, "drag", true, ["none", "turn"]),
            wide: self.view(t, "wide", View { yaw: -0.36, pitch: 0.80, far: 2.75 }),
            narrow: self.view(t, "narrow", View { yaw: -0.86, pitch: 0.86, far: 3.1 }),
            few: self.num(t, "height-few", few_in, few),
            many: self.num(t, "height-many", many_in, many),
            stone: [self.stone(light, stone_from(day)), self.stone(dark, stone_from(night))],
        })
    }

    /// The look's own sentences for its picture.
    fn words(&mut self, t: &mut Table<'a>, pillars: bool) -> Vec<(&'static str, String)> {
        let mut out = Vec::new();
        for (name, lights, stones) in SAID {
            let key = if pillars { stones } else { lights };
            if key.is_empty() {
                continue;
            }
            let marks = tr(Lang::En, key).matches("{}").count();
            let said = self.maybe(t, name, |v| {
                let text = v.as_str().map(str::trim).filter(|s| s.chars().count() <= LONGEST && !s.chars().any(char::is_control));
                let text = text.ok_or_else(|| ("looks.words", vec![LONGEST.to_string()]))?;
                if text.matches("{}").count() == marks { Ok(text.to_string()) } else { Err(("looks.marks", vec![marks.to_string()])) }
            });
            if let Ok(text) = said {
                out.push((name, text));
            }
        }
        out
    }
}

/// A font as the format names it: a file, or a table with the file, its weight and its shift.
fn font_of(v: &Value) -> Option<Font> {
    if let Some(file) = v.as_str() {
        return Some(Font { file: file.into(), weight: None, shift: 0.0 });
    }
    let t = v.as_inline_table()?;
    if t.iter().any(|(k, _)| !["file", "weight", "shift"].contains(&k)) {
        return None;
    }
    let weight = match t.get("weight") {
        Some(v) => Some(number_of(v).filter(|n| (1.0..=1000.0).contains(n))?),
        None => None,
    };
    let shift = t.get("shift").map_or(Some(0.0), |v| number_of(v).filter(|n| n.abs() <= 0.5))?;
    Some(Font { file: t.get("file")?.as_str()?.into(), weight, shift })
}

impl<'a> Reader<'a> {
    /// The families of the look and the fonts they need, the app's behind them.
    fn fonts(&mut self, t: &mut Table<'a>, dir: Option<&Path>) -> FontDefinitions {
        let mut set = assets::Set::new(dir);
        let mut text: Option<Vec<String>> = None;
        // One line for the letters of a family, whichever of its fonts they come from.
        let mut families: Vec<Vec<String>> = Vec::new();
        for (key, own) in fonts::FAMILIES {
            t.asked.push(key);
            let item = t.of.and_then(|of| of.get(key));
            let mut names: Vec<String> = Vec::new();
            let list = item.map(|i| (i.as_value().and_then(Value::as_array), self.line(i.span())));
            match list {
                Some((Some(all), line)) if all.len() <= 6 => {
                    for v in all {
                        let read = font_of(v).ok_or_else(|| Note::wrong("looks.font", &[&Self::path(t, key)]));
                        let named = read.and_then(|f| set.add(&f).map_err(|e| Note::wrong("looks.file", &[&f.file, &e.to_string()])));
                        match named {
                            Ok(name) => names.push(name),
                            Err(note) => self.notes.push(Note { line, ..note }),
                        }
                    }
                }
                Some((_, line)) => self.notes.push(Note { line, ..Note::wrong("looks.font", &[&Self::path(t, key)]) }),
                None => self.left(t, key),
            }
            // The look's own text goes on where a family of it has no letter, or names none.
            for more in text.iter().flatten() {
                if !names.contains(more) {
                    names.push(more.clone());
                }
            }
            text.get_or_insert_with(|| names.clone());
            for more in own {
                if !names.iter().any(|n| n == more) {
                    names.push((*more).to_string());
                }
            }
            families.push(set.on_one_line(names));
        }
        set.done(families)
    }

    /// The pictures behind the pages, and how they lie there.
    fn image(&mut self, t: &mut Table<'a>, dir: Option<&Path>) -> (Option<Backdrop>, [Option<ColorImage>; 2]) {
        if t.of.is_none() {
            return (None, [None, None]);
        }
        let mut one = |r: &mut Self, key| {
            r.maybe(t, key, |v| {
                let name = v.as_str().ok_or(("looks.picture_name", Vec::new()))?;
                assets::picture(dir, name).map_err(|e| ("looks.file_of", vec![name.chars().take(60).collect(), e.to_string()]))
            })
            .ok()
        };
        let backs = [one(self, "light"), one(self, "dark")];
        let strength = self.many(t, "strength", (0.0, 1.0), [0.3, 0.3]);
        let tile = self.yes(t, "fit", false, ["cover", "tile"]);
        let clear = self.num(t, "clear", (0.0, 1.0), 0.6);
        if backs.iter().all(Option::is_none) { (None, backs) } else { (Some(Backdrop { strength, tile, clear }), backs) }
    }

    /// Everything the file says, `own` for what it does not.
    fn whole(&mut self, root: &'a dyn TableLike, dir: Option<&Path>, own: &Look) -> (Look, FontDefinitions, [Option<ColorImage>; 2]) {
        let mut look = own.clone();
        let mut top = Table { name: String::new(), of: Some(root), line: None, asked: Vec::new() };
        let format = self.get(&mut top, "format", FORMAT, |v| v.as_integer().filter(|n| *n >= 1).ok_or(("looks.format", Vec::new())));
        let newer = format > FORMAT;
        let mut themes = [self.inner(&mut top, "light"), self.inner(&mut top, "dark")];
        let mut pictures = {
            let [light, dark] = &mut themes;
            [self.inner(light, "picture"), self.inner(dark, "picture")]
        };
        {
            let ([light, dark], [day, night]) = (&mut themes, &own.themes);
            look.themes = [self.palette(light, day), self.palette(dark, night)];
        }
        let mut all: Vec<Table<'a>> = ["size", "corner", "frame", "three", "picture", "font", "image", "words"].map(|k| self.inner(&mut top, k)).into();
        let mut words = Vec::new();
        let (mut defined, mut backs) = (FontDefinitions::empty(), [None, None]);
        for t in &mut all {
            match t.name.as_str() {
                "size" => self.sizes(t, &mut look),
                "corner" => self.corners(t, &mut look),
                "frame" => self.frame(t, &mut look),
                "three" => look.three = self.three(t, dir, &own.three),
                "picture" => look.picture = self.picture(t, &mut pictures, &look.themes, &own.picture),
                "font" => defined = self.fonts(t, dir),
                "image" => (look.backdrop, backs) = self.image(t, dir),
                _ => {
                    let pillars = matches!(look.picture, Picture::Pillars(_));
                    words = vec![self.inner(t, "en"), self.inner(t, "ko")];
                    look.words = [&mut words[..]].into_iter().flatten().map(|w| self.words(w, pillars)).collect::<Vec<_>>().try_into().unwrap_or_default();
                }
            }
        }
        // A newer format has names of its own: they are not mistakes.
        if newer {
            self.notes.push(Note::wrong("looks.newer", &[]));
        } else {
            for t in [&top].into_iter().chain(&themes).chain(&pictures).chain(&all).chain(&words) {
                self.rest(t);
            }
        }
        (look, defined, backs)
    }
}

/// Reads the text of a look whose other files are in `dir`.
fn parse(text: &str, dir: Option<&Path>, own: &Look) -> Result<Worn, Note> {
    let mut r = Reader { text, notes: Vec::new() };
    let doc = Document::parse(text).map_err(|e| {
        let said = e.message().lines().next().unwrap_or_default().to_string();
        Note { line: r.line(e.span()), ..Note::wrong("looks.syntax", &[&said]) }
    })?;
    let (look, fonts, backs) = r.whole(doc.as_table(), dir, own);
    let mut notes = r.notes;
    notes.sort_by_key(|n| (!n.wrong, n.line));
    Ok(Worn { look, fonts, backs, notes })
}

/// The app's own look from the file it carries.
pub(super) fn own() -> Look {
    parse(OWN, None, &Look::default()).map(|w| w.look).unwrap_or_default()
}

const OWN: &str = include_str!("../../../looks/standard/look.toml");

/// The look `text` says, for a test.
#[cfg(test)]
pub(crate) fn of_text(text: &str) -> Look {
    parse(text, None, super::standard()).map(|w| w.look).unwrap_or_default()
}

/// The app's own look, ready to be worn.
#[must_use]
pub fn standard() -> Worn {
    Worn { look: super::standard().clone(), fonts: fonts::own(), backs: [None, None], notes: Vec::new() }
}

/// Reads the look in the folder `dir`.
///
/// # Errors
/// What there is to say when there is nothing to wear: no file, or one that is not TOML.
pub fn read(dir: &Path) -> Result<Worn, Note> {
    let text = assets::read(Some(dir), FILE, MOST).map_err(|e| Note::wrong("looks.file", &[&dir.join(FILE).display().to_string(), &e.to_string()]))?;
    let text = String::from_utf8(text).map_err(|_| Note::wrong("looks.syntax", &["not UTF-8"]))?;
    let mut worn = parse(&text, Some(dir), super::standard())?;
    let mut backs = [Vec::new(), Vec::new()];
    if let Some(b) = &mut worn.look.backdrop {
        for (((image, strength), theme), (back, name)) in
            worn.backs.iter().zip(&mut b.strength).zip(&worn.look.themes).zip(backs.iter_mut().zip(["light", "dark"]))
        {
            let Some(image) = image else { continue };
            let (least, seen) = assets::quiet(image, theme, *strength);
            if least < *strength {
                worn.notes.insert(0, Note::wrong("looks.strength", &[name, &format!("{least:.2}")]));
                *strength = least;
            }
            *back = seen;
        }
    }
    let mut mended = Vec::new();
    check::mend(&mut worn.look, backs, &mut mended);
    mended.append(&mut worn.notes);
    mended.sort_by_key(|n| !n.wrong);
    worn.notes = mended;
    Ok(worn)
}

/// When the files of the look in `dir` were last changed and how large they are, to
/// see that they are others.
#[must_use]
pub fn stamp(dir: &Path) -> Vec<(PathBuf, u64, Option<std::time::SystemTime>)> {
    let mut out: Vec<_> = std::fs::read_dir(dir)
        .into_iter()
        .flatten()
        .flatten()
        .take(200)
        .filter_map(|f| f.metadata().ok().map(|m| (f.path(), m.len(), m.modified().ok())))
        .collect();
    out.sort();
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The looks of the repository's plugins.
    fn looks() -> Vec<PathBuf> {
        let plugins = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../plugins");
        std::fs::read_dir(plugins).into_iter().flatten().flatten().map(|d| d.path().join("look")).filter(|d| d.join(FILE).is_file()).collect()
    }

    fn folder(name: &str, text: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("n333-look-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        assert!(std::fs::create_dir_all(&dir).is_ok() && std::fs::write(dir.join(FILE), text).is_ok());
        dir
    }

    fn said(text: &str) -> Vec<String> {
        parse(text, None, crate::ui::look::standard())
            .map_or_else(|n| vec![n.say(Lang::En)], |w| w.notes.iter().filter(|n| n.wrong).map(|n| n.say(Lang::En)).collect())
    }

    #[test]
    fn the_own_look_and_every_plugins_say_everything_and_nothing_wrong() {
        let own = parse(OWN, None, &Look::default()).map(|w| w.notes);
        assert_eq!(own, Ok(Vec::new()));
        let mut own = crate::ui::look::standard().clone();
        let mut notes = Vec::new();
        check::mend(&mut own, [Vec::new(), Vec::new()], &mut notes);
        assert_eq!(notes, Vec::new(), "the app's own colours are readable by its own rule");
        assert!(!looks().is_empty());
        for dir in looks() {
            let notes = read(&dir).map(|w| w.notes);
            assert_eq!(notes, Ok(Vec::new()), "{}", dir.display());
        }
    }

    #[test]
    fn a_fault_is_told_with_its_line_and_the_own_value_is_used() {
        let one = |text: &str| {
            let all = said(&format!("format = 1\n{text}"));
            assert_eq!(all.len(), 1, "{all:?}");
            all.first().cloned().unwrap_or_default()
        };
        assert_eq!(one("[size]\ntext = 90\n"), "look.toml, line 3: size.text must be a number from 13 to 22.");
        assert!(one("[size]\ntxt = 15\n").contains("Did you mean text?"));
        assert!(one("[frame]\nmenu = \"left\"\n").contains("\"top\", \"side\", \"bottom\""));
        assert!(one("[dark]\ncard = \"#12345678\"\n").contains("lets nothing through"));
        assert!(one("[dark]\ncard = \"red\"\n").contains("dark.card"));
        assert!(one("[light]\nshadow = [{ x = 900, colour = \"#000000\" }]\n").contains("light.shadow"));
        assert!(one("[three]\noutline = \"M0 0L10 0\"\n").contains("three.outline"));
        assert_eq!(super::standard().look.three.outline.len(), 56, "the points the font itself holds");
        assert!(one("[words.en]\nlate = \"some\"\n").contains("1 pairs"));
        assert!(one("[picture]\nkind = \"pillars\"\npull = 1\n").contains("picture.pull"));
        assert!(one("[font]\ntext = [\"../../etc/passwd\"]\n").contains("outside the folder"));
        assert!(one("light = 3\n").contains("light"));
        assert!(said("format = 1\n[size\n").first().is_some_and(|s| s.starts_with("look.toml, line 2")));
        assert!(said("format = 7\nnew-thing = 3\n").first().is_some_and(|s| s.contains("newer")));
        let mended = of_text("format = 1\n[size]\ntext = 90\nlabel = 15\n");
        assert_eq!((mended.text, mended.label), (crate::ui::look::standard().text, 15.0));
    }

    #[test]
    fn no_text_of_a_look_is_unreadable() {
        for text in [
            "[light]\npage = \"#ffffff\"\ntext = \"#fefefe\"\ntext-soft = \"#eeeeee\"\n",
            "[light]\npage = \"#ffffff\"\ncard = \"#000000\"\ntext = \"#111111\"\n",
            "[dark]\npage = \"#777777\"\ncard = \"#787878\"\nfill = \"#ffffff\"\n",
            "[light]\naccent = \"#ffffff\"\non-accent = \"#ffffff\"\n[frame]\naccent = \"flat\"\n",
        ] {
            let dir = folder("ink", &format!("format = 1\n{text}"));
            let worn = read(&dir);
            let Ok(worn) = worn else { return assert!(worn.is_ok()) };
            assert!(worn.notes.iter().any(|n| n.wrong), "{text}");
            for p in &worn.look.themes {
                for (ink, on) in [
                    ("text", "page"),
                    ("text", "card"),
                    ("text-soft", "page"),
                    ("text-soft", "card"),
                    ("text-faint", "card"),
                    ("accent-text", "card"),
                    ("bad-text", "page"),
                ] {
                    let k = check::contrast(of(p, ink), of(p, on));
                    assert!(k >= 4.5, "{ink} on {on}: {k} in {text}");
                }
            }
            let _ = std::fs::remove_dir_all(dir);
        }
    }

    #[test]
    fn files_that_would_hurt_are_left_alone() {
        let dir = folder("files", "format = 1\n[font]\ntext = [\"no.ttf\", \"big.ttf\", \"text.ttf\"]\n[image]\nlight = \"use.svg\"\ndark = \"wide.png\"\n");
        let put = |name: &str, bytes: &[u8]| assert!(std::fs::write(dir.join(name), bytes).is_ok());
        put("no.ttf", b"not a font");
        assert!(std::fs::File::create(dir.join("big.ttf")).and_then(|f| f.set_len(80 << 20)).is_ok());
        put("use.svg", b"<svg xmlns='http://www.w3.org/2000/svg' width='9' height='9'><g id='a'/><use href='#a'/></svg>");
        // A picture of 60000 by 60000 in a few bytes: refused by its head alone.
        let mut wide = Vec::new();
        {
            let mut e = png::Encoder::new(&mut wide, 60_000, 60_000);
            e.set_color(png::ColorType::Rgba);
            e.set_depth(png::BitDepth::Eight);
            assert!(e.write_header().is_ok());
        }
        put("wide.png", &wide);
        let Ok(worn) = read(&dir) else { return };
        let notes: Vec<String> = worn.notes.iter().filter(|n| n.wrong).map(|n| n.say(Lang::En)).collect();
        for part in [
            "no.ttf cannot be used: it is not a TTF",
            "big.ttf cannot be used: it is too large",
            "text.ttf cannot be used: there is no",
            "use.svg: the SVG has a part",
            "wide.png",
        ] {
            assert!(notes.iter().any(|n| n.contains(part)), "{part}: {notes:?}");
        }
        assert!(worn.look.backdrop.is_none() && worn.fonts.families.values().all(|f| !f.is_empty()));
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn a_picture_never_hides_the_text() {
        let dir = folder("back", "format = 1\n[image]\nlight = \"a.svg\"\ndark = \"a.svg\"\nstrength = [1, 1]\nfit = \"tile\"\n");
        let svg = "<svg xmlns='http://www.w3.org/2000/svg' width='40' height='40'><rect width='20' height='40' fill='#000'/><rect x='20' width='20' height='40' fill='#fff'/></svg>";
        assert!(std::fs::write(dir.join("a.svg"), svg).is_ok());
        let Ok(worn) = read(&dir) else { return };
        assert!(worn.look.backdrop.is_some_and(|b| b.tile && b.strength.iter().all(|s| *s < 0.5)), "{:?}", worn.look.backdrop);
        assert_eq!(worn.notes.iter().filter(|n| n.wrong).count(), 2);
        let _ = std::fs::remove_dir_all(dir);
    }
}
