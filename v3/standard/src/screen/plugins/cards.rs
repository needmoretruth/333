//! The plugins as cards: a picture of what one makes of 333, what it says of itself and
//! its switch. Pressed anywhere else, a card opens the page of its plugin.

use super::super::pages::{self, Page};
use super::super::{Cx, parts};
use super::one::{ended, switch_to};
use crate::catalog::{say, tr};
use crate::plugins::pixels;
use crate::ui::fonts::strong;
use crate::ui::logo;
use crate::ui::widgets::{focus_ring, switch};
use egui::{Color32, CornerRadius, FontFamily, FontId, Galley, Id, Rect, Sense, Stroke, StrokeKind, Ui, UiBuilder, pos2, vec2};
use n333_plugin::store::{Shown, Store};
use std::path::PathBuf;
use std::sync::Arc;

/// The shape of a plugin's picture: a window's.
pub(super) const SHAPE: f32 = 0.5;
/// The room inside a card, and between two of them.
const IN: f32 = 18.0;
const BETWEEN: f32 = 16.0;
/// How tall the line of the name and the switch is.
const HEAD: f32 = 32.0;

/// Where its picture in the window's language lies, when it has one.
pub(super) fn drawn(cx: &Cx<'_>, p: &Shown) -> Option<PathBuf> {
    let name = p.opened.as_ref().ok()?.manifest.picture.get(cx.lang.code());
    (!name.is_empty()).then(|| pixels(&Store::of(cx.home).open(&p.entry.id), name))
}

/// What a plugin is called and what it says of itself, or why it cannot be read.
pub(super) fn words(cx: &Cx<'_>, p: &Shown) -> (String, String) {
    match &p.opened {
        Ok(o) => (o.manifest.name.get(cx.lang.code()).to_string(), o.manifest.about.get(cx.lang.code()).to_string()),
        Err(e) => (p.entry.id.clone(), say(cx.lang, "plugins.bad.gone", &[&e.0])),
    }
}

/// The texts of one card, set.
struct Set {
    name: Arc<Galley>,
    about: Arc<Galley>,
    foot: Option<Arc<Galley>>,
}

impl Set {
    fn of(ui: &Ui, cx: &Cx<'_>, p: &Shown, wide: f32) -> Self {
        let t = cx.t;
        let (name, about) = words(cx, p);
        let foot = if ended(cx, p).is_some() {
            Some((tr(cx.lang, "plugins.ended").to_string(), t.quiet))
        } else {
            cx.snap.plugins.newer(p).map(|n| (say(cx.lang, "plugins.version.new", &[&n.version]), t.seal_ink))
        };
        let set =
            |text: String, size: f32, family: FontFamily, ink: Color32, wide: f32| ui.painter().layout(text, FontId::new(size, family), ink, wide.max(60.0));
        Self {
            name: set(name, t.look.section, strong(), t.ink, wide - 80.0),
            about: set(about, t.look.label, FontFamily::Proportional, t.dim, wide),
            foot: foot.map(|(text, ink)| set(text, t.look.label, strong(), ink, wide)),
        }
    }

    fn head(&self) -> f32 {
        self.name.size().y.max(HEAD)
    }

    fn tall(&self) -> f32 {
        2.0 * IN + self.head() + 8.0 + self.about.size().y + self.foot.as_ref().map_or(0.0, |g| 10.0 + g.size().y)
    }
}

/// The cards of `all`: beside each other in a wide window; over each other, the picture
/// beside its words, in a common one; and as tall cards in a narrow one.
pub(super) fn show(ui: &mut Ui, cx: &mut Cx<'_>, all: &[&Shown]) {
    let whole = ui.available_width();
    let columns = if whole >= 900.0 { 3 } else { 1 };
    let beside = columns == 1 && whole >= 560.0;
    #[expect(clippy::cast_precision_loss, reason = "a few columns")]
    let wide = ((whole - BETWEEN * (columns - 1) as f32) / columns as f32).floor();
    let picture = if beside { (wide * 0.44).floor() } else { wide };
    for (line, few) in all.chunks(columns).enumerate() {
        if line > 0 {
            ui.add_space(BETWEEN);
        }
        let room = if beside { wide - picture } else { wide } - 2.0 * IN;
        let sets: Vec<Set> = few.iter().map(|p| Set::of(ui, cx, p, room)).collect();
        let words = sets.iter().map(Set::tall).fold(0.0, f32::max);
        let tall = if beside { words.max(picture * SHAPE) } else { picture * SHAPE + words };
        let (row, _) = ui.allocate_exact_size(vec2(whole, tall), Sense::hover());
        let mut left = row.left();
        for (p, set) in few.iter().zip(sets) {
            let rect = Rect::from_min_size(pos2(left, row.top()), vec2(wide, tall));
            left += wide + BETWEEN;
            let shown = if beside { vec2(picture, tall) } else { vec2(wide, picture * SHAPE) };
            one(ui, cx, p, &set, (rect, Rect::from_min_size(rect.min, shown), beside));
        }
    }
}

fn one(ui: &mut Ui, cx: &mut Cx<'_>, p: &Shown, set: &Set, (rect, shown, beside): (Rect, Rect, bool)) {
    let t = cx.t;
    let r = ui.interact(rect, Id::unique(("plugin-card", &p.entry.id)), Sense::click()).on_hover_cursor(egui::CursorIcon::PointingHand);
    let corner = t.look.card;
    corner.fill(ui.painter(), rect, if r.hovered() { t.raised } else { t.surface });
    let round = corner.radius();
    let round = if beside { CornerRadius { ne: 0, se: 0, ..round } } else { CornerRadius { sw: 0, se: 0, ..round } };
    let inner = shown.shrink(1.0);
    if !drawn(cx, p).is_some_and(|px| parts::cover(ui, cx, inner, &px, round)) {
        ui.painter().rect_filled(inner, round, t.raised_strong);
        let at = Rect::from_center_size(inner.center(), vec2(40.0, 40.0));
        logo::icon(&mut ui.new_child(UiBuilder::new().max_rect(at)), "layout-grid", 40.0, t.faint);
    }
    corner.line(ui.painter(), rect, Stroke::new(t.look.line, if r.hovered() { t.edge_strong } else { t.edge }), StrokeKind::Inside);
    let from = if beside { pos2(shown.right() + IN, rect.center().y - set.tall() / 2.0 + IN) } else { pos2(rect.left() + IN, shown.bottom() + IN) };
    let middle = from.y + set.head() / 2.0;
    ui.painter().galley(pos2(from.x, middle - set.name.size().y / 2.0), set.name.clone(), t.ink);
    let under = from.y + set.head() + 8.0;
    ui.painter().galley(pos2(from.x, under), set.about.clone(), t.dim);
    if let Some(g) = &set.foot {
        ui.painter().galley(pos2(from.x, under + set.about.size().y + 10.0), g.clone(), t.dim);
    }
    focus_ring(ui, rect, &r, &t, corner);
    let (name, on) = (words(cx, p).0, p.entry.on);
    r.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, &name));
    if r.clicked() {
        pages::open(ui, Page::Plug(super::number(&p.entry.id)));
    }
    let place = Rect::from_center_size(pos2(rect.right() - IN - 24.0, middle), vec2(48.0, 28.0));
    let mut end = ui.new_child(UiBuilder::new().max_rect(place));
    if switch(&mut end, &t, Id::unique(("plugin", &p.entry.id)), on, p.opened.is_ok() || on, &name).clicked() {
        switch_to(ui, cx, p, !on);
    }
}
