//! The plugins needmoretruth made that are not installed: a picture of each, what it changes,
//! and one button that downloads it over the way the node goes, checks it, installs
//! it and applies it.

use super::super::Cx;
use super::super::parts::cover;
use super::super::share::{progress, size};
use super::trouble;
use crate::catalog::{Lang, say, tr};
use crate::link::{GET_PLUGIN, Order};
use crate::plugins::{Ask, Doing, Gallery, Offer};
use crate::ui::fonts::strong;
use crate::ui::look::Hold;
use crate::ui::tokens;
use crate::ui::widgets::{button, card, note, panel, para, section, tag, wait_bar, wait_run};
use egui::{CornerRadius, Label, Rect, RichText, Sense, Ui, vec2};

/// The shape of a plugin's picture: a window's.
const SHAPE: f32 = 0.5;

pub(super) fn show(ui: &mut Ui, cx: &mut Cx<'_>) {
    let (lang, t) = (cx.lang, cx.t);
    let plan = std::sync::Arc::clone(&cx.snap.plugins.plan);
    let new = |o: &Offer| !plan.plugins.iter().any(|p| p.entry.id == o.id);
    if !plan.plugins.is_empty() && matches!(&cx.snap.plugins.gallery, Gallery::Here(all) if !all.iter().any(new)) {
        return;
    }
    section(ui, &t, tr(lang, "plugins.gallery"));
    // The list is asked for as the page opens, unless its user has 333 ask nothing by
    // itself of the plugins.
    if matches!(cx.snap.plugins.gallery, Gallery::Unasked) && !cx.snap.update.looks(crate::update::What::Plugins) {
        panel(ui, &t, |ui| {
            para(ui, &t, tr(lang, "plugins.gallery.off"));
            ui.add_space(14.0);
            if button(ui, &t, tr(lang, "plugins.gallery.ask"), false, true).clicked() {
                cx.orders.push(Order::Plugin(Ask::Gallery));
            }
        });
        return;
    }
    if matches!(cx.snap.plugins.gallery, Gallery::Unasked) {
        cx.orders.push(Order::Plugin(Ask::Gallery));
    }
    match &cx.snap.plugins.gallery {
        Gallery::Unasked | Gallery::Asking => {
            panel(ui, &t, |ui| {
                para(ui, &t, tr(lang, "plugins.gallery.asking"));
                ui.add_space(12.0);
                wait_run(ui, &t);
            });
        }
        Gallery::Failed(w) => {
            let w = w.clone();
            panel(ui, &t, |ui| {
                trouble(ui, cx, &w);
                ui.add_space(14.0);
                if button(ui, &t, tr(lang, "button.retry"), false, true).clicked() {
                    cx.orders.push(Order::Plugin(Ask::Gallery));
                }
            });
        }
        Gallery::Here(offers) => {
            let offers = offers.clone();
            for (i, o) in offers.iter().filter(|o| new(o)).enumerate() {
                if i > 0 {
                    ui.add_space(tokens::GAP * 2.0);
                }
                one(ui, cx, o);
            }
        }
    }
}

/// One of them.
fn one(ui: &mut Ui, cx: &mut Cx<'_>, o: &Offer) {
    let (lang, t) = (cx.lang, cx.t);
    card(ui, &t, |ui| {
        if let Some(px) = o.picture_in(lang.code()) {
            // To the card's own edges, under its round corners; within cut ones, and
            // where there is no card.
            let round = t.look.card.radius();
            let x = if t.look.hold == Hold::Card && round != CornerRadius::ZERO { f32::from(t.look.card_x) } else { 0.0 };
            // A card's rows begin a little under its edge.
            let y = if x > 0.0 { 4.0 } else { 0.0 };
            let whole = vec2(ui.available_width() + 2.0 * x, (ui.available_width() + 2.0 * x) * SHAPE);
            let (rect, r) = ui.allocate_exact_size(vec2(ui.available_width(), whole.y - y), Sense::hover());
            let rect = Rect::from_min_size(rect.min - vec2(x, y), whole).shrink(1.0);
            let round = CornerRadius { sw: 0, se: 0, ..round };
            cover(ui, cx, rect, px, round);
            r.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Image, true, o.name.get(lang.code())));
        }
        ui.add_space(20.0);
        ui.horizontal(|ui| {
            ui.add(Label::new(RichText::new(o.name.get(lang.code())).family(strong()).size(t.look.hero).color(t.ink)).selectable(false));
            ui.add_space(4.0);
            tag(ui, &t, tr(lang, "plugins.by.333"), t.seal_ink);
        });
        ui.add_space(8.0);
        note(ui, RichText::new(o.about.get(lang.code())).size(t.look.text).line_height(Some(26.0)).color(t.dim));
        ui.add_space(18.0);
        get(ui, cx, o);
        ui.add_space(20.0);
    });
}

/// The button that downloads the plugin of `o`, or how far that is.
fn get(ui: &mut Ui, cx: &mut Cx<'_>, o: &Offer) {
    if coming(ui, cx, &o.id) {
        return;
    }
    let (lang, t) = (cx.lang, cx.t);
    let free = cx.snap.plugins.doing.is_none();
    ui.horizontal(|ui| {
        if button(ui, &t, tr(lang, "plugins.get"), true, free).clicked() {
            cx.orders.push(Order::Plugin(Ask::Get(o.id.clone())));
        }
        if ui.available_width() > 120.0 {
            ui.add_space(4.0);
            para(ui, &t, &small(lang, o.size));
        }
    });
}

/// How far the download of the plugin `id` is, while it is on its way; whether it is.
#[allow(clippy::cast_precision_loss, reason = "a share for drawing")]
pub(super) fn coming(ui: &mut Ui, cx: &Cx<'_>, id: &str) -> bool {
    let (lang, t) = (cx.lang, cx.t);
    if cx.snap.plugins.doing != Some(Doing::Get(id.into())) {
        return false;
    }
    match progress(cx, GET_PLUGIN) {
        Some((done, total)) if total > 0 => {
            wait_bar(ui, &t, done as f32 / total as f32);
            ui.add_space(10.0);
            para(ui, &t, &say(lang, "plugins.getting.at", &[&size(lang, done), &size(lang, total)]));
        }
        _ => {
            wait_run(ui, &t);
            ui.add_space(10.0);
            para(ui, &t, tr(lang, "plugins.getting"));
        }
    }
    ui.ctx().request_repaint_after(std::time::Duration::from_millis(100));
    true
}

/// A size a person can read, down to kilobytes.
pub(super) fn small(lang: Lang, bytes: u64) -> String {
    if bytes < 1_000_000 { crate::catalog::sized(lang, &bytes.div_ceil(1000).to_string(), "KB") } else { size(lang, bytes) }
}
