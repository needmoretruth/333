//! The table of the node's own values, a line each: its name and what it does, what it is
//! set to, and what it was at first, with the way back to that.

use super::draft::Draft;
use super::settings::place;
use super::{Cx, manual, named};
use crate::catalog::{Lang, say, tr};
use crate::ui::fonts::medium;
use crate::ui::tokens;
use crate::ui::widgets::{self, divider, entry, icon_button, switch};
use egui::{Align, Align2, FontId, Id, Layout, RichText, Role, Sense, Ui, WidgetInfo, pos2, vec2};

/// What a value is set with.
pub(super) enum Set<'a> {
    /// A switch, and whether it can be turned over.
    Switch(&'a mut bool, bool),
    /// A field of one line with a hint, this wide.
    Line(&'a mut String, String, f32),
    /// A field of several lines.
    Lines(&'a mut String, String),
}

/// Which field of the draft a line holds: takes it from another draft, and whether two
/// drafts have it alike.
type Part = (fn(&mut Draft, &Draft), fn(&Draft, &Draft) -> bool);

macro_rules! part {
    ($field:ident) => {
        (|d: &mut Draft, from: &Draft| d.$field.clone_from(&from.$field), |a: &Draft, b: &Draft| a.$field == b.$field)
    };
}
pub(super) use part;

/// How wide the columns of the value and of what it was at first are, and the least width
/// the table has them in.
const VALUE: f32 = 250.0;
const FIRST: f32 = 168.0;
const COLUMNS: f32 = 620.0;
/// The widest control that stands beside its name without the columns: a number.
const NUMBER: f32 = 130.0;
/// The room a switch takes.
const SWITCH: f32 = 56.0;

/// What the node starts with where nobody changed anything.
pub(super) fn untouched() -> Draft {
    Draft::of(&n333_run_std::Settings { history: n333_engine::HISTORY_STANDARD, ..Default::default() }, "")
}

pub(super) fn about_of(lang: Lang, key: &str) -> &'static str {
    let about = format!("{key}.about");
    let text = tr(lang, &about);
    if text == about { "" } else { text }
}

impl Set<'_> {
    const fn is_switch(&self) -> bool {
        matches!(self, Self::Switch(..))
    }

    /// How wide the control is in its column.
    const fn wide(&self) -> f32 {
        match self {
            Self::Switch(..) => SWITCH,
            Self::Line(_, _, wide) => *wide,
            Self::Lines(..) => VALUE,
        }
    }

    fn draw(self, ui: &mut Ui, cx: &Cx<'_>, key: &str, width: f32) {
        let (t, id) = (cx.t, Id::unique(("set-field", key)));
        match self {
            Self::Switch(on, enabled) => {
                if switch(ui, &t, Id::unique(("set", key)), *on, enabled, tr(cx.lang, key)).clicked() {
                    *on = !*on;
                }
            }
            Self::Line(text, hint, _) => drop(entry(ui, &t, id, text, &hint, width, 1)),
            Self::Lines(text, hint) => drop(entry(ui, &t, id, text, &hint, width, 2)),
        }
    }
}

/// The name of a value, with a light before it when it was changed, over what it does.
fn name(ui: &mut Ui, cx: &Cx<'_>, key: &str, changed: bool) {
    let (lang, t) = (cx.lang, cx.t);
    let line = vec2(ui.available_width(), if ui.available_width() > VALUE { t.look.control - 8.0 } else { 28.0 });
    ui.allocate_ui_with_layout(line, Layout::left_to_right(Align::Center), |ui| {
        ui.spacing_mut().item_spacing.x = tokens::GAP;
        if changed {
            let (at, r) = ui.allocate_exact_size(vec2(8.0, 20.0), Sense::hover());
            t.look.dot(ui.painter(), at.center(), 3.5, t.seal);
            r.widget_info(|| WidgetInfo::labeled(Role::Label, true, tr(lang, "set.changed")));
        }
        named(ui, cx, key, RichText::new(tr(lang, key)).family(medium()).size(t.look.text).color(t.ink));
    });
    let about = about_of(lang, key);
    if !about.is_empty() {
        ui.add_space(3.0);
        widgets::note(ui, RichText::new(about).size(t.look.meta).color(t.dim));
    }
}

/// What a value was at first, and for one that was changed the button that puts it back:
/// whether that was pressed.
fn first(ui: &mut Ui, cx: &Cx<'_>, key: &str, was: &str, changed: bool) -> bool {
    let (lang, t) = (cx.lang, cx.t);
    let back = changed && icon_button(ui, &t, "undo-2", &say(lang, "set.back", &[tr(lang, key)])).clicked();
    ui.add_space(if back || changed { 10.0 } else { 0.0 });
    let was = if was.is_empty() { tr(lang, "set.empty") } else { was };
    widgets::line(ui, RichText::new(was).size(t.look.meta).color(if changed { t.dim } else { t.faint })).on_hover_text(was);
    back
}

/// A line of the table: `part` is the field of the draft it holds, `was` what that was at
/// first, and `set` what it is set with.
pub(super) fn value(ui: &mut Ui, cx: &Cx<'_>, d: &mut Draft, key: &'static str, part: Part, was: &str, set: impl FnOnce(&mut Draft) -> Set<'_>) {
    let t = cx.t;
    let untouched = untouched();
    let changed = !part.1(d, &untouched);
    let bad = super::expert::trouble(cx, d, key);
    let mut back = false;
    place(ui, &t, key, |ui| {
        ui.add_space(13.0);
        let set = set(d);
        let whole = ui.available_width();
        if whole >= COLUMNS {
            back = across(ui, cx, key, set, was, changed, bad.as_deref());
        } else {
            back = stacked(ui, cx, key, set, was, changed, bad.as_deref());
        }
        manual::under(ui, cx, key);
        ui.add_space(13.0);
    });
    if back {
        part.0(d, &untouched);
    }
}

/// What is wrong with the value, right under its field.
fn wrong(ui: &mut Ui, cx: &Cx<'_>, bad: Option<&str>) {
    if let Some(text) = bad {
        ui.add_space(6.0);
        widgets::note(ui, RichText::new(text).size(cx.t.look.meta).color(cx.t.bad));
    }
}

/// The three columns of a wide window.
fn across(ui: &mut Ui, cx: &Cx<'_>, key: &str, set: Set<'_>, was: &str, changed: bool, bad: Option<&str>) -> bool {
    let whole = ui.available_width();
    let top = |ui: &mut Ui, width: f32, add: &mut dyn FnMut(&mut Ui)| {
        ui.vertical(|ui| {
            ui.set_width(width);
            add(ui);
        });
    };
    ui.horizontal_top(|ui| {
        ui.spacing_mut().item_spacing.x = 0.0;
        top(ui, whole - VALUE - FIRST - 24.0, &mut |ui| name(ui, cx, key, changed));
        ui.add_space(16.0);
        let mut set = Some(set);
        top(ui, VALUE, &mut |ui| {
            if let Some(s) = set.take() {
                // In the middle of the line its name stands on.
                ui.add_space(if s.is_switch() { (cx.t.look.control - 28.0) / 2.0 } else { 0.0 });
                let wide = s.wide();
                s.draw(ui, cx, key, wide);
            }
            wrong(ui, cx, bad);
        });
        ui.add_space(8.0);
        let place = vec2(FIRST, cx.t.look.control);
        ui.allocate_ui_with_layout(place, Layout::left_to_right(Align::Center), |ui| first(ui, cx, key, was, changed)).inner
    })
    .inner
}

/// The same without columns: a switch or a number beside the name, a longer field across
/// the card under it, and what a changed value was at first under both.
fn stacked(ui: &mut Ui, cx: &Cx<'_>, key: &str, set: Set<'_>, was: &str, changed: bool, bad: Option<&str>) -> bool {
    let whole = ui.available_width();
    let wide = set.wide();
    if wide <= NUMBER {
        ui.horizontal_top(|ui| {
            ui.spacing_mut().item_spacing.x = 0.0;
            ui.vertical(|ui| {
                ui.set_width(whole - wide - 16.0);
                name(ui, cx, key, changed);
            });
            ui.with_layout(Layout::right_to_left(Align::Min), |ui| set.draw(ui, cx, key, wide));
        });
    } else {
        name(ui, cx, key, changed);
        ui.add_space(8.0);
        set.draw(ui, cx, key, whole);
    }
    wrong(ui, cx, bad);
    if !changed {
        return false;
    }
    let (lang, t) = (cx.lang, cx.t);
    let was = if was.is_empty() { tr(lang, "set.empty") } else { was };
    ui.add_space(4.0);
    ui.allocate_ui_with_layout(vec2(whole, 40.0), Layout::left_to_right(Align::Center), |ui| {
        ui.spacing_mut().item_spacing.x = tokens::GAP;
        widgets::line(ui, RichText::new(format!("{}: {was}", tr(lang, "set.first"))).size(t.look.meta).color(t.dim)).on_hover_text(was);
        icon_button(ui, &t, "undo-2", &say(lang, "set.back", &[tr(lang, key)])).clicked()
    })
    .inner
}

/// The names of the columns.
pub(super) fn heads(ui: &mut Ui, cx: &Cx<'_>) {
    let (lang, t) = (cx.lang, cx.t);
    let whole = ui.available_width();
    if whole < COLUMNS {
        return;
    }
    let (rect, _) = ui.allocate_exact_size(vec2(whole, 38.0), Sense::hover());
    let from = rect.left() + whole - VALUE - FIRST - 8.0;
    for (x, key) in [(rect.left(), "set.head.name"), (from, "set.head.value"), (from + VALUE + 8.0, "set.first")] {
        ui.painter().text(pos2(x, rect.center().y), Align2::LEFT_CENTER, tr(lang, key), FontId::new(t.look.meta, medium()), t.faint);
    }
    divider(ui, &t);
}
