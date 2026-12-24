//! The files of a look: fonts and pictures, each looked at before the toolkit is
//! given it. A font that would stop the window, one that draws nothing, a picture
//! larger than any window: none is used, and why is told.

use super::Palette;
use super::check::{contrast, light};
use crate::ui::fonts;
use egui::epaint::text::VariationCoords;
use egui::{Color32, ColorImage, FontData, FontDefinitions, Vec2, vec2};
use resvg::{tiny_skia, usvg};
use skrifa::instance::{LocationRef, Size};
use skrifa::metrics::GlyphMetrics;
use skrifa::outline::{DrawSettings, HintingInstance, OutlinePen, Target};
use skrifa::{FontRef, MetadataProvider};
use std::path::{Component, Path};
use std::sync::{Arc, Mutex, PoisonError};

/// The most one font may hold (one for all of Chinese, Japanese and Korean does), and all together.
const FONT: u64 = 24 * 1024 * 1024;
const FONTS: usize = 48 * 1024 * 1024;
/// The most a picture may hold, as SVG and as PNG, and its longest side in pixels.
const SVG: u64 = 256 * 1024;
const PNG: u64 = 8 * 1024 * 1024;
const SIDE: u32 = 2560;

/// An outline: points from the top left, `false` for the control point of a curve, and its size.
pub(super) type Outline = (Vec<(f32, f32, bool)>, Vec2);

/// Why a file cannot be used; written as the key of the catalogue that says it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Bad {
    Outside,
    Missing,
    Large,
    Font,
    Blank,
    Metrics,
    Total,
    Three,
    Picture,
    Inside,
}

impl core::fmt::Display for Bad {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        f.write_str(match self {
            Self::Outside => "looks.bad.outside",
            Self::Missing => "looks.bad.missing",
            Self::Large => "looks.bad.large",
            Self::Font => "looks.bad.font",
            Self::Blank => "looks.bad.blank",
            Self::Metrics => "looks.bad.metrics",
            Self::Total => "looks.bad.total",
            Self::Three => "looks.bad.three",
            Self::Picture => "looks.bad.picture",
            Self::Inside => "looks.bad.inside",
        })
    }
}

/// The bytes of `name` in `dir`, up to `most`.
pub(super) fn read(dir: Option<&Path>, name: &str, most: u64) -> Result<Vec<u8>, Bad> {
    use std::io::Read;
    let within = |p: &Path| p.components().all(|c| matches!(c, Component::Normal(_))) && p.components().count() > 0;
    let path = Path::new(name);
    if !within(path) || name.contains('\\') || name.contains(':') {
        return Err(Bad::Outside);
    }
    let dir = dir.ok_or(Bad::Missing)?;
    let (dir, file) = (dir.canonicalize().map_err(|_| Bad::Missing)?, dir.join(path).canonicalize().map_err(|_| Bad::Missing)?);
    // A link may lead out of the folder.
    if !file.starts_with(&dir) {
        return Err(Bad::Outside);
    }
    let meta = file.metadata().map_err(|_| Bad::Missing)?;
    if !meta.is_file() {
        return Err(Bad::Missing);
    }
    if meta.len() > most {
        return Err(Bad::Large);
    }
    let mut out = Vec::new();
    std::fs::File::open(&file).and_then(|f| f.take(most + 1).read_to_end(&mut out)).map_err(|_| Bad::Missing)?;
    if out.len() as u64 > most { Err(Bad::Large) } else { Ok(out) }
}

/// A font a look names.
#[derive(Clone, Debug)]
pub(super) struct Font {
    /// The file in its folder, or `app:` and the name of one the app carries.
    pub(super) file: String,
    /// The weight of a variable font.
    pub(super) weight: Option<f32>,
    /// How far its letters are moved down, for their size.
    pub(super) shift: f32,
}

/// The bytes of `font`, looked through.
pub(super) fn font(dir: Option<&Path>, font: &Font) -> Result<Vec<u8>, Bad> {
    if let Some(own) = font.file.strip_prefix("app:") {
        return fonts::carried(own).and_then(|names| fonts::bytes(names.first()?)).map(<[u8]>::to_vec).ok_or(Bad::Missing);
    }
    let bytes = read(dir, &font.file, FONT)?;
    sound(&bytes)?;
    Ok(bytes)
}

/// Measures what a font draws.
#[derive(Default)]
struct Extent {
    low: f32,
    high: f32,
    drawn: bool,
}

impl Extent {
    fn at(&mut self, y: f32) {
        (self.low, self.high) = if self.drawn { (self.low.min(y), self.high.max(y)) } else { (y, y) };
        self.drawn = true;
    }
}

impl OutlinePen for Extent {
    fn move_to(&mut self, _: f32, y: f32) {
        self.at(y);
    }
    fn line_to(&mut self, _: f32, y: f32) {
        self.at(y);
    }
    fn quad_to(&mut self, _: f32, _: f32, _: f32, y: f32) {
        self.at(y);
    }
    fn curve_to(&mut self, _: f32, _: f32, _: f32, _: f32, _: f32, y: f32) {
        self.at(y);
    }
    fn close(&mut self) {}
}

/// Letters every font is asked for: those it says it has it must draw.
const ASKED: &str = "AaBbEeGgIiMmNnOoRrSsTt0123456789.,한글의빛";

/// Whether the toolkit can take the font, and what it draws can be read.
fn sound(bytes: &[u8]) -> Result<(), Bad> {
    let font = FontRef::new(bytes).map_err(|_| Bad::Font)?;
    let (size, at) = (Size::new(1.0), LocationRef::default());
    let m = font.metrics(size, at);
    if m.units_per_em < 16 || !(0.6..=2.6).contains(&(m.ascent - m.descent)) || !(-0.2..=1.0).contains(&m.leading) {
        return Err(Bad::Metrics);
    }
    let (map, outlines) = (font.charmap(), font.outline_glyphs());
    let widths = GlyphMetrics::new(&font, size, at);
    let mut has = 0;
    for c in ASKED.chars() {
        let Some(id) = map.map(c) else { continue };
        let mut seen = Extent::default();
        let drawn = outlines.get(id).is_some_and(|g| g.draw(DrawSettings::unhinted(size, at), &mut seen).is_ok());
        if !drawn || !seen.drawn {
            return Err(Bad::Blank);
        }
        let (tall, wide) = (seen.high - seen.low, widths.advance_width(id).unwrap_or(0.0));
        let mark = matches!(c, '.' | ',');
        if !(if mark { 0.01 } else { 0.25 }..=1.5).contains(&tall) || !(0.05..=2.0).contains(&wide) {
            return Err(Bad::Metrics);
        }
        has += 1;
    }
    if has == 0 { Err(Bad::Blank) } else { Ok(()) }
}

/// Where an outline goes through, line by line.
#[derive(Default)]
struct Course {
    all: Vec<Vec<(f32, f32)>>,
}

impl Course {
    fn on(&mut self, x: f32, y: f32) {
        if let Some(line) = self.all.last_mut() {
            line.push((x, y));
        }
    }

    /// Whether a stroke across, about a pixel thick in `whole`, is all but gone here.
    fn lost_a_stroke(&self, whole: &Self) -> bool {
        self.all.iter().zip(&whole.all).any(|(now, then)| {
            let points = || now.iter().zip(then);
            points().enumerate().any(|(i, (p, a))| {
                points().skip(i + 1).any(|(q, b)| {
                    let thick = (a.1 - b.1).abs();
                    (a.0 - b.0).abs() < 0.3 && thick > 0.45 && (p.1 - q.1).abs() < thick * 0.3
                })
            })
        })
    }
}

impl OutlinePen for Course {
    fn move_to(&mut self, x: f32, y: f32) {
        self.all.push(vec![(x, y)]);
    }
    fn line_to(&mut self, x: f32, y: f32) {
        self.on(x, y);
    }
    fn quad_to(&mut self, _: f32, _: f32, x: f32, y: f32) {
        self.on(x, y);
    }
    fn curve_to(&mut self, _: f32, _: f32, _: f32, _: f32, x: f32, y: f32) {
        self.on(x, y);
    }
    fn close(&mut self) {}
}

/// Whether the font's own instructions for small sizes leave its letters whole. Those of
/// some fonts press a thin stroke flat, and 두 reads as 누: then they are not followed.
fn fitted_well(bytes: &[u8]) -> bool {
    let Ok(font) = FontRef::new(bytes) else { return false };
    let (map, outlines) = (font.charmap(), font.outline_glyphs());
    [13.0, 14.0, 15.0, 16.0, 18.0, 20.0].into_iter().all(|px| {
        let (size, at) = (Size::new(px), LocationRef::default());
        let Ok(fit) = HintingInstance::new(&outlines, size, at, Target::default()) else { return true };
        "aegtxHE038두모를한부도은기의".chars().filter_map(|c| outlines.get(map.map(c)?)).all(|g| {
            let (mut whole, mut fitted) = (Course::default(), Course::default());
            let drawn = g.draw(DrawSettings::unhinted(size, at), &mut whole).is_ok() && g.draw(DrawSettings::hinted(&fit, false), &mut fitted).is_ok();
            drawn && !fitted.lost_a_stroke(&whole)
        })
    })
}

/// How far below the middle of its row a font sets its letters, for their size.
fn below_middle(bytes: &[u8]) -> Option<f32> {
    let m = FontRef::new(bytes).ok()?.metrics(Size::new(1.0), LocationRef::default());
    Some(m.ascent - (m.ascent - m.descent + m.leading) / 2.0)
}

/// The bytes for as long as the app runs, once for each file: the toolkit keeps a font
/// for every line its letters are set on, and need not keep its bytes as often.
fn lasting(bytes: Vec<u8>) -> &'static [u8] {
    static KEPT: Mutex<Vec<&'static [u8]>> = Mutex::new(Vec::new());
    let mut kept = KEPT.lock().unwrap_or_else(PoisonError::into_inner);
    if let Some(same) = kept.iter().find(|k| **k == bytes.as_slice()) {
        return same;
    }
    let new: &'static [u8] = Box::leak(bytes.into_boxed_slice());
    kept.push(new);
    new
}

/// The fonts of a look being put together.
pub(super) struct Set<'a> {
    dir: Option<&'a Path>,
    fonts: FontDefinitions,
    total: usize,
}

impl<'a> Set<'a> {
    pub(super) fn new(dir: Option<&'a Path>) -> Self {
        Self { dir, fonts: FontDefinitions::empty(), total: 0 }
    }

    /// Adds a font of the look; the name its families call it by.
    pub(super) fn add(&mut self, f: &Font) -> Result<String, Bad> {
        if let Some(own) = f.file.strip_prefix("app:") {
            return fonts::carried(own).and_then(<[_]>::first).map(|n| (*n).to_string()).ok_or(Bad::Missing);
        }
        let name = format!("look:{}:{}:{}", f.file, f.weight.unwrap_or(0.0), f.shift);
        if self.fonts.font_data.contains_key(&name) {
            return Ok(name);
        }
        let bytes = font(self.dir, f)?;
        self.total += bytes.len();
        if self.total > FONTS {
            return Err(Bad::Total);
        }
        let bytes = lasting(bytes);
        let mut data = FontData::from_static(bytes);
        data.tweak.y_offset_factor = f.shift;
        data.tweak.hinting = (!fitted_well(bytes)).then_some(false);
        if let Some(w) = f.weight {
            data.tweak.coords = VariationCoords::new([(b"wght", w)]);
        }
        self.fonts.font_data.insert(name.clone(), Arc::new(data));
        Ok(name)
    }

    /// `names` with the letters of all of them on the line of the first. The toolkit sets
    /// each font in the middle of the row, where a line of two fonts jumps up and down.
    pub(super) fn on_one_line(&mut self, names: Vec<String>) -> Vec<String> {
        let Some(line) = names.first().and_then(|n| self.below_middle(n)) else { return names };
        let first_own = names.first().is_some_and(|n| !n.starts_with("look:"));
        let mut out = Vec::new();
        for name in names {
            let off = self.below_middle(&name).map_or(0.0, |at| line - at);
            // The app's own fonts are together as they are drawn without a look.
            if off.abs() < 0.004 || first_own && !name.starts_with("look:") {
                out.push(name);
                continue;
            }
            let moved = format!("{name}:{off:.3}");
            if !self.fonts.font_data.contains_key(&moved) {
                let data = self.fonts.font_data.get(&name).map(|d| (**d).clone());
                let Some(mut data) = data.or_else(|| fonts::bytes(&name).map(FontData::from_static)) else { continue };
                data.tweak.y_offset_factor += off;
                self.fonts.font_data.insert(moved.clone(), Arc::new(data));
            }
            out.push(moved);
        }
        out
    }

    fn below_middle(&self, name: &str) -> Option<f32> {
        self.fonts.font_data.get(name).map_or_else(|| fonts::bytes(name).and_then(below_middle), |d| below_middle((*d.font).as_ref()))
    }

    /// The fonts with these `families`, in the order of [`fonts::FAMILIES`].
    pub(super) fn done(self, families: Vec<Vec<String>>) -> FontDefinitions {
        fonts::with(self.fonts, families)
    }
}

/// Takes an outline as the points of the format.
#[derive(Default)]
struct Lines {
    all: Vec<Vec<(f32, f32, bool)>>,
}

impl Lines {
    fn put(&mut self, x: f32, y: f32, on: bool) {
        if let Some(line) = self.all.last_mut() {
            line.push((x, y, on));
        }
    }

    fn curve(&mut self, [a, b, c]: [(f32, f32); 3]) {
        let Some((x, y, _)) = self.all.last().and_then(|l| l.last()).copied() else { return };
        for n in 1..=8_u8 {
            let t = f32::from(n) / 8.0;
            let s = 1.0 - t;
            let at = |p: f32, q: f32, r: f32, e: f32| s * s * s * p + 3.0 * s * s * t * q + 3.0 * s * t * t * r + t * t * t * e;
            self.put(at(x, a.0, b.0, c.0), at(y, a.1, b.1, c.1), true);
        }
    }

    /// The largest of the closed lines from its top left, if 111 places have room in it.
    fn three(self) -> Option<Outline> {
        let area = |l: &[(f32, f32, bool)]| {
            let on: Vec<(f32, f32)> = l.iter().map(|p| (p.0, p.1)).collect();
            on.iter().zip(on.iter().cycle().skip(1)).map(|(a, b)| a.0 * b.1 - b.0 * a.1).sum::<f32>().abs() / 2.0
        };
        let mut line = self.all.into_iter().max_by(|a, b| area(a).total_cmp(&area(b)))?;
        if line.len() > 1 && line.first().zip(line.last()).is_some_and(|(a, b)| (a.0 - b.0).abs() + (a.1 - b.1).abs() < 1e-3 && b.2) {
            line.pop();
        }
        let span = |of: fn(&(f32, f32, bool)) -> f32| line.iter().map(of).fold((f32::MAX, f32::MIN), |(l, h), v| (l.min(v), h.max(v)));
        let ((left, right), (top, bottom)) = (span(|p| p.0), span(|p| p.1));
        let size = vec2(right - left, bottom - top);
        let good = (3..=600).contains(&line.len()) && size.is_finite() && (0.3..=1.4).contains(&(size.x / size.y)) && area(&line) >= 0.16 * size.x * size.y;
        // A point halfway between two control points says nothing the two do not, and
        // the places are spread by the points there are.
        let at = |i: usize| line.get(i % line.len()).copied().unwrap_or_default();
        let told = |i: usize| {
            let (a, b, c) = (at(i + line.len() - 1), at(i), at(i + 1));
            b.2 && !a.2 && !c.2 && (a.0 + c.0 - 2.0 * b.0).abs() < 1e-3 && (a.1 + c.1 - 2.0 * b.1).abs() < 1e-3
        };
        good.then(|| ((0..line.len()).filter(|i| !told(*i)).map(at).map(|(x, y, on)| (x - left, y - top, on)).collect(), size))
    }
}

impl OutlinePen for Lines {
    fn move_to(&mut self, x: f32, y: f32) {
        self.all.push(vec![(x, -y, true)]);
    }
    fn line_to(&mut self, x: f32, y: f32) {
        self.put(x, -y, true);
    }
    fn quad_to(&mut self, cx: f32, cy: f32, x: f32, y: f32) {
        self.put(cx, -cy, false);
        self.put(x, -y, true);
    }
    fn curve_to(&mut self, ax: f32, ay: f32, bx: f32, by: f32, x: f32, y: f32) {
        self.curve([(ax, -ay), (bx, -by), (x, -y)]);
    }
    fn close(&mut self) {}
}

/// The 3 of a font.
pub(super) fn three_of(bytes: &[u8], f: &Font) -> Result<Outline, Bad> {
    let font = FontRef::new(bytes).map_err(|_| Bad::Font)?;
    let id = font.charmap().map('3').ok_or(Bad::Three)?;
    let at = font.axes().location(f.weight.map(|w| ("wght", w)));
    let mut lines = Lines::default();
    let glyph = font.outline_glyphs().get(id).ok_or(Bad::Three)?;
    glyph.draw(DrawSettings::unhinted(Size::new(1000.0), &at), &mut lines).map_err(|_| Bad::Three)?;
    lines.three().ok_or(Bad::Three)
}

/// The closed line an SVG path draws.
pub(super) fn outline_of(path: &str) -> Option<Outline> {
    if !path.chars().all(|c| c.is_ascii_alphanumeric() || " ,.-+\n\t".contains(c)) {
        return None;
    }
    let svg = format!("<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"10\" height=\"10\"><path d=\"{path}\"/></svg>");
    let tree = usvg::Tree::from_str(&svg, &usvg::Options::default()).ok()?;
    let usvg::Node::Path(p) = tree.root().children().first()? else { return None };
    let mut lines = Lines::default();
    for s in p.data().segments() {
        use tiny_skia::PathSegment::{Close, CubicTo, LineTo, MoveTo, QuadTo};
        match s {
            MoveTo(p) => lines.all.push(vec![(p.x, p.y, true)]),
            LineTo(p) => lines.put(p.x, p.y, true),
            QuadTo(c, p) => {
                lines.put(c.x, c.y, false);
                lines.put(p.x, p.y, true);
            }
            CubicTo(a, b, p) => lines.curve([(a.x, a.y), (b.x, b.y), (p.x, p.y)]),
            Close => {}
        }
    }
    lines.three()
}

/// The parts of an SVG that can make a small file a long work, or bring in another.
const KEPT_OUT: [&str; 11] = ["<use", "<filter", "<image", "<mask", "<pattern", "<style", "<script", "<text", "<foreignobject", "<!doctype", "<!entity"];

/// The picture `name`, its longest side no longer than a window's.
pub(super) fn picture(dir: Option<&Path>, name: &str) -> Result<ColorImage, Bad> {
    let end = name.rsplit_once('.').map(|(_, e)| e.to_ascii_lowercase());
    match end.as_deref() {
        Some("svg") => svg(&read(dir, name, SVG)?),
        Some("png") => png(&read(dir, name, PNG)?),
        _ => Err(Bad::Picture),
    }
}

fn svg(bytes: &[u8]) -> Result<ColorImage, Bad> {
    let text = std::str::from_utf8(bytes).map_err(|_| Bad::Picture)?;
    let low = text.to_ascii_lowercase();
    if KEPT_OUT.iter().any(|k| low.contains(k)) || low.matches('<').count() > 6000 {
        return Err(Bad::Inside);
    }
    let tree = usvg::Tree::from_str(text, &usvg::Options::default()).map_err(|_| Bad::Picture)?;
    let size = tree.size();
    // A tile is drawn at its own size, anything for a window at a window's.
    let (long, short) = (size.width().max(size.height()), size.width().min(size.height()));
    if short < 1.0 || long / short > 20.0 {
        return Err(Bad::Picture);
    }
    let k = if long <= 640.0 { 2.0 } else { 1920.0 / long };
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss, reason = "at most the pixels of a window")]
    let (w, h) = ((size.width() * k).round().max(1.0) as u32, (size.height() * k).round().max(1.0) as u32);
    let mut map = tiny_skia::Pixmap::new(w, h).ok_or(Bad::Picture)?;
    resvg::render(&tree, tiny_skia::Transform::from_scale(k, k), &mut map.as_mut());
    Ok(ColorImage::from_rgba_premultiplied([w as usize, h as usize], map.data()).with_source_size(vec2(size.width(), size.height())))
}

fn png(bytes: &[u8]) -> Result<ColorImage, Bad> {
    let mut decoder = png::Decoder::new_with_limits(std::io::Cursor::new(bytes), png::Limits { bytes: 64 * 1024 * 1024 });
    decoder.set_transformations(png::Transformations::normalize_to_color8() | png::Transformations::ALPHA);
    let mut reader = decoder.read_info().map_err(|_| Bad::Picture)?;
    let (w, h) = (reader.info().width, reader.info().height);
    if w.max(h) > SIDE {
        return Err(Bad::Large);
    }
    let mut out = vec![0; reader.output_buffer_size().ok_or(Bad::Large)?];
    let frame = reader.next_frame(&mut out).map_err(|_| Bad::Picture)?;
    let out = out.get(..frame.buffer_size()).unwrap_or(&[]);
    let size = [w as usize, h as usize];
    match frame.color_type {
        png::ColorType::Rgba => Ok(ColorImage::from_rgba_unmultiplied(size, out)),
        png::ColorType::GrayscaleAlpha => {
            let wide: Vec<u8> = out.chunks_exact(2).flat_map(|c| if let [v, a] = c { [*v, *v, *v, *a] } else { [0; 4] }).collect();
            Ok(ColorImage::from_rgba_unmultiplied(size, &wide))
        }
        _ => Err(Bad::Picture),
    }
}

/// The strength up to `wanted` at which words are still read on `image` over the
/// page of `theme`, and the darkest and the lightest the page gets then.
pub(super) fn quiet(image: &ColorImage, theme: &Palette, wanted: f32) -> (f32, Vec<Color32>) {
    let of = |name: &str| theme.colours.iter().find(|(n, _)| *n == name).map_or(Color32::GRAY, |(_, c)| *c);
    let page = of("page");
    let inks = [of("text"), of("text-soft"), of("text-faint"), of("accent-text")];
    // Every so many pixels, the darkest and the lightest of them.
    let every = (image.pixels.len() / 40_000).max(1);
    let seen = |strength: f32| {
        let over = image.pixels.iter().step_by(every).map(|c| page.blend(c.gamma_multiply(strength)));
        let (mut dark, mut bright) = (page, page);
        for c in over {
            if light(c) < light(dark) {
                dark = c;
            }
            if light(c) > light(bright) {
                bright = c;
            }
        }
        vec![dark, bright]
    };
    let fine = |grounds: &[Color32]| inks.iter().all(|i| contrast(*i, page) < 4.5 || grounds.iter().all(|g| contrast(*i, *g) >= 4.5));
    let mut strength = wanted;
    for _ in 0..12 {
        let grounds = seen(strength);
        if fine(&grounds) {
            return (strength, grounds);
        }
        strength *= 0.75;
    }
    (0.0, vec![page])
}
