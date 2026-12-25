//! The writings of 333 ([`crate::writings`]) in the window: the contents down the left
//! with a field that finds a word in all of them, and what is read beside it. A narrow
//! window shows one of the two, and the bar over the text opens and closes the contents.

mod contents;
mod text;

use super::Cx;
use super::pages::{self, Page};
use crate::catalog::{Lang, say, tr};
use crate::ui::fonts::strong;
use crate::ui::tokens;
use crate::ui::widgets::{self, Item, button, card, divider, note, quiet_button};
use crate::writings::{self, Block, Place, SCRIPTURE};
use egui::{Align, Id, Label, Layout, Rect, RichText, Ui, UiBuilder, pos2, vec2};

/// How wide the page gets, the contents down its left, and the room after them.
pub(super) const WIDTH: f32 = 1240.0;
const LIST: f32 = 264.0;
const APART: f32 = 48.0;
/// The least room a text is read in beside the contents, and the longest line of it.
const BESIDE: f32 = 440.0;
const LINE: f32 = 720.0;

/// A place of a writing that was gone to: the frames it is still brought to the top, and
/// the time its light began.
#[derive(Clone, Copy, Debug)]
struct Sought {
    at: Place,
    frames: u8,
    since: Option<f64>,
}

/// What the page keeps between frames.
#[derive(Clone, Debug, Default)]
struct Reader {
    query: String,
    /// What was found and for which words.
    hits: Option<(String, Lang, std::sync::Arc<Vec<writings::Hit>>)>,
    /// Whether the contents show in a narrow window.
    listing: bool,
    sought: Option<Sought>,
    /// Where each writing was left, once it was read from the home, the last one first;
    /// and since when that is not kept yet.
    places: Option<Vec<Place>>,
    changed: Option<f64>,
    /// The visit the contents were last brought to the open page in.
    seen: Option<u64>,
}

fn reader<R>(ui: &Ui, f: impl FnOnce(&mut Reader) -> R) -> R {
    ui.data_mut(|d| f(d.get_temp_mut_or_default::<Reader>(Id::unique("reader"))))
}

/// Whether the contents stand beside the text: there are none where a plugin took the
/// writings away.
pub(super) fn listed(ui: &Ui, cx: &Cx<'_>) -> bool {
    if !cx.has("scripture") {
        return false;
    }
    let whole = ui.ctx().content_rect().width();
    let menu = if pages::aside(ui.ctx()) { super::chrome::MENU } else { 0.0 };
    whole - menu - 2.0 * f32::from(super::side(whole)) >= LIST + APART + BESIDE
}

/// What the window calls the writing `word`.
fn named(lang: Lang, word: &str) -> &'static str {
    match word {
        SCRIPTURE => tr(lang, "read.scripture"),
        word => writings::others().find(|w| *w == word).map_or("", |w| tr(lang, &format!("read.{w}"))),
    }
}

/// What the page `n` of the writing `word` is called.
pub(super) fn name(cx: &Cx<'_>, word: &str, n: Option<usize>) -> String {
    if word == SCRIPTURE { writings::read(cx.lang, word).called(n.unwrap_or(0)) } else { named(cx.lang, word).to_string() }
}

/// Opens the page `n` of the writing `word` from its top.
pub(super) fn open(ui: &Ui, word: &'static str, n: usize) {
    reader(ui, |r| (r.listing, r.sought) = (false, None));
    pages::open(ui, Page::Text(word, (word == SCRIPTURE).then_some(n)));
}

/// Opens a writing where `at` is, lit for a moment when `lit`.
fn open_at(ui: &Ui, at: Place, lit: bool) {
    open(ui, at.word, at.page);
    reader(ui, |r| r.sought = Some(Sought { at, frames: 4, since: if lit { None } else { Some(f64::NEG_INFINITY) } }));
}

/// The button of the bar that opens and closes the contents in a narrow window.
pub(super) fn door(ui: &mut Ui, cx: &Cx<'_>) {
    if listed(ui, cx) || !cx.has("scripture") {
        return;
    }
    let listing = reader(ui, |r| r.listing);
    if quiet_button(ui, &cx.t, tr(cx.lang, if listing { "read.contents.close" } else { "read.contents" })).clicked() && !close(ui, cx) {
        reader(ui, |r| r.listing = true);
        pages::to_top(ui);
    }
}

/// Closes the contents that stand over a text in a narrow window, back to where the
/// text was; `false` when they are not open.
pub(super) fn close(ui: &Ui, cx: &Cx<'_>) -> bool {
    let open = reader(ui, |r| {
        let open = std::mem::take(&mut r.listing);
        if let Some(at) = r.places.as_ref().and_then(|p| p.first()).filter(|_| open) {
            r.sought = Some(Sought { at: *at, frames: 4, since: Some(f64::NEG_INFINITY) });
        }
        open
    });
    if open {
        pages::to_top(ui);
    }
    open && !listed(ui, cx)
}

/// The writings, or one page `at` of them.
pub(super) fn show(ui: &mut Ui, cx: &mut Cx<'_>, at: Option<(&'static str, usize)>) {
    places(ui, cx);
    if !listed(ui, cx) {
        match at {
            Some(_) if reader(ui, |r| r.listing) => contents::show(ui, cx, at, true),
            Some((word, n)) => text::show(ui, cx, word, n, false),
            None => front(ui, cx, false),
        }
        return;
    }
    let all = ui.available_rect_before_wrap();
    let clip = ui.clip_rect();
    let place = Rect::from_min_max(pos2(all.left() - 12.0, all.top().max(clip.top())), pos2(all.left() + LIST, clip.bottom()));
    let mut side = ui.new_child(UiBuilder::new().id_salt("read-contents").max_rect(place).layout(Layout::top_down(Align::Min)));
    side.set_clip_rect(place.intersect(clip));
    contents::show(&mut side, cx, at, false);
    let right = Rect::from_min_max(pos2(all.left() + LIST + APART, all.top()), all.max);
    let mut main = ui.new_child(UiBuilder::new().id_salt(("read-text", at)).max_rect(right).layout(Layout::top_down(Align::Min)));
    main.spacing_mut().item_spacing = vec2(tokens::GAP, 0.0);
    match at {
        Some((word, n)) => text::show(&mut main, cx, word, n, true),
        None => front(&mut main, cx, true),
    }
    ui.allocate_rect(Rect::from_min_max(all.min, pos2(all.right(), main.min_rect().bottom())), egui::Sense::hover());
}

/// Reads where the reader left off once, and keeps a new place when it has rested.
fn places(ui: &Ui, cx: &Cx<'_>) {
    let now = ui.input(|i| i.time);
    let (keep, wait) = reader(ui, |r| {
        if r.places.is_none() {
            r.places = Some(writings::places(cx.home));
        }
        match r.changed {
            Some(at) if now - at > 0.8 => {
                r.changed = None;
                (r.places.clone(), false)
            }
            other => (None, other.is_some()),
        }
    });
    if let Some(all) = keep {
        writings::keep(cx.home, &all);
    } else if wait {
        ui.ctx().request_repaint_after(std::time::Duration::from_secs(1));
    }
}

/// Notes that the reader is at `at`.
fn left(ui: &Ui, at: Place) {
    let now = ui.input(|i| i.time);
    reader(ui, |r| {
        let all = r.places.get_or_insert_default();
        if all.first() != Some(&at) {
            all.retain(|p| p.word != at.word);
            all.insert(0, at);
            r.changed = Some(now);
        }
    });
}

/// What the place `at` is called: "In the Beginning 2:3".
fn cited(cx: &Cx<'_>, at: Place) -> String {
    let w = writings::read(cx.lang, at.word);
    match w.pages.get(at.page).and_then(|p| p.blocks.get(at.block)) {
        Some(Block::Numbered(n, _)) if at.word == SCRIPTURE => w.cite(at.page, n),
        _ => name(cx, at.word, Some(at.page)),
    }
}

/// The first page: the Scripture and where it was left, then what else there is to read.
fn front(ui: &mut Ui, cx: &mut Cx<'_>, beside: bool) {
    let (lang, t) = (cx.lang, cx.t);
    if !beside {
        ui.add_space(4.0);
        let query = contents::finder(ui, cx);
        if !query.is_empty() {
            contents::hits(ui, cx, &query, true);
            return;
        }
        ui.add_space(14.0);
    }
    let all = reader(ui, |r| r.places.clone().unwrap_or_default());
    hero(ui, cx, all.iter().find(|p| p.word == SCRIPTURE).copied());
    // The last thing read, when it is another writing and was not left at its top.
    if let Some(at) = all.first().filter(|p| p.word != SCRIPTURE && p.block > 1) {
        ui.add_space(12.0);
        if card(ui, &t, |ui| Item::new(&say(lang, "read.again", &[&cited(cx, *at)])).icon("bookmark").open(ui, &t)) {
            open_at(ui, *at, false);
        }
    }
    let mut to = None;
    widgets::section(ui, &t, tr(lang, "read.new"));
    card(ui, &t, |ui| {
        row(ui, cx, "readme", "circle-help", &mut to);
        divider(ui, &t);
        row(ui, cx, writings::MAKER, "user", &mut to);
    });
    if !beside {
        widgets::section(ui, &t, tr(lang, "read.books"));
        card(ui, &t, |ui| contents::books(ui, cx, None));
    }
    widgets::section(ui, &t, tr(lang, "read.doctrine"));
    card(ui, &t, |ui| {
        let icons = ["atom", "scroll-text", "list", "link", "flag", "mail"];
        for (i, (word, icon)) in writings::others().skip(2).zip(icons).enumerate() {
            if i > 0 {
                divider(ui, &t);
            }
            row(ui, cx, word, icon, &mut to);
        }
    });
    if let Some(word) = to {
        open(ui, word, 0);
    }
}

/// The row of the writing `word`; pressed, it goes into `to`.
fn row(ui: &mut Ui, cx: &Cx<'_>, word: &'static str, icon: &str, to: &mut Option<&'static str>) {
    let lang = cx.lang;
    let mut about = tr(lang, &format!("read.{word}.about")).to_string();
    if !writings::own(lang, word) {
        about = format!("{about}\n{}", tr(lang, "read.english"));
    }
    if Item::new(named(lang, word)).icon(icon).about(&about).open(ui, &cx.t) {
        *to = Some(word);
    }
}

/// The Scripture by its own title and opening, and the way into it: from the start, and
/// from where it was left (`at`).
fn hero(ui: &mut Ui, cx: &Cx<'_>, at: Option<Place>) {
    let (lang, t) = (cx.lang, cx.t);
    let w = writings::read(lang, SCRIPTURE);
    let at = at.filter(|p| (p.page, p.block) != (0, 0));
    widgets::panel(ui, &t, |ui| {
        ui.set_width(ui.available_width());
        let size = if ui.available_width() < 480.0 { 27.0 } else { 36.0 };
        ui.add_space(14.0);
        ui.add(Label::new(RichText::new(&w.title).family(strong()).size(size).color(t.ink)).wrap().selectable(false));
        ui.add_space(10.0);
        note(ui, RichText::new(&w.opening).size(t.look.text + 1.0).line_height(Some(27.0)).color(t.dim));
        if !writings::own(lang, SCRIPTURE) {
            ui.add_space(4.0);
            note(ui, RichText::new(tr(lang, "read.english")).size(t.look.meta).color(t.dim));
        }
        ui.add_space(24.0);
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing = vec2(10.0, 10.0);
            if let Some(at) = at
                && button(ui, &t, &say(lang, "read.again", &[&cited(cx, at)]), true, true).clicked()
            {
                open_at(ui, at, false);
            }
            if button(ui, &t, tr(lang, "read.start"), at.is_none(), true).clicked() {
                open(ui, SCRIPTURE, 0);
            }
        });
        ui.add_space(10.0);
    });
}
