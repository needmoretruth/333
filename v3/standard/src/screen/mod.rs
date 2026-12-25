//! The one window: the first screen (`home`), and behind it a page each for the
//! name, the believers, the connection and the settings (`pages`).

mod apart;
mod away;
mod backup;
mod board;
mod choose;
mod chrome;
pub mod draft;
mod expert;
mod extra;
mod figures;
mod files;
mod first;
mod heads;
pub mod home;
pub(crate) mod letters;
mod machine;
pub mod manual;
mod me;
mod modules;
mod moving;
mod name;
mod names;
mod nodes;
pub mod pages;
mod parts;
mod plugins;
mod read;
pub mod reset;
mod share;
mod tag;
mod tools;
mod tor;
pub mod update;
mod vpn;
mod way;

use crate::catalog::{Lang, say, tr};
use crate::link::{Order, Snapshot};
use crate::ui::look::{Hold, Picture};
use crate::ui::tokens::{self, Tokens};
use crate::ui::widgets::{self, card, para, row, theme_switch};
use draft::Draft;
use egui::{Align, FontId, Id, Layout, RichText, Ui};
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
    /// The known look by its name, and whether it is worn.
    pub worn: Option<(String, bool)>,
    /// What the user asked of the look this frame.
    pub ask: Option<crate::wear::Ask>,
    /// Where the machine appears to be, from its time zone (the Tor warning).
    pub guess: Option<&'a crate::country::Guess>,
    /// The programs of the plugins.
    pub programs: &'a crate::programs::Programs,
    /// The letters.
    pub letters: &'a crate::letters::Letters,
}

impl Cx<'_> {
    /// Now, by this computer's clock.
    #[must_use]
    pub fn now(&self) -> u64 {
        std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs())
    }

    /// Whether the feature `name` of the app is there (`n333_plugin::names::FEATURES`):
    /// a plugin or the user can take one away. A computer kept without the internet looks
    /// for no newer versions.
    #[must_use]
    pub fn has(&self, name: &str) -> bool {
        self.snap.plugins.has(name) && !(self.snap.offline && name == "update")
    }
}

/// The key of the sentence of a trouble: a host that was not reached through Tor is not
/// a computer without internet.
pub(crate) fn by_way(cx: &Cx<'_>, key: &str) -> String {
    let tor = matches!(cx.snap.way.as_ref().map(|w| &w.way), Some(n333_modkit::Way::Tor(_) | n333_modkit::Way::Held(_)));
    if tor && key.ends_with(".offline") { format!("{key}.tor") } else { key.to_string() }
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
    let out = Named { name, about, mark: |ui: &mut Ui| manual::mark(ui, cx, key), mark_wide: marked(cx, key) }.row(ui, &t, least, control);
    manual::under(ui, cx, key);
    out
}

/// The name of a row, the mark after it, `mark_wide` points, and the sentence under it.
struct Named<'a, M> {
    name: &'a str,
    about: &'a str,
    mark: M,
    mark_wide: f32,
}

impl<M: FnOnce(&mut Ui)> Named<'_, M> {
    fn text(&self, t: &Tokens) -> RichText {
        RichText::new(self.name).size(t.look.text)
    }

    /// Whether the name is wider than `room`, and whether two lines of it are too.
    fn beyond(&self, ui: &Ui, t: &Tokens, room: f32) -> (bool, bool) {
        let size = |words: &str, wrap: f32| ui.painter().layout(words.into(), FontId::proportional(t.look.text), t.ink, wrap).size();
        if size(self.name, f32::INFINITY).x <= room {
            return (false, false);
        }
        let longest = self.name.split(' ').map(|w| size(w, f32::INFINITY).x).fold(0.0, f32::max);
        (true, room < 48.0 || longest > room || size(self.name, room).y > t.look.row - 8.0)
    }

    /// The words over the control.
    fn over<R>(self, ui: &mut Ui, t: &Tokens, control: impl FnOnce(&mut Ui) -> R) -> R {
        let (text, about) = (self.text(t), self.about);
        ui.add_space(14.0);
        ui.horizontal(|ui| {
            ui.scope(|ui| {
                ui.set_max_width((ui.available_width() - self.mark_wide).max(0.0));
                widgets::note(ui, text);
            });
            (self.mark)(ui);
        });
        if !about.is_empty() {
            ui.add_space(2.0);
            para(ui, t, about);
        }
        ui.add_space(8.0);
        let out = row(ui, t.look.control, |_| (), control);
        ui.add_space(12.0);
        out
    }

    /// The control at the right of the name. A name that has no room beside it takes a
    /// second line, and where that is not enough the control goes under the words. The
    /// sentence is set beside the control from `least` points on.
    fn row<R>(self, ui: &mut Ui, t: &Tokens, least: f32, control: impl FnOnce(&mut Ui) -> R) -> R {
        let (left, whole, about) = (ui.cursor().left(), ui.available_width(), self.about);
        #[allow(clippy::cast_possible_truncation, reason = "a width in whole points, to tell widths apart")]
        let under = Id::unique(("control-under", self.name, whole as i32));
        if ui.data(|d| d.get_temp(under)).unwrap_or(false) {
            return self.over(ui, t, control);
        }
        // Where the control begins, which leaves the sentence the room before it.
        let (mut edge, mut two) = (left + whole, false);
        let words = |ui: &mut Ui| {
            let room = (ui.available_width() - self.mark_wide).max(0.0);
            let (cut, more) = self.beyond(ui, t, room);
            two = cut;
            if more {
                ui.data_mut(|d| d.insert_temp(under, true));
                ui.ctx().request_discard("a control goes under its name");
            }
            ui.scope(|ui| {
                ui.set_max_width(room);
                if cut { widgets::note(ui, self.text(t)) } else { widgets::line(ui, self.text(t)) }
            });
            (self.mark)(ui);
        };
        let placed = |ui: &mut Ui| {
            let out = control(ui);
            if ui.min_rect().width() > 0.0 {
                edge = ui.min_rect().left() - tokens::GAP * 1.5;
            }
            out
        };
        let out = row(ui, t.look.row, words, placed);
        if about.is_empty() {
            return out;
        }
        let beside = edge - left;
        // The name stands in the middle of the row: the sentence follows it as the
        // next line, or starts under the control.
        let (width, up) = if beside >= least { (beside, t.look.row / 2.0 - 13.0) } else { (ui.available_width(), (t.look.row - t.look.control) / 2.0 - 4.0) };
        ui.add_space(if two { 0.0 } else { -up });
        ui.scope(|ui| {
            ui.set_max_width(width);
            para(ui, t, about);
        });
        ui.add_space(14.0);
        out
    }
}

/// The room the "i" of `key` takes after a name.
fn marked(cx: &Cx<'_>, key: &str) -> f32 {
    if crate::manual::find(cx.lang, key).is_some() { 20.0 + tokens::GAP } else { 0.0 }
}

/// A row's name and the "i" of `key` after it; a long name is cut before it.
fn named(ui: &mut Ui, cx: &Cx<'_>, key: &str, name: RichText) {
    let mark = marked(cx, key);
    ui.scope(|ui| {
        ui.set_max_width((ui.available_width() - mark).max(0.0));
        widgets::line(ui, name);
    });
    manual::mark(ui, cx, key);
}

/// A section's name over its card with the "i" of `key`, and what it opens.
fn section_explained(ui: &mut Ui, cx: &Cx<'_>, key: &str) {
    let t = cx.t;
    ui.add_space(t.look.gap_card);
    let name = RichText::new(tr(cx.lang, key)).family(crate::ui::fonts::strong()).size(t.look.section).color(t.ink);
    let left = |ui: &mut Ui| {
        if t.look.hold == Hold::Rail {
            widgets::node(ui, &t);
            ui.spacing_mut().item_spacing.x = tokens::GAP;
        }
        named(ui, cx, key, name);
    };
    let tall = widgets::tall(ui, 26.0, t.look.section, crate::ui::fonts::strong());
    row(ui, tall, left, |_| ());
    ui.add_space(12.0);
    manual::under(ui, cx, key);
}

/// Draws what a look has around the page: the line of the connection across the top,
/// and the ways along the foot. How far from the left the page begins, beside the
/// ways down there.
pub fn around(ui: &mut Ui, cx: &mut Cx<'_>) -> f32 {
    let t = cx.t;
    let bar = |height: f32| egui::Panel::top("line").exact_size(height).resizable(false).show_separator_line(false).frame(egui::Frame::new().fill(t.ground));
    if t.look.connection {
        bar(t.look.header + if ui.available_width() < 700.0 { 8.0 } else { 0.0 }).show(ui, |ui| chrome::line(ui, cx));
    }
    if chrome::at_foot(ui, cx) {
        let foot = egui::Panel::bottom("ways").exact_size(56.0).resizable(false).show_separator_line(false).frame(egui::Frame::new().fill(t.ground));
        foot.show(ui, |ui| chrome::below(ui, cx));
    }
    if chrome::beside(ui, cx) { ASIDE } else { 0.0 }
}

/// Whether the first screen's picture goes on behind the ways beside it.
#[must_use]
pub const fn picture_behind(t: &Tokens) -> bool {
    matches!(t.look.picture, Picture::Pillars(_))
}

/// The ways down the left, over what the page drew there.
pub fn aside(ui: &Ui, cx: &mut Cx<'_>, corner: egui::Pos2) {
    chrome::aside(ui, cx, corner + egui::vec2(f32::from(side(ui.ctx().content_rect().width())), 26.0));
}

/// How much of a wide window the ways down its left take.
const ASIDE: f32 = 190.0;

/// The empty room at each side of a window this wide.
#[must_use]
pub const fn side(width: f32) -> i8 {
    if width >= 700.0 { tokens::PAGE * 2 } else { tokens::PAGE }
}

/// Whether the first screen shows.
fn on_home(ui: &mut Ui, cx: &Cx<'_>) -> bool {
    !first::wanted(cx) && !backup::fresh(cx) && pages::is_home(ui, cx) && !cx.snap.offline
}

/// Whether the picture of the first screen fills the window.
pub fn on_picture(ui: &mut Ui, cx: &Cx<'_>) -> bool {
    cx.has("picture") && on_home(ui, cx)
}

/// The language and the theme.
fn look(ui: &mut Ui, cx: &mut Cx<'_>) {
    let (lang, t) = (cx.lang, cx.t);
    if let Some(l) = widgets::pick(ui, &t, tr(lang, "home.lang"), &Lang::all(), lang) {
        cx.new_lang = Some(l);
    }
    ui.add_space(4.0);
    if theme_switch(ui, &t, tr(lang, "theme")).clicked() {
        cx.new_theme = Some(if t.dark { crate::ui::theme::Theme::Light } else { crate::ui::theme::Theme::Dark });
    }
}

/// The header: the sites' lockup (the N, 333's candles and name) and the ways to
/// the pages; before there is a name, the language, the theme and the manual.
fn header(ui: &mut Ui, cx: &mut Cx<'_>) {
    let (lang, t, first) = (cx.lang, cx.t, first::wanted(cx));
    let right = |ui: &mut Ui| {
        if first {
            look(ui, cx);
            manual::door(ui, cx);
        } else {
            pages::menu(ui, cx);
        }
    };
    row(ui, t.look.header, |ui| drop(crate::ui::logo::lockup(ui, &t, tr(lang, "app.name"))), right);
}

/// The settings page: the look, the modules, handing 333 on, and the expert
/// switch with the node's figures and settings behind it.
fn settings(ui: &mut Ui, cx: &mut Cx<'_>) {
    let t = cx.t;
    card(ui, &t, |ui| {
        let name = tr(cx.lang, "home.look");
        Named { name, about: "", mark: |_: &mut Ui| (), mark_wide: 0.0 }.row(ui, &t, BESIDE, |ui| look(ui, cx));
        // A look that was brought here can be taken off and put on where the theme is.
        if let Some((name, on)) = cx.worn.clone() {
            widgets::divider(ui, &t);
            let (name, about) = (say(cx.lang, "looks.row", &[&name]), say(cx.lang, "looks.row.about", &[crate::wear::KEY]));
            if setting(ui, cx, &name, &about, |ui| widgets::switch(ui, &t, Id::unique("worn"), on, true, &name).clicked()) {
                cx.ask = Some(crate::wear::Ask::On(!on));
            }
        }
    });
    if cx.has("update") {
        update::door(ui, cx);
    }
    plugins::door(ui, cx);
    pages::added(ui, cx);
    parts::at(ui, cx, "settings");
    modules::list(ui, cx);
    if pages::carried(cx) {
        pages::doors(ui, cx);
    }
    machine::door(ui, cx);
    if cx.has("expert") {
        ui.add_space(t.look.gap_card);
        expert_switch(ui, cx);
    }
    if *cx.expert {
        tools::door(ui, cx);
        expert::figures(ui, cx);
        expert::settings(ui, cx);
        parts::at(ui, cx, "expert");
    }
    if cx.has("maker") {
        maker(ui, cx);
    }
    reset::door(ui, cx);
}

/// The founder's own site.
const MAKER: &str = "https://needmoretruth.com";

/// Who made the app, and the way to the rest of what they make.
fn maker(ui: &mut Ui, cx: &Cx<'_>) {
    let (t, lang) = (cx.t, cx.lang);
    ui.add_space(t.look.gap_card);
    let pressed = card(ui, &t, |ui| {
        setting(ui, cx, tr(lang, "maker.name"), tr(lang, "maker.about"), |ui| {
            widgets::button(ui, &t, tr(lang, "maker.open"), false, true).on_hover_text(MAKER).clicked()
        })
    });
    if pressed {
        ui.ctx().open_url(egui::OpenUrl::new_tab(MAKER));
    }
}

/// The same way as a link, beside what the founder made.
fn maker_link(ui: &mut Ui, cx: &Cx<'_>) {
    ui.add_space(4.0);
    let label = RichText::new(tr(cx.lang, "maker.open")).size(cx.t.look.meta).color(cx.t.seal_ink).underline();
    ui.hyperlink_to(label, MAKER).on_hover_text(MAKER);
    ui.add_space(6.0);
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
    if let (Node::Running, Some(s)) = (&snap.node, &snap.status) {
        match s.round {
            Some(crate::status::Round::Direct) => return 8,
            None if s.held.is_some() => return 7,
            // Nothing leaves until its way is back, whoever answered a moment ago.
            Some(crate::status::Round::Soon) => return 4,
            None if matches!(s.transport, Some((_, false))) || matches!(s.vpn, Some((_, false))) => return 4,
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

/// Whether the page open now shows something that changes every second.
#[must_use]
pub fn follows_clock(ctx: &egui::Context) -> bool {
    pages::open_now(ctx) != pages::Page::Main
}

/// Whether the foot bar shows: the button of the first step, or expert settings
/// edited and not yet applied.
#[must_use]
pub fn has_foot(ui: &Ui, cx: &Cx<'_>) -> bool {
    first::has_foot(ui, cx) || (*cx.expert && expert::edited(cx))
}

/// The foot bar: going on with the first step, or Undo and Apply.
pub fn foot(ui: &mut Ui, cx: &mut Cx<'_>) {
    if first::has_foot(ui, cx) {
        first::foot(ui, cx);
    } else {
        expert::apply_bar(ui, cx);
    }
}

/// Draws the whole window into `ui`.
pub fn draw(ui: &mut Ui, cx: &mut Cx<'_>) {
    let t = cx.t;
    let whole = ui.available_width();
    // Rows of text and switches keep to a width that reads; the first screen and the header take the window's.
    let mut right = 0.0;
    // Beside the ways down the left a page begins at them, not in the middle.
    let asides = chrome::beside(ui, cx);
    let mut column = |ui: &mut Ui, most: f32, add: &mut dyn FnMut(&mut Ui)| {
        let width = whole.min(most);
        // What the manual says of a row stands beside a page of rows.
        let side = if most.is_finite() { manual::column(ui, whole, width, asides) } else { 0.0 };
        right = ui.max_rect().left() + side + width;
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 0.0;
            ui.add_space(side);
            ui.vertical(|ui| {
                ui.set_width(width);
                ui.spacing_mut().item_spacing = egui::vec2(tokens::GAP, 0.0);
                widgets::clear(ui, &t, add);
            });
        });
    };
    ui.with_layout(Layout::top_down(Align::Min), |ui| {
        ui.spacing_mut().item_spacing.y = 0.0;
        if !letters::takes(ui, cx) && !plugins::dropped(ui, cx) {
            files::dropped(ui, cx);
        }
        // A home without an identity makes one here first.
        let first = first::wanted(cx);
        if chrome::has_header(cx) {
            column(ui, f32::INFINITY, &mut |ui| header(ui, cx));
        }
        // The backup of a name just made comes before everything else.
        let made = !first && backup::fresh(cx);
        if on_home(ui, cx) {
            first::restored(ui, cx);
            home::show(ui, cx);
            parts::at(ui, cx, "home");
            return;
        }
        let most = if pages::wide(ui, cx) { t.look.page_width.max(letters::WIDTH) } else { t.look.page_width };
        column(ui, most, &mut |ui| {
            if first {
                first::show(ui, cx);
            } else if made {
                backup::made(ui, cx);
            } else {
                first::restored(ui, cx);
                pages::show(ui, cx);
            }
        });
        ui.add_space(t.look.gap_card + 8.0);
    });
    manual::side(ui, cx, right);
}
