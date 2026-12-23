//! The one window: the node's name and tags on top, its state, how it connects and the modules under it, and behind
//! the expert switch the node's settings. What a row is and what it changes stands
//! under its name, in a sentence: an explanation behind a press was not read.

mod backup;
mod board;
mod choose;
pub mod draft;
mod expert;
mod extra;
mod figures;
mod first;
pub mod manual;
mod me;
mod modules;
mod name;
mod names;
mod pages;
mod read;
mod share;
mod status;
mod tag;
mod tor;
mod vpn;
mod way;

use crate::catalog::{Lang, tr};
use crate::link::{Order, Snapshot};
use crate::ui::tokens::{self, Tokens};
use crate::ui::widgets::{self, card, para, row, segments, theme_switch};
use draft::Draft;
use egui::{Align, Id, Layout, RichText, Ui};
pub use figures::FIGURES;

/// What a frame of the screen draws from and hands back.
pub struct Cx<'a> {
    /// The language.
    pub lang: Lang,
    /// The colours.
    pub t: Tokens,
    /// What the node and its home say.
    pub snap: &'a Snapshot,
    /// Whether expert mode is on.
    pub expert: &'a mut bool,
    /// The language the user picked this frame.
    pub new_lang: Option<Lang>,
    /// The theme the user switched to this frame.
    pub new_theme: Option<crate::ui::theme::Theme>,
    /// The expert settings being edited.
    pub draft: &'a mut Draft,
    /// The home folder.
    pub home: &'a std::path::Path,
    /// What the user asked for this frame.
    pub orders: Vec<Order>,
    /// How far the ring of the state light has grown, while it grows.
    pub ring: Option<f32>,
    /// Where the machine appears to be, from its time zone (the Tor warning).
    pub guess: Option<&'a crate::country::Guess>,
}

/// Whether the explanation `id` is open; toggled by its "i".
fn open_state(ui: &Ui, id: Id) -> bool {
    ui.data(|d| d.get_temp::<bool>(id)).unwrap_or(false)
}

/// The least width, in points, a row's sentence is set in beside its control;
/// with less it goes under the control, across the card.
pub(crate) const BESIDE: f32 = 240.0;

/// A card row with a name and a control at the right, and under the name `about`,
/// the sentence that says what it is and what the control changes, if any.
/// Returns what `control` returns.
pub(crate) fn setting<R>(ui: &mut Ui, cx: &Cx<'_>, name: &str, about: &str, control: impl FnOnce(&mut Ui) -> R) -> R {
    explained(ui, cx, "", name, about, control)
}

/// [`setting`], with an "i" beside the name that opens what the manual says of
/// the row `key` (its catalogue key; no "i" where the manual has nothing).
fn explained<R>(ui: &mut Ui, cx: &Cx<'_>, key: &str, name: &str, about: &str, control: impl FnOnce(&mut Ui) -> R) -> R {
    explained_from(ui, cx, BESIDE, key, name, about, control)
}

/// [`explained`] whose sentence is set beside its control from `least` points on:
/// more than `BESIDE` keeps it like a row next to it with wider controls.
fn explained_from<R>(ui: &mut Ui, cx: &Cx<'_>, least: f32, key: &str, name: &str, about: &str, control: impl FnOnce(&mut Ui) -> R) -> R {
    let t = cx.t;
    let left = ui.cursor().left();
    // Where the control begins, which leaves the sentence the room before it.
    let mut edge = left + ui.available_width();
    let out = row(
        ui,
        tokens::ROW,
        |ui| {
            named(ui, cx, key, RichText::new(name).size(tokens::TEXT));
        },
        |ui| {
            let out = control(ui);
            if ui.min_rect().width() > 0.0 {
                edge = ui.min_rect().left() - tokens::GAP * 1.5;
            }
            out
        },
    );
    if !about.is_empty() {
        let beside = edge - left;
        // The name stands in the middle of the row: the sentence follows it as the
        // next line, or starts under the control.
        let (width, up) =
            if beside >= least { (beside, tokens::ROW / 2.0 - 13.0) } else { (ui.available_width(), (tokens::ROW - tokens::CONTROL) / 2.0 - 4.0) };
        ui.add_space(-up);
        ui.scope(|ui| {
            ui.set_max_width(width);
            para(ui, &t, about);
        });
        ui.add_space(14.0);
    }
    manual::under(ui, cx, key);
    out
}

/// A row's name and the "i" of `key` after it; a long name is cut before it.
fn named(ui: &mut Ui, cx: &Cx<'_>, key: &str, name: RichText) {
    let mark = if crate::manual::find(cx.lang, key).is_some() { 20.0 + tokens::GAP } else { 0.0 };
    ui.scope(|ui| {
        ui.set_max_width((ui.available_width() - mark).max(0.0));
        widgets::line(ui, name);
    });
    manual::mark(ui, cx, key);
}

/// A section's name over its card with the "i" of `key`, and what it opens.
fn section_explained(ui: &mut Ui, cx: &Cx<'_>, key: &str) {
    ui.add_space(tokens::GAP_CARD);
    let name = RichText::new(tr(cx.lang, key)).family(crate::ui::fonts::strong()).size(tokens::SECTION).color(cx.t.ink);
    row(ui, 26.0, |ui| named(ui, cx, key, name), |_| ());
    ui.add_space(12.0);
    manual::under(ui, cx, key);
}

/// The header: the sites' lockup (the N, 333's candles and name), the theme
/// switch and the language switch, over a hairline, as the site's header.
fn header(ui: &mut Ui, cx: &mut Cx<'_>) {
    let t = cx.t;
    let lang = cx.lang;
    let choices: Vec<(Lang, &str)> = Lang::ALL.iter().map(|l| (*l, tr(lang, if *l == Lang::En { "lang.en" } else { "lang.ko" }))).collect();
    row(
        ui,
        tokens::HEADER,
        |ui| {
            crate::ui::logo::lockup(ui, &t, tr(lang, "app.name"));
        },
        |ui| {
            if let Some(l) = segments(ui, &t, Id::unique("lang"), &choices, lang) {
                cx.new_lang = Some(l);
            }
            ui.add_space(4.0);
            if theme_switch(ui, &t, tr(lang, "theme")).clicked() {
                cx.new_theme = Some(if t.dark { crate::ui::theme::Theme::Light } else { crate::ui::theme::Theme::Dark });
            }
            manual::door(ui, cx);
        },
    );
    widgets::divider(ui, &t);
}

/// The expert switch, in a card of its own under the modules.
fn expert_switch(ui: &mut Ui, cx: &mut Cx<'_>) {
    let t = cx.t;
    let on = *cx.expert;
    let (name, about) = (tr(cx.lang, "expert"), tr(cx.lang, "expert.about"));
    let clicked = card(ui, &t, |ui| setting(ui, cx, name, about, |ui| widgets::switch(ui, &t, Id::unique("expert"), on, true, name).clicked()));
    if clicked {
        *cx.expert = !on;
    }
}

/// A number for what the state line says, so a change of it can be seen.
#[must_use]
pub fn state_code(snap: &Snapshot) -> u8 {
    use crate::link::Node;
    use crate::status::Touch;
    if let (Node::Running, Some(s)) = (&snap.node, &snap.status) {
        match s.round {
            Some(crate::status::Round::Direct) => return 8,
            None if s.held.is_some() => return 7,
            _ => {}
        }
    }
    match (&snap.node, snap.status.as_ref().map(crate::status::Status::touch)) {
        (Node::Running, Some(Touch::Dialled(_) | Touch::Reached(_))) => 1,
        (Node::Running, Some(Touch::Lost(_))) => 2,
        (Node::Running, Some(Touch::Alone)) => 3,
        (Node::Stopped | Node::Stopping, _) => 5,
        (Node::Failed(_), _) => 6,
        _ => 4,
    }
}

/// Whether the foot bar shows: expert settings edited and not yet applied.
#[must_use]
pub fn has_foot(cx: &Cx<'_>) -> bool {
    *cx.expert && expert::edited(cx)
}

/// The foot bar: Undo and Apply.
pub fn foot(ui: &mut Ui, cx: &mut Cx<'_>) {
    expert::apply_bar(ui, cx);
}

/// Draws the whole window into `ui`.
pub fn draw(ui: &mut Ui, cx: &mut Cx<'_>) {
    let width = ui.available_width().min(tokens::PAGE_WIDTH);
    let side = manual::column(ui, ui.available_width(), width);
    let right = ui.max_rect().left() + side + width;
    ui.with_layout(Layout::top_down(Align::Min), |ui| {
        ui.horizontal(|ui| {
            ui.add_space(side);
            ui.vertical(|ui| {
                ui.set_width(width);
                ui.spacing_mut().item_spacing.y = 0.0;
                header(ui, cx);
                // A home without an identity makes one here first.
                if first::wanted(cx) {
                    first::show(ui, cx);
                } else if !pages::show(ui, cx) {
                    backup::made(ui, cx);
                    first::restored(ui, cx);
                    me::show(ui, cx);
                    status::card(ui, cx);
                    way::show(ui, cx);
                    modules::list(ui, cx);
                    tag::sample(ui, cx);
                    names::show(ui, cx);
                    pages::doors(ui, cx);
                    ui.add_space(tokens::GAP_CARD);
                    expert_switch(ui, cx);
                    if *cx.expert {
                        expert::settings(ui, cx);
                    }
                }
                ui.add_space(tokens::GAP_CARD + 8.0);
            });
        });
    });
    manual::side(ui, cx, right);
}
