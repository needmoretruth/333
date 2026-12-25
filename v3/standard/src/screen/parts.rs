//! What a plugin's screen says ([`n333_plugin::parts`]), drawn with the window's
//! own controls, and the drawings of its programs. A program names what it draws;
//! it never holds the window's painter.

use super::pages::{self, Page};
use super::settings::Group;
use super::{Cx, setting};
use crate::link::Order;
use crate::plugins::Ask;
use crate::ui::fonts::strong;
use crate::ui::tokens::Tokens;
use crate::ui::widgets::{self, button, card, divider, field, line, note, para, row, section, segments, switch, wait_bar};
use egui::{
    Align2, Color32, ColorImage, CornerRadius, FontFamily, FontId, Id, Label, Rect, RichText, Sense, Shape, Stroke, TextureHandle, TextureOptions, Ui, pos2,
    vec2,
};
use n333_plugin::manifest::Text;
use n333_plugin::parts::{Part, Press};
use n333_plugin::store::Screen;
use n333_plugin::talk::{Align, Hear, Item};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, PoisonError};

/// The largest piece of plain pixels read: 2048 by 2048.
const PIXELS: u64 = 8 + 2048 * 2048 * 4;

type Drawn = HashMap<PathBuf, Option<TextureHandle>>;

/// The pictures of plugins that were drawn, for one version of their files.
#[derive(Clone, Default)]
struct Pictures(Arc<Mutex<(u64, Drawn)>>);

/// The picture whose plain pixels are in `pixels`, once read.
fn texture(ui: &Ui, cx: &Cx<'_>, pixels: &Path) -> Option<TextureHandle> {
    let all: Pictures = ui.data_mut(|d| d.get_temp_mut_or_default::<Pictures>(Id::unique("plugin-pictures")).clone());
    let mut all = all.0.lock().unwrap_or_else(PoisonError::into_inner);
    if all.0 != cx.snap.plugins.rev {
        *all = (cx.snap.plugins.rev, HashMap::new());
    }
    all.1.entry(pixels.to_path_buf()).or_insert_with(|| read(ui, pixels)).clone()
}

fn read(ui: &Ui, pixels: &Path) -> Option<TextureHandle> {
    if std::fs::metadata(pixels).ok()?.len() > PIXELS {
        return None;
    }
    let bytes = std::fs::read(pixels).ok()?;
    let side = |at: usize| Some(usize::try_from(u32::from_be_bytes(bytes.get(at..at + 4)?.try_into().ok()?)).ok()?.min(2048));
    let (w, h, rgba) = (side(0)?, side(4)?, bytes.get(8..)?);
    if w == 0 || h == 0 || rgba.len() != w * h * 4 {
        return None;
    }
    let image = ColorImage::from_rgba_unmultiplied([w, h], rgba);
    Some(ui.ctx().load_texture(pixels.display().to_string(), image, TextureOptions::LINEAR.with_mipmap_mode(Some(egui::TextureFilter::Linear))))
}

/// Draws the picture whose plain pixels are in `pixels`, `width` wide or as wide
/// as there is room; `alt` says it to who cannot see it.
pub(super) fn picture(ui: &mut Ui, cx: &Cx<'_>, pixels: &Path, alt: &str, width: Option<f32>) {
    let Some(tex) = texture(ui, cx, pixels) else { return };
    let [w, h] = tex.size().map(|n| f32::from(u16::try_from(n).unwrap_or(u16::MAX)));
    let wide = width.unwrap_or(w).clamp(1.0, ui.available_width().max(1.0));
    let (rect, r) = ui.allocate_exact_size(vec2(wide, wide * h / w), Sense::hover());
    r.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Image, true, alt));
    laid(ui, cx, rect, &tex, None);
}

/// The picture filling `rect`, cut at the sides or below where its shape is another.
pub(super) fn cover(ui: &Ui, cx: &Cx<'_>, rect: Rect, pixels: &Path, round: CornerRadius) -> bool {
    let Some(tex) = texture(ui, cx, pixels) else { return false };
    laid(ui, cx, rect, &tex, Some(round));
    true
}

fn laid(ui: &Ui, cx: &Cx<'_>, rect: Rect, tex: &TextureHandle, cover: Option<CornerRadius>) {
    let [w, h] = tex.size().map(|n| f32::from(u16::try_from(n).unwrap_or(u16::MAX)));
    let shape = rect.width() / rect.height();
    let uv = if cover.is_none() {
        Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0))
    } else if w / h > shape {
        let part = shape * h / w;
        Rect::from_min_max(pos2((1.0 - part) / 2.0, 0.0), pos2(1.0 - (1.0 - part) / 2.0, 1.0))
    } else {
        // From its top, where a window begins.
        Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, (w / h) / shape))
    };
    let round = cover.unwrap_or(cx.t.look.knob.radius());
    ui.painter().add(egui::epaint::RectShape::filled(rect, round, Color32::WHITE).with_texture(tex.id(), uv));
    if cover.is_none() {
        ui.painter().rect_stroke(rect, round, Stroke::new(1.0, cx.t.edge), egui::StrokeKind::Inside);
    }
}

/// `text` in the window's language with the facts it names.
fn said(cx: &Cx<'_>, text: &Text) -> String {
    let mut out = String::new();
    let mut rest = text.get(cx.lang.code());
    while let Some((before, from)) = rest.split_once('{') {
        out.push_str(before);
        match from.split_once('}').and_then(|(name, after)| Some((fact(cx, name.trim())?, after))) {
            Some((v, after)) => {
                out.push_str(&v);
                rest = after;
            }
            None => {
                out.push('{');
                rest = from;
            }
        }
    }
    out + rest
}

/// What the app shows of the node under `name`; numbers as a person writes them.
fn fact(cx: &Cx<'_>, name: &str) -> Option<String> {
    if name == "theme" {
        return Some(if cx.t.dark { "dark" } else { "light" }.into());
    }
    let v = cx.snap.plugins.facts.get(name)?;
    let counts = matches!(name, "believers" | "praying" | "taken" | "neighbours" | "encrypted");
    Some(v.parse().ok().filter(|_| counts).map_or_else(|| v.clone(), |n| crate::catalog::count(cx.lang, n)))
}

/// The screens plugins have at `place`, one under the other.
pub(super) fn at(ui: &mut Ui, cx: &mut Cx<'_>, place: &str) {
    let plan = Arc::clone(&cx.snap.plugins.plan);
    for s in plan.screens.iter().filter(|s| s.place == place) {
        if place != "home" {
            section(ui, &cx.t, s.name.get(cx.lang.code()));
        }
        one(ui, cx, s);
    }
}

/// The parts of the screen `s`: what its program shows, else what its file says.
pub(super) fn one(ui: &mut Ui, cx: &mut Cx<'_>, s: &Screen) {
    let own = s.path.rsplit('/').next().unwrap_or_default();
    let live = s.program.as_ref().and_then(|p| cx.programs.parts(p, own));
    let parts: &[Part] = live.as_ref().map_or(&s.parts, |p| p.as_slice());
    if let Some(p) = &s.program
        && let Some(why) = cx.programs.ended(p)
    {
        ended(ui, cx, p, &why);
    }
    let rowed =
        |p: &Part| matches!(p, Part::Value { .. } | Part::Switch { .. } | Part::Choice { .. } | Part::Field { .. } | Part::Progress { .. }) || is_row_button(p);
    ui.push_id(&s.path, |ui| {
        let mut rest = parts.iter().enumerate().peekable();
        while let Some((i, p)) = rest.next() {
            if !rowed(p) {
                alone(ui, cx, s, i, p);
                continue;
            }
            // Rows that follow one another share a card, as everywhere in the window.
            ui.add_space(12.0);
            let t = cx.t;
            card(ui, &t, |ui| {
                in_row(ui, cx, s, i, p);
                while let Some((i, p)) = rest.next_if(|(_, p)| rowed(p)) {
                    divider(ui, &t);
                    in_row(ui, cx, s, i, p);
                }
            });
            ui.add_space(12.0);
        }
    });
}

fn is_row_button(p: &Part) -> bool {
    matches!(p, Part::Button { about, .. } if !about.is_empty())
}

/// A program that ended: why, and the way to start it again.
fn ended(ui: &mut Ui, cx: &mut Cx<'_>, path: &str, why: &str) {
    let (lang, t) = (cx.lang, cx.t);
    widgets::banner(ui, &t, |ui| {
        note(ui, RichText::new(crate::catalog::tr(lang, "plugins.ended")).size(t.look.text).color(t.ink));
        if !why.is_empty() {
            note(ui, RichText::new(why).size(t.look.meta).color(t.dim));
        }
        ui.add_space(8.0);
        if button(ui, &t, crate::catalog::tr(lang, "plugins.again"), false, true).clicked() {
            cx.orders.push(Order::Plugin(Ask::Again(path.to_string())));
        }
    });
    ui.add_space(12.0);
}

/// Tells the program of `s` something.
fn tell(cx: &Cx<'_>, s: &Screen, what: &Hear) {
    if let Some(p) = &s.program {
        cx.programs.tell(p, what);
    }
}

fn press(ui: &Ui, cx: &mut Cx<'_>, s: &Screen, what: &str) {
    match Press::parse(what) {
        Some(Press::Open(door)) => open(ui, cx, door),
        Some(Press::Web(url)) => ui.ctx().open_url(egui::OpenUrl::new_tab(url)),
        Some(Press::Set(n, v)) => cx.orders.push(Order::Plugin(Ask::Choose(n.into(), v.into()))),
        Some(Press::Copy(text)) => ui.ctx().copy_text(text.to_string()),
        Some(Press::Tell(id)) => tell(cx, s, &Hear::Press { id: id.into() }),
        None => {}
    }
}

/// Opens the page of the app a button names.
fn open(ui: &Ui, cx: &Cx<'_>, door: &str) {
    let page = match door {
        "name" => Page::Set(Group::Name),
        "believers" if cx.has("believers") => Page::Believers,
        "connection" => Page::Set(Group::Connection),
        "settings" => Page::Settings,
        "manual" => {
            return if cx.has("manual") {
                super::manual::go(ui.ctx(), None, 0)
            };
        }
        _ => pages::called(door).filter(|p| pages::there(cx, *p)).unwrap_or(Page::Main),
    };
    pages::open(ui, page);
}

/// A part that stands by itself.
fn alone(ui: &mut Ui, cx: &mut Cx<'_>, s: &Screen, i: usize, p: &Part) {
    let t = cx.t;
    match p {
        Part::Title { text } => section(ui, &t, &said(cx, text)),
        Part::Text { text } => {
            ui.add_space(4.0);
            note(ui, RichText::new(said(cx, text)).size(t.look.text).line_height(Some(26.0)).color(t.ink));
            ui.add_space(8.0);
        }
        Part::Note { text } => {
            para(ui, &t, &said(cx, text));
            ui.add_space(8.0);
        }
        Part::Button { label, press: what, main, .. } => {
            ui.add_space(4.0);
            if button(ui, &t, &said(cx, label), *main, true).clicked() {
                press(ui, cx, s, what);
            }
            ui.add_space(8.0);
        }
        Part::Table { head, rows } => table(ui, cx, i, head, rows),
        Part::Picture { file, about, width } => {
            ui.add_space(6.0);
            let alt = said(cx, about);
            picture(ui, cx, &crate::plugins::pixels(&s.dir, file), &alt, Some(width.unwrap_or(f32::INFINITY)));
            ui.add_space(10.0);
        }
        Part::Drawing { id, height } => {
            drawing(ui, cx, s, id, *height);
            ui.add_space(14.0);
        }
        _ => {}
    }
}

/// A part that is a row of a card.
#[allow(clippy::too_many_lines, reason = "one arm for each kind of row")]
fn in_row(ui: &mut Ui, cx: &mut Cx<'_>, s: &Screen, i: usize, p: &Part) {
    let t = cx.t;
    let id = ui.scope_id().with(("part", i));
    let now = |cx: &Cx<'_>, setting: &Option<String>, own: &str| {
        setting.as_ref().and_then(|n| cx.snap.plugins.values.get(n).cloned()).unwrap_or_else(|| own.to_string())
    };
    let change = |cx: &mut Cx<'_>, setting: &Option<String>, own: &Option<String>, value: String| match (setting, own) {
        (Some(n), _) => cx.orders.push(Order::Plugin(Ask::Choose(n.clone(), value))),
        (None, Some(id)) => tell(cx, s, &Hear::Change { id: id.clone(), value }),
        _ => {}
    };
    match p {
        Part::Value { label, value } => {
            let (name, value) = (said(cx, label), said(cx, value));
            row(
                ui,
                t.look.row,
                |ui| drop(line(ui, RichText::new(name).size(t.look.text).color(t.ink))),
                |ui| {
                    line(ui, RichText::new(value).size(t.look.text).color(t.dim));
                },
            );
        }
        Part::Switch { label, about, setting: of, id: own, on } => {
            let on = now(cx, of, if *on { "on" } else { "off" }) == "on";
            let (name, about) = (said(cx, label), said(cx, about));
            if setting(ui, cx, &name, &about, |ui| switch(ui, &t, id, on, true, &name).clicked()) {
                change(cx, of, own, if on { "off" } else { "on" }.into());
            }
        }
        Part::Choice { label, about, setting: of, id: own, value, options } => {
            let now = now(cx, of, value);
            let (name, about) = (said(cx, label), said(cx, about));
            let words: Vec<(usize, String)> = options.iter().enumerate().map(|(n, o)| (n, said(cx, &o.label))).collect();
            let words: Vec<(usize, &str)> = words.iter().map(|(n, w)| (*n, w.as_str())).collect();
            let at = options.iter().position(|o| o.value == now).unwrap_or(usize::MAX);
            if let Some(o) = setting(ui, cx, &name, &about, |ui| segments(ui, &t, id, &words, at)).and_then(|n| options.get(n)) {
                change(cx, of, own, o.value.clone());
            }
        }
        Part::Field { label, id: own, hint, value, lines } => {
            let (name, hint) = (said(cx, label), said(cx, hint));
            // What is written stays until the program itself says something else.
            let (from, mut text): (String, String) =
                ui.data(|d| d.get_temp(id)).filter(|(f, _): &(String, String)| f == value).unwrap_or_else(|| (value.clone(), value.clone()));
            ui.add_space(12.0);
            note(ui, RichText::new(name).size(t.look.text).color(t.ink));
            ui.add_space(8.0);
            let width = ui.available_width();
            let r = field(ui, &t, &mut text, &hint, width, usize::from(*lines).clamp(1, 20));
            ui.add_space(14.0);
            if r.lost_focus() && text != from {
                tell(cx, s, &Hear::Change { id: own.clone(), value: text.clone() });
            }
            ui.data_mut(|d| d.insert_temp(id, (from, text)));
        }
        Part::Button { label, about, button: on_it, press: what, main } => {
            let (name, about) = (said(cx, label), said(cx, about));
            let words = match Press::parse(what) {
                _ if !on_it.is_empty() => said(cx, on_it),
                Some(Press::Open(_) | Press::Web(_)) => crate::catalog::tr(cx.lang, "plugins.open").to_string(),
                _ => name.clone(),
            };
            if setting(ui, cx, &name, &about, |ui| button(ui, &t, &words, *main, true).clicked()) {
                press(ui, cx, s, what);
            }
        }
        Part::Progress { label, value } => {
            ui.add_space(14.0);
            if !label.is_empty() {
                note(ui, RichText::new(said(cx, label)).size(t.look.text).color(t.ink));
                ui.add_space(10.0);
            }
            wait_bar(ui, &t, if value.is_finite() { value.clamp(0.0, 1.0) } else { 0.0 });
            ui.add_space(16.0);
        }
        _ => {}
    }
}

/// Rows of columns, as wide as their words, that scroll sideways where they must.
fn table(ui: &mut Ui, cx: &Cx<'_>, i: usize, head: &[Text], rows: &[Vec<Text>]) {
    let t = cx.t;
    let gap = 28.0;
    let columns = rows.first().map_or(head.len(), Vec::len).max(1);
    ui.add_space(6.0);
    card(ui, &t, |ui| {
        ui.add_space(12.0);
        // Equal columns across the card while every word fits in its own.
        let equal = (ui.available_width() + gap) / f32::from(u16::try_from(columns).unwrap_or(u16::MAX)) - gap;
        let wide = |c: &Text| ui.painter().layout_no_wrap(said(cx, c), FontId::new(t.look.label, FontFamily::Proportional), t.ink).size().x;
        let least = if head.iter().chain(rows.iter().flatten()).all(|c| wide(c) <= equal) { equal } else { 0.0 };
        egui::ScrollArea::horizontal().id_salt(("table", i)).show(ui, |ui| {
            egui::Grid::new(("grid", i)).num_columns(columns).min_col_width(least).spacing(vec2(gap, 12.0)).show(ui, |ui| {
                for h in head {
                    ui.add(Label::new(RichText::new(said(cx, h)).family(strong()).size(t.look.meta).color(t.dim)).extend());
                }
                if !head.is_empty() {
                    ui.end_row();
                }
                for r in rows {
                    for c in r {
                        ui.add(Label::new(RichText::new(said(cx, c)).size(t.look.label).color(t.ink)).extend());
                    }
                    ui.end_row();
                }
            });
        });
        ui.add_space(12.0);
    });
    ui.add_space(12.0);
}

/// A colour a drawing names: one of the window's, or `#rrggbb` and `#rrggbbaa`.
fn colour(t: &Tokens, word: &str) -> Color32 {
    match word {
        "ground" => t.ground,
        "surface" => t.surface,
        "raised" => t.raised,
        "edge" => t.edge,
        "ink" => t.ink,
        "dim" => t.dim,
        "faint" => t.faint,
        "accent" => t.seal,
        "on-accent" => t.on_seal,
        "good" => t.dot_good,
        "wait" => t.dot_wait,
        "bad" => t.dot_bad,
        hex => Color32::from_hex(hex).unwrap_or(t.ink),
    }
}

/// A filled box, `round` at its corners, or with those of the look's cards.
fn boxed(p: &egui::Painter, t: &crate::ui::tokens::Tokens, rect: Rect, ink: egui::Color32, round: Option<f32>) {
    match round {
        Some(r) => drop(p.rect_filled(rect, sane(r), ink)),
        None => t.look.card.fill(p, rect, ink),
    }
}

/// A place its program draws in: told its size, and which part of it was pressed.
fn drawing(ui: &mut Ui, cx: &Cx<'_>, s: &Screen, id: &str, height: f32) {
    let (rect, r) = ui.allocate_exact_size(vec2(ui.available_width(), height.clamp(1.0, 4000.0)), Sense::hover());
    let told = r.id.with("size");
    let size = (rect.width().round(), rect.height().round(), s.program.as_ref().is_some_and(|p| cx.programs.drawing(p, id).is_some()));
    // Told anew while nothing is drawn yet: the program may have started since.
    if ui.data(|d| d.get_temp::<(f32, f32, bool)>(told)) != Some(size) {
        ui.data_mut(|d| d.insert_temp(told, size));
        tell(cx, s, &Hear::Size { id: id.into(), width: size.0, height: size.1 });
    }
    let Some(items) = s.program.as_ref().and_then(|p| cx.programs.drawing(p, id)) else { return };
    let p = ui.painter().with_clip_rect(rect.intersect(ui.clip_rect()));
    let place = |x: f32, y: f32| rect.min + vec2(sane(x), sane(y));
    for (n, item) in items.iter().enumerate() {
        match item {
            Item::Box { x, y, w, h, colour: c, round } => {
                boxed(&p, &cx.t, Rect::from_min_size(place(*x, *y), vec2(sane(*w), sane(*h))), colour(&cx.t, c), *round);
            }
            Item::Circle { x, y, r, colour: c } => drop(p.circle_filled(place(*x, *y), sane(*r).max(0.0), colour(&cx.t, c))),
            Item::Line { points, width, colour: c } => {
                p.add(Shape::line(points.iter().map(|[x, y]| place(*x, *y)).collect(), Stroke::new(sane(*width).max(0.0), colour(&cx.t, c))));
            }
            Item::Shape { points, colour: c } => {
                p.add(Shape::convex_polygon(points.iter().map(|[x, y]| place(*x, *y)).collect(), colour(&cx.t, c), Stroke::NONE));
            }
            Item::Words { x, y, text, size, colour: c, align, bold } => {
                let to = match align {
                    Align::Left => Align2::LEFT_TOP,
                    Align::Middle => Align2::CENTER_TOP,
                    Align::Right => Align2::RIGHT_TOP,
                };
                let font = FontId::new(sane(*size).clamp(4.0, 200.0), if *bold { strong() } else { FontFamily::Proportional });
                p.text(place(*x, *y), to, text, font, colour(&cx.t, c));
            }
            Item::Picture { x, y, w, h, file } => {
                if let Some(tex) = texture(ui, cx, &crate::plugins::pixels(&s.dir, file)).filter(|_| n333_plugin::manifest::is_inside(file)) {
                    let to = Rect::from_min_size(place(*x, *y), vec2(sane(*w), sane(*h)));
                    p.image(tex.id(), to, Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)), Color32::WHITE);
                }
            }
            Item::Press { x, y, w, h, id: what, about } => {
                let at = Rect::from_min_size(place(*x, *y), vec2(sane(*w), sane(*h))).intersect(rect);
                let r = ui.interact(at, r.id.with(("press", n)), Sense::click()).on_hover_cursor(egui::CursorIcon::PointingHand);
                r.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, about));
                if r.clicked() {
                    tell(cx, s, &Hear::Press { id: what.clone() });
                }
            }
        }
    }
}

/// A number a program said, kept to one that can be drawn.
fn sane(x: f32) -> f32 {
    if x.is_finite() { x.clamp(-100_000.0, 100_000.0) } else { 0.0 }
}
