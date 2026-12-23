//! The one window: the first screen (`home`), and behind it a page each for the
//! name, the believers, the connection and the settings (`pages`).

mod backup;
mod board;
mod choose;
pub mod draft;
mod expert;
mod extra;
mod first;
pub mod home;
mod me;
mod modules;
mod name;
mod names;
mod pages;
mod read;
mod share;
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
    /// Whether the first screen shows this node's own prayers.
    pub mine: &'a mut bool,
    /// What the first screen keeps between frames.
    pub scene: &'a mut home::Scene,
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
const BESIDE: f32 = 240.0;

/// A card row with a name and a control at the right, and under the name `about`,
/// the sentence that says what it is and what the control changes, if any.
/// Returns what `control` returns.
pub(crate) fn setting<R>(ui: &mut Ui, cx: &Cx<'_>, name: &str, about: &str, control: impl FnOnce(&mut Ui) -> R) -> R {
    let t = cx.t;
    let left = ui.cursor().left();
    // Where the control begins, which leaves the sentence the room before it.
    let mut edge = left + ui.available_width();
    let out = row(
        ui,
        tokens::ROW,
        |ui| {
            widgets::line(ui, RichText::new(name).size(tokens::TEXT));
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
            if beside >= BESIDE { (beside, tokens::ROW / 2.0 - 13.0) } else { (ui.available_width(), (tokens::ROW - tokens::CONTROL) / 2.0 - 4.0) };
        ui.add_space(-up);
        ui.scope(|ui| {
            ui.set_max_width(width);
            para(ui, &t, about);
        });
        ui.add_space(14.0);
    }
    out
}

/// Whether the picture of the first screen fills the window.
pub fn on_picture(ui: &mut Ui, cx: &Cx<'_>) -> bool {
    !first::wanted(cx) && !backup::fresh(cx) && pages::is_home(ui, cx)
}

/// The language and the theme.
fn look(ui: &mut Ui, cx: &mut Cx<'_>) {
    let (lang, t) = (cx.lang, cx.t);
    let choices: Vec<(Lang, &str)> = Lang::ALL.iter().map(|l| (*l, tr(lang, if *l == Lang::En { "lang.en" } else { "lang.ko" }))).collect();
    if let Some(l) = segments(ui, &t, Id::unique("lang"), &choices, lang) {
        cx.new_lang = Some(l);
    }
    ui.add_space(4.0);
    if theme_switch(ui, &t, tr(lang, "theme")).clicked() {
        cx.new_theme = Some(if t.dark { crate::ui::theme::Theme::Light } else { crate::ui::theme::Theme::Dark });
    }
}

/// The header: the sites' lockup (the N, 333's candles and name) and the ways to
/// the pages; before there is a name, the language and the theme.
fn header(ui: &mut Ui, cx: &mut Cx<'_>, first: bool) {
    let (lang, t) = (cx.lang, cx.t);
    row(ui, tokens::HEADER, |ui| drop(crate::ui::logo::lockup(ui, &t, tr(lang, "app.name"))), |ui| if first { look(ui, cx) } else { pages::menu(ui, cx) });
}

/// The settings page: the look, the modules, handing 333 on, and the expert
/// switch with the node's figures and settings behind it.
fn settings(ui: &mut Ui, cx: &mut Cx<'_>) {
    let t = cx.t;
    card(ui, &t, |ui| {
        let name = tr(cx.lang, "home.look");
        row(ui, tokens::ROW, |ui| drop(widgets::line(ui, RichText::new(name).size(tokens::TEXT))), |ui| look(ui, cx));
    });
    modules::list(ui, cx);
    if pages::carried(cx) {
        pages::doors(ui, cx);
    }
    ui.add_space(tokens::GAP_CARD);
    expert_switch(ui, cx);
    if *cx.expert {
        expert::figures(ui, cx);
        expert::settings(ui, cx);
    }
}

/// The expert switch, in a card of its own.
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
    if snap.node == Node::Running && snap.status.as_ref().is_some_and(|s| s.held.is_some()) {
        return 7;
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

/// Whether the page open now shows something that changes every second.
#[must_use]
pub fn follows_clock(ctx: &egui::Context) -> bool {
    pages::open_now(ctx) != pages::Page::Main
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
    let whole = ui.available_width();
    // Rows of text and switches keep to a width that reads; the first screen and the header take the window's.
    let column = |ui: &mut Ui, most: f32, add: &mut dyn FnMut(&mut Ui)| {
        let width = whole.min(most);
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 0.0;
            ui.add_space(((whole - width) / 2.0).max(0.0));
            ui.vertical(|ui| {
                ui.set_width(width);
                ui.spacing_mut().item_spacing = egui::vec2(tokens::GAP, 0.0);
                add(ui);
            });
        });
    };
    ui.with_layout(Layout::top_down(Align::Min), |ui| {
        ui.spacing_mut().item_spacing.y = 0.0;
        // A home without an identity makes one here first.
        let first = first::wanted(cx);
        column(ui, f32::INFINITY, &mut |ui| header(ui, cx, first));
        // The backup of a name just made comes before everything else.
        let made = !first && backup::fresh(cx);
        if on_picture(ui, cx) {
            first::restored(ui, cx);
            home::show(ui, cx);
            return;
        }
        column(ui, tokens::PAGE_WIDTH, &mut |ui| {
            if first {
                first::show(ui, cx);
            } else if made {
                backup::made(ui, cx);
            } else {
                first::restored(ui, cx);
                pages::show(ui, cx);
            }
        });
        ui.add_space(tokens::GAP_CARD + 8.0);
    });
}
