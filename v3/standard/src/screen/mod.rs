//! The one window: the first screen (`home`), and behind it a page each for the
//! name, the believers, the connection and the settings (`pages`).

mod apart;
mod apply;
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
mod settings;
mod share;
mod table;
mod tag;
mod tools;
mod tor;
pub mod update;
mod vpn;
mod way;

use crate::catalog::{Lang, tr};
use crate::link::{Order, Snapshot};
use crate::ui::logo;
use crate::ui::look::{Hold, Picture};
use crate::ui::tokens::{self, Tokens};
use crate::ui::widgets::{self, card, row, theme_switch};
use crate::writings;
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
    /// Whether the first screen shows this node's own prayers.
    pub mine: &'a mut bool,
    /// What the first screen keeps between frames.
    pub scene: &'a mut home::Scene,
    /// The language the user picked this frame.
    pub new_lang: Option<Lang>,
    /// The theme the user chose: one of the two, or the desktop's.
    pub theme: crate::ui::theme::Theme,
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

/// A card row with a name and a control at the right, and under the name `about`,
/// the sentence that says what it is and what the control changes, if any.
/// Returns what `control` returns.
pub(crate) fn setting<R>(ui: &mut Ui, cx: &Cx<'_>, name: &str, about: &str, control: impl FnOnce(&mut Ui) -> R) -> R {
    explained(ui, cx, "", name, about, control)
}

/// [`setting`], with an "i" beside the name that opens what the manual says of
/// the row `key` (its catalogue key; no "i" where the manual has nothing).
fn explained<R>(ui: &mut Ui, cx: &Cx<'_>, key: &str, name: &str, about: &str, control: impl FnOnce(&mut Ui) -> R) -> R {
    with_mark(ui, cx, key, widgets::Item::new(name).about(about), |item, ui| item.with(ui, &cx.t, control))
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

/// A row of a list with the "i" of `key` after its name, and what it opens under the row.
fn with_mark<R>(ui: &mut Ui, cx: &Cx<'_>, key: &str, item: widgets::Item<'_>, draw: impl FnOnce(widgets::Item<'_>, &mut Ui) -> R) -> R {
    let mark = |ui: &mut Ui| manual::mark(ui, cx, key);
    let out = if marked(cx, key) > 0.0 { draw(item.mark(&mark), ui) } else { draw(item, ui) };
    manual::under(ui, cx, key);
    out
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

/// Draws what stands around the page: the line of the connection a look may have across
/// the top, and the menu, down the left or along the foot. How far from the left the page
/// begins, beside ways that are drawn over it ([`aside`]).
pub fn around(ui: &mut Ui, cx: &mut Cx<'_>) -> f32 {
    let t = cx.t;
    let bar = |height: f32| egui::Panel::top("line").exact_size(height).resizable(false).show_separator_line(false).frame(egui::Frame::new().fill(t.ground));
    if t.look.connection {
        bar(t.look.header + if ui.available_width() < 700.0 { 8.0 } else { 0.0 }).show(ui, |ui| chrome::line(ui, cx));
    }
    if chrome::at_foot(ui, cx) {
        let foot = egui::Panel::bottom("ways").exact_size(chrome::TABS).resizable(false).show_separator_line(false).frame(egui::Frame::new().fill(t.surface));
        foot.show(ui, |ui| chrome::below(ui, cx));
    }
    if chrome::strokes(ui, cx) {
        return ASIDE;
    }
    if chrome::beside(ui, cx) {
        let side = egui::Panel::left("menu").exact_size(chrome::MENU).resizable(false).show_separator_line(false).frame(egui::Frame::new().fill(t.surface));
        side.show(ui, |ui| chrome::menu(ui, cx));
    }
    0.0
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
fn on_home(ui: &Ui, cx: &Cx<'_>) -> bool {
    !first::wanted(cx) && !backup::fresh(cx) && pages::is_home(ui, cx) && !cx.snap.offline
}

/// Whether the picture of the first screen fills the window.
pub fn on_picture(ui: &Ui, cx: &Cx<'_>) -> bool {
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

/// The header before there is a name: the sites' lockup (the N, 333's candles and name),
/// the language, the theme and the manual.
fn header(ui: &mut Ui, cx: &mut Cx<'_>) {
    let (lang, t) = (cx.lang, cx.t);
    let right = |ui: &mut Ui| {
        look(ui, cx);
        manual::door(ui, cx);
        if ui.ctx().content_rect().width() >= pages::HEADED {
            pages::read_door(ui, cx);
        }
    };
    let start = |ui: &mut Ui| {
        if logo::lockup(ui, &t, tr(lang, "read.needmoretruth"), tr(lang, "app.name")) == Some(logo::Mark::Maker) {
            read::open(ui, writings::MAKER, 0);
        }
    };
    row(ui, t.look.header, start, right);
}

/// Whether the bar with the way back and the page's name is over the page.
#[must_use]
pub fn barred(ui: &Ui, cx: &Cx<'_>) -> bool {
    pages::early(ui, cx) || !chrome::before(cx) && !pages::is_home(ui, cx)
}

/// Who made the app, and the way to what is written about them.
fn maker(ui: &mut Ui, cx: &Cx<'_>) {
    let (t, lang) = (cx.t, cx.lang);
    ui.add_space(t.look.gap_card);
    let pressed = card(ui, &t, |ui| widgets::Item::new(tr(lang, "maker.name")).icon("info").about(tr(lang, "maker.about")).open(ui, &t));
    if pressed {
        read::open(ui, writings::MAKER, 0);
    }
}

/// The same way as a link, beside what the founder made.
fn maker_link(ui: &mut Ui, cx: &Cx<'_>) {
    ui.add_space(4.0);
    let label = RichText::new(tr(cx.lang, "read.needmoretruth")).size(cx.t.look.meta).color(cx.t.seal_ink).underline();
    if ui.link(label).clicked() {
        read::open(ui, writings::MAKER, 0);
    }
    ui.add_space(6.0);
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

/// Whether the foot bar shows: the button of the first step.
#[must_use]
pub fn has_foot(ui: &Ui, cx: &Cx<'_>) -> bool {
    first::has_foot(ui, cx) && !pages::early(ui, cx) || expert::has_foot(ui, cx)
}

/// The foot bar: going on with the first step, or what was changed in the node's values.
pub fn foot(ui: &mut Ui, cx: &mut Cx<'_>) {
    if first::has_foot(ui, cx) {
        first::foot(ui, cx);
    } else {
        apply::foot(ui, cx);
    }
}

/// How far from the left a column `width` wide begins in the `whole` room: at `seat`, where
/// the page has one, or where the manual beside it leaves it.
fn placed(ui: &Ui, [whole, width]: [f32; 2], seat: Option<f32>, asides: bool) -> f32 {
    match seat {
        Some(left) => manual::column(ui, width, width, true) + left - ui.max_rect().left(),
        None => manual::column(ui, whole, width, asides),
    }
}

/// Gives a file let go of over the window to who takes it.
fn dropped(ui: &mut Ui, cx: &mut Cx<'_>) {
    if !letters::takes(ui, cx) && !plugins::dropped(ui, cx) {
        files::dropped(ui, cx);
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
    // A home without an identity makes one here first, once what is read meanwhile is closed.
    let early = pages::early(ui, cx);
    let first = first::wanted(cx) && !early;
    // The backup of a name just made comes before everything else.
    let made = !first && !early && backup::fresh(cx);
    let asked = first || made;
    let seat = if asked { first::seat(ui, &t) } else { None };
    let mut column = |ui: &mut Ui, most: f32, add: &mut dyn FnMut(&mut Ui)| {
        let width = whole.min(most);
        // What the manual says of a row stands beside a page of rows.
        let side = if most.is_finite() { placed(ui, [whole, width], seat, asides) } else { 0.0 };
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
        dropped(ui, cx);
        if (made || chrome::has_header(cx)) && !early {
            column(ui, f32::INFINITY, &mut |ui| header(ui, cx));
        }
        if on_home(ui, cx) {
            first::restored(ui, cx);
            home::show(ui, cx);
            parts::at(ui, cx, "home");
            return;
        }
        // What comes before the pages is read from its top to its end.
        let most = if asked { t.look.page_width } else { pages::widest(ui, cx) };
        column(ui, most, &mut |ui| {
            if first {
                first::show(ui, cx);
                pages::read_row(ui, cx);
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
