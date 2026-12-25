//! The manual ([`crate::manual`]) in the window: the "i" beside a row's name,
//! the short explanation it opens, and the manual itself.
//!
//! The short one stands beside the page where the window has the room, level
//! with its row, and under its row where it has not, so what the user was
//! looking at stays in sight. The manual takes the window, with its contents
//! and a search; the way back leaves the page where it was, since each has its
//! own scroll.

use super::Cx;
use super::figures;
use super::settings::{self, Group};
use crate::catalog::{Lang, tr};
use crate::manual::{self, Block, Page, Section, Span};
use crate::ui::fonts::{medium, strong};
use crate::ui::tokens::{self, Tokens};
use crate::ui::widgets::{self, button, card, divider, info, quiet_button};
use egui::text::{LayoutJob, TextFormat};
use egui::{
    Align, Context, CornerRadius, FontFamily, FontId, Frame, Id, Key, Label, Margin, Modifiers, Rect, RichText, ScrollArea, Sense, Stroke, Ui, UiBuilder,
};
use egui::{pos2, vec2};

/// How wide the short explanation is beside the page, and how far from it.
const SIDE: f32 = 340.0;
const APART: f32 = 24.0;
/// The manual's contents beside its text, and the least window that has both.
const CONTENTS: f32 = 256.0;
const BOTH: f32 = 860.0;
/// The longest line of the manual, so it stays easy to read.
const LINE: f32 = 660.0;

/// The size of text and the height of its lines: in the short explanation, in the manual.
const SMALL: (f32, f32) = (15.0, 24.0);
const LARGE: (f32, f32) = (17.0, 29.0);

/// The row whose explanation is open, by its catalogue key, and where it was
/// drawn last: the frame and its rectangle.
#[derive(Clone, Debug, PartialEq)]
struct Open {
    key: String,
    seen: u64,
    row: Rect,
    /// The user has just pressed it.
    fresh: bool,
}

/// One place in the manual: a page and a section, or the contents.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct At {
    page: Option<usize>,
    section: usize,
    /// Counts the visits, so each has a scroll of its own.
    visit: u64,
    /// Frames left in which the section is brought to the top.
    seek: u8,
}

/// The manual while it is open: where the reader has been, the last last.
#[derive(Clone, Debug, Default)]
struct Reader {
    been: Vec<At>,
    visits: u64,
    query: String,
}

fn open_id() -> Id {
    Id::unique("manual-open")
}

fn reader_id() -> Id {
    Id::unique("manual-reader")
}

fn opened(ctx: &Context) -> Option<Open> {
    ctx.data(|d| d.get_temp(open_id()))
}

/// The "i" beside the name of the row `key`; nothing where the manual has none.
pub(super) fn mark(ui: &mut Ui, cx: &Cx<'_>, key: &str) {
    if manual::find(cx.lang, key).is_none() {
        return;
    }
    let was = opened(ui.ctx()).filter(|o| o.key == key);
    // The row's own words name it to who cannot see it.
    let name = format!("{}: {}", tr(cx.lang, key), tr(cx.lang, "info"));
    let r = info(ui, &cx.t, Id::unique(("i", key)), was.is_some(), &name);
    let seen = ui.ctx().cumulative_frame_nr();
    if r.clicked() {
        ui.data_mut(|d| {
            if was.is_some() {
                d.remove::<Open>(open_id());
            } else {
                d.insert_temp(open_id(), Open { key: key.to_string(), seen, row: r.rect, fresh: true });
            }
        });
        ui.ctx().request_repaint();
    } else if let Some(o) = was {
        ui.data_mut(|d| d.insert_temp(open_id(), Open { seen, row: r.rect, ..o }));
    }
}

/// Whether the window has room for the explanation beside a page `column` wide.
fn beside(available: f32, column: f32) -> bool {
    available >= column + APART + SIDE
}

fn beside_id() -> Id {
    Id::unique("manual-beside")
}

/// How far from the left the page's column starts in `available`: in the middle,
/// or a little to the left while an explanation stands beside it that would not
/// fit otherwise.
pub(super) fn column(ui: &Ui, available: f32, width: f32, from_left: bool) -> f32 {
    let middle = if from_left { 0.0 } else { ((available - width) / 2.0).max(0.0) };
    let room = beside(available, width);
    ui.data_mut(|d| d.insert_temp(beside_id(), room));
    let open = room && opened(ui.ctx()).is_some();
    let moved = ui.ctx().animate_bool(Id::unique("manual-moved"), open);
    let left = middle.min(available - width - APART - SIDE).max(0.0);
    middle + (left - middle) * if room { moved } else { 0.0 }
}

/// The explanation under the row `key`, while it is open and has no room beside the page.
pub(super) fn under(ui: &mut Ui, cx: &Cx<'_>, key: &str) {
    if ui.data(|d| d.get_temp::<bool>(beside_id())).unwrap_or(false) {
        return;
    }
    let Some(o) = opened(ui.ctx()).filter(|o| o.key == key) else { return };
    let t = cx.t;
    let shown = ui.scope(|ui| {
        widgets::boxed(ui, &t, t.look.knob, [t.ground, t.edge], Margin::same(16), false, |ui| {
            ui.set_width(ui.available_width());
            short(ui, cx, key);
        });
    });
    if o.fresh {
        // Pressed low in the window it opens past the fold: as much as fits comes up.
        ui.scroll_to_rect(shown.response.rect.expand(12.0), None);
        ui.data_mut(|d| d.insert_temp(open_id(), Open { fresh: false, ..o }));
    }
    ui.add_space(16.0);
}

/// The explanation beside the page, whose column ends at `right`.
pub(super) fn side(ui: &mut Ui, cx: &Cx<'_>, right: f32) {
    let Some(o) = opened(ui.ctx()) else { return };
    // Its row is on this page no more: the page changed under it.
    if o.seen + 1 < ui.ctx().cumulative_frame_nr() || ui.input_mut(|i| i.consume_key(Modifiers::NONE, Key::Escape)) {
        ui.data_mut(|d| d.remove::<Open>(open_id()));
        return;
    }
    if !ui.data(|d| d.get_temp::<bool>(beside_id())).unwrap_or(false) {
        return;
    }
    let t = cx.t;
    let tall_id = Id::unique(("manual-tall", &o.key));
    let tall: f32 = ui.data(|d| d.get_temp(tall_id)).unwrap_or(0.0);
    // Level with its row, and moved only as far as keeps it whole in the window.
    let clip = ui.clip_rect();
    let lowest = clip.bottom() - tall - 20.0;
    let top = (o.row.top() - 18.0).min(lowest).max(clip.top() + 20.0);
    let place = Rect::from_min_size(pos2(right + APART, top), vec2(SIDE, tall.max(40.0)));
    let mut child = ui.new_child(UiBuilder::new().id_salt("manual-side").max_rect(place));
    widgets::panel(&mut child, &t, |ui| {
        ui.spacing_mut().item_spacing.y = 0.0;
        ui.add(Label::new(RichText::new(tr(cx.lang, &o.key)).family(strong()).size(t.look.section).color(t.ink)).wrap().selectable(false));
        ui.add_space(12.0);
        short(ui, cx, &o.key);
    });
    let now = child.min_rect().height();
    if (now - tall).abs() > 0.5 {
        ui.data_mut(|d| d.insert_temp(tall_id, now));
        ui.ctx().request_repaint();
    }
}

/// The short explanation of the row `key`, and the way into the manual.
fn short(ui: &mut Ui, cx: &Cx<'_>, key: &str) {
    let Some((page, section)) = manual::find(cx.lang, key) else { return };
    let all = manual::pages(cx.lang);
    let Some(s) = all.get(page).and_then(|p| p.sections.get(section)) else { return };
    ui.spacing_mut().item_spacing.y = 0.0;
    let to = blocks(ui, cx, &s.brief, SMALL);
    ui.add_space(6.0);
    if button(ui, &cx.t, tr(cx.lang, "manual.more"), false, true).clicked() {
        go(ui.ctx(), Some(page), section);
    }
    follow(ui.ctx(), cx.lang, to);
}

/// Opens the manual at a page and section, or at its contents; a page opened
/// from another keeps the way back to it.
pub(super) fn go(ctx: &Context, page: Option<usize>, section: usize) {
    ctx.data_mut(|d| {
        let r = d.get_temp_mut_or_default::<Reader>(reader_id());
        r.visits += 1;
        r.been.push(At { page, section, visit: r.visits, seek: if section > 0 { 3 } else { 0 } });
    });
    ctx.request_repaint();
}

/// Opens where a pressed link leads: a page, or the web.
fn follow(ctx: &Context, lang: Lang, to: Option<String>) {
    let Some(to) = to else { return };
    match manual::linked(lang, &to) {
        Some(p) => go(ctx, Some(p), 0),
        None => ctx.open_url(egui::OpenUrl::new_tab(to)),
    }
}

/// Opens the manual at what it says of the row `key`.
pub(super) fn open_key(ctx: &Context, lang: Lang, key: &str) {
    if let Some((page, section)) = manual::find(lang, key) {
        go(ctx, Some(page), section);
    }
}

/// Opens the manual at the page `id` (`--manual connection`), or at its contents.
pub fn open_at(ctx: &Context, id: &str) {
    go(ctx, manual::linked(Lang::En, &format!("{id}.md")), 0);
}

/// Whether the manual has the window.
#[must_use]
pub fn reading(ctx: &Context) -> bool {
    ctx.data(|d| d.get_temp::<Reader>(reader_id())).is_some_and(|r| !r.been.is_empty())
}

/// The way into the manual from the header.
pub(super) fn door(ui: &mut Ui, cx: &Cx<'_>) {
    let (lang, t) = (cx.lang, cx.t);
    if reading(ui.ctx()) || !cx.has("manual") {
        return;
    }
    if quiet_button(ui, &t, tr(lang, "manual.title")).clicked() {
        go(ui.ctx(), None, 0);
    }
}

/// Whether what it says of a row stands open beside the page.
pub(super) fn explains(ctx: &Context) -> bool {
    opened(ctx).is_some()
}

/// Shuts the manual, for a page of the header.
pub(super) fn leave(ctx: &Context) {
    if reading(ctx) {
        back(ctx, true);
    }
}

/// Goes back one page, or out of the manual (`all`: out at once).
fn back(ctx: &Context, all: bool) {
    ctx.data_mut(|d| {
        let r = d.get_temp_mut_or_default::<Reader>(reader_id());
        r.been.pop();
        if all {
            r.been.clear();
        }
        if r.been.is_empty() {
            r.query.clear();
        }
    });
    ctx.request_repaint();
}

/// The manual, across the window.
pub fn window(ui: &mut Ui, cx: &mut Cx<'_>) {
    let ctx = ui.ctx().clone();
    let gone = ctx.input_mut(|i| {
        i.consume_key(Modifiers::NONE, Key::Escape) || i.consume_key(Modifiers::ALT, Key::ArrowLeft) || i.pointer.button_clicked(egui::PointerButton::Extra1)
    });
    if gone {
        back(&ctx, false);
    }
    let Some(r) = ctx.data(|d| d.get_temp::<Reader>(reader_id())) else { return };
    let Some(at) = r.been.last().copied() else { return };
    ui.spacing_mut().item_spacing.y = 0.0;
    let edge = f32::from(tokens::PAGE);
    // Beside the ways down the left it begins where every page does.
    let begin = super::chrome::beside(ui, cx).then(|| f32::from(super::side(ctx.content_rect().width())));
    let room = ui.available_width() - begin.unwrap_or(edge) - edge;
    if room >= if begin.is_some() { BOTH - 20.0 } else { BOTH } {
        let whole = (CONTENTS + 56.0 + LINE).min(room);
        let left = ui.max_rect().left() + begin.unwrap_or((ui.available_width() - whole) / 2.0);
        let bottom = ui.max_rect().bottom();
        out(ui, cx, at, true);
        let under = ui.cursor().top();
        let list = Rect::from_min_max(pos2(left - 12.0, under), pos2(left + CONTENTS, bottom));
        let text = Rect::from_min_max(pos2(left + CONTENTS + 56.0, under), pos2(left + whole, bottom));
        let mut side = ui.new_child(UiBuilder::new().id_salt("manual-list").max_rect(list));
        // The field stands still over what it found.
        let sides = Frame::new().inner_margin(Margin { left: 12, right: 12, top: 0, bottom: 0 });
        sides.show(&mut side, |ui| finder(ui, cx));
        scroll(&mut side, "contents", |ui| {
            sides.show(ui, |ui| contents(ui, cx, at, false));
        });
        let mut main = ui.new_child(UiBuilder::new().id_salt("manual-text").max_rect(text));
        scroll(&mut main, ("page", at.visit), |ui| page(ui, cx, at, true));
    } else {
        let side = super::side(ctx.content_rect().width());
        let sides = Frame::new().inner_margin(Margin { left: side, right: side, top: 0, bottom: 0 });
        out(ui, cx, at, false);
        if at.page.is_none() {
            sides.show(ui, |ui| finder(ui, cx));
        }
        scroll(ui, ("page", at.visit), |ui| {
            sides.show(ui, |ui| page(ui, cx, at, false));
        });
    }
}

fn scroll(ui: &mut Ui, salt: impl std::hash::Hash + std::fmt::Debug, add: impl FnOnce(&mut Ui)) {
    ScrollArea::vertical().id_salt(salt).auto_shrink(false).show(ui, |ui| {
        ui.spacing_mut().item_spacing.y = 0.0;
        add(ui);
    });
}

/// The bar of every page: the way back, and to the contents where they are not beside it.
fn out(ui: &mut Ui, cx: &Cx<'_>, at: At, listed: bool) {
    let mut contents = false;
    let right = |ui: &mut Ui, cx: &Cx<'_>| {
        contents = !listed && at.page.is_some() && quiet_button(ui, &cx.t, tr(cx.lang, "manual.contents")).clicked();
    };
    if super::pages::bar_with(ui, cx, tr(cx.lang, "manual.title"), |_, _| (), right) {
        back(ui.ctx(), false);
    }
    if contents {
        go(ui.ctx(), None, 0);
    }
}

/// The page (`listed`: its contents stand beside it).
fn page(ui: &mut Ui, cx: &mut Cx<'_>, at: At, listed: bool) {
    ui.add_space(4.0);
    let shown = if listed { Some(at.page.unwrap_or(0)) } else { at.page };
    match shown {
        Some(p) => text(ui, cx, p, at),
        None => contents(ui, cx, at, true),
    }
    ui.add_space(cx.t.look.gap_card * 2.0);
}

/// The page's sections, and the pages before and after it.
fn text(ui: &mut Ui, cx: &Cx<'_>, n: usize, at: At) {
    let (lang, t) = (cx.lang, cx.t);
    let all = manual::pages(lang);
    let Some(p) = all.get(n) else { return };
    ui.set_max_width(ui.available_width().min(LINE));
    let mut to = None;
    for (i, s) in p.sections.iter().enumerate() {
        let size = if i == 0 { t.look.page_title } else { t.look.hero };
        ui.add_space(if i == 0 { 4.0 } else { 44.0 });
        let head = ui.add(Label::new(RichText::new(&s.title).family(strong()).size(size).color(t.ink)).wrap());
        if i == at.section && at.seek > 0 {
            ui.scroll_to_rect_animation(head.rect.expand2(vec2(0.0, 20.0)), Some(Align::TOP), egui::style::ScrollAnimation::none());
            sought(ui.ctx());
        }
        ui.add_space(if i == 0 { 18.0 } else { 14.0 });
        to = blocks(ui, cx, &s.brief, LARGE).or(to);
        to = blocks(ui, cx, &s.more, LARGE).or(to);
    }
    follow(ui.ctx(), lang, to);
    ui.add_space(28.0);
    divider(ui, &t);
    ui.add_space(12.0);
    for (i, key) in [(n.checked_sub(1), "read.before"), (Some(n + 1), "read.next")] {
        if let Some((i, p)) = i.and_then(|i| Some((i, all.get(i)?)))
            && quiet_button(ui, &t, &crate::catalog::say(lang, key, &[p.title()])).clicked()
        {
            go(ui.ctx(), Some(i), 0);
        }
    }
}

/// One frame fewer in which the section is sought: the page's height is known
/// from its first frame on, and its place settles by the next.
fn sought(ctx: &Context) {
    ctx.data_mut(|d| {
        if let Some(a) = d.get_temp_mut_or_default::<Reader>(reader_id()).been.last_mut() {
            a.seek = a.seek.saturating_sub(1);
        }
    });
    ctx.request_repaint();
}

/// The field that searches the manual.
fn finder(ui: &mut Ui, cx: &Cx<'_>) {
    ui.add_space(8.0);
    let mut query = ui.data(|d| d.get_temp::<Reader>(reader_id())).unwrap_or_default().query;
    let width = ui.available_width().min(LINE);
    if widgets::search(ui, &cx.t, Id::unique("manual-search"), &mut query, tr(cx.lang, "manual.search"), width).changed() {
        ui.data_mut(|d| d.get_temp_mut_or_default::<Reader>(reader_id()).query.clone_from(&query));
    }
    ui.add_space(8.0);
}

/// The contents: the pages by their part, or what the search found. `whole` when they are
/// the page, not a column beside it.
fn contents(ui: &mut Ui, cx: &mut Cx<'_>, at: At, whole: bool) {
    let (lang, t) = (cx.lang, cx.t);
    let query = ui.data(|d| d.get_temp::<Reader>(reader_id())).unwrap_or_default().query;
    if !query.trim().is_empty() {
        ui.scope(|ui| {
            ui.set_max_width(ui.available_width().min(LINE));
            found(ui, cx, &query, whole);
        });
        return;
    }
    if whole {
        parts(ui, cx);
        return;
    }
    let all = manual::pages(lang);
    let mut part = "";
    for (i, p) in all.iter().enumerate() {
        if p.part != part {
            part = &p.part;
            ui.add_space(24.0);
            ui.add(Label::new(RichText::new(p.part_in(lang)).size(t.look.meta).color(t.faint)).selectable(false));
            ui.add_space(6.0);
        }
        let here = at.page.unwrap_or(0) == i;
        if entry(ui, &t, p.title(), here) {
            go(ui.ctx(), Some(i), 0);
        }
        if here {
            inside(ui, &t, p, i);
        }
    }
}

/// The parts of the manual where the contents are the page: a card for each, side by
/// side where there is room, the next one always in the shorter column.
fn parts(ui: &mut Ui, cx: &Cx<'_>) {
    let (lang, t) = (cx.lang, cx.t);
    let pages = manual::pages(lang);
    let all: Vec<(usize, &Page)> = pages.iter().enumerate().collect();
    let groups: Vec<_> = all.chunk_by(|a, b| a.1.part == b.1.part).collect();
    let two = ui.available_width() >= 640.0;
    let wide = if two { (ui.available_width() - 20.0) / 2.0 } else { ui.available_width() };
    let (left, top) = (ui.cursor().left(), ui.cursor().top());
    let mut tall = (0.0_f32, 0.0_f32);
    for group in groups {
        let Some((first, page)) = group.first() else { continue };
        let second = two && tall.1 < tall.0;
        let (x, column) = if second { (wide + 20.0, &mut tall.1) } else { (0.0, &mut tall.0) };
        let place = Rect::from_min_size(pos2(left + x, top + *column), vec2(wide, f32::INFINITY));
        let mut ui = ui.new_child(UiBuilder::new().id_salt(("manual-part", first)).max_rect(place));
        ui.spacing_mut().item_spacing.y = 0.0;
        widgets::section(&mut ui, &t, page.part_in(lang));
        card(&mut ui, &t, |ui| {
            for (i, (page, p)) in group.iter().enumerate() {
                if i > 0 {
                    divider(ui, &t);
                }
                if widgets::Item::new(p.title()).open(ui, &t) {
                    go(ui.ctx(), Some(*page), 0);
                }
            }
        });
        *column += ui.min_rect().height();
    }
    ui.allocate_space(vec2(ui.available_width(), tall.0.max(tall.1)));
}

/// The open page's sections under its line in the contents.
fn inside(ui: &mut Ui, t: &Tokens, p: &Page, page: usize) {
    for (i, s) in p.sections.iter().enumerate().skip(1) {
        let g = ui.painter().layout(s.title.clone(), FontId::new(t.look.label, FontFamily::Proportional), t.dim, ui.available_width() - 28.0);
        let (rect, r) = ui.allocate_exact_size(vec2(ui.available_width(), g.size().y + 14.0), Sense::click());
        let ink = if r.hovered() || r.has_focus() { t.seal_ink } else { t.dim };
        ui.painter().galley_with_override_text_color(pos2(rect.left() + 16.0, rect.center().y - g.size().y / 2.0), g, ink);
        r.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Link, true, &s.title));
        if r.on_hover_cursor(egui::CursorIcon::PointingHand).clicked() {
            go(ui.ctx(), Some(page), i);
        }
    }
    ui.add_space(6.0);
}

/// A line of the contents. Pressed: `true`.
fn entry(ui: &mut Ui, t: &Tokens, name: &str, here: bool) -> bool {
    let (rect, r) = ui.allocate_exact_size(vec2(ui.available_width(), 38.0), Sense::click());
    let out = rect.expand2(vec2(12.0, 0.0));
    if here || r.hovered() {
        t.look.small.fill(ui.painter(), out, t.raised);
    }
    if r.has_focus() {
        t.look.small.line(ui.painter(), out, Stroke::new(2.0, t.ring), egui::StrokeKind::Inside);
    }
    let font = FontId::new(t.look.text, if here { strong() } else { FontFamily::Proportional });
    let g = ui.painter().layout_no_wrap(name.into(), font, t.ink);
    ui.painter().galley(pos2(rect.left(), rect.center().y - g.size().y / 2.0), g, t.ink);
    r.widget_info(|| egui::WidgetInfo::selected(egui::Role::Link, true, here, name));
    r.on_hover_cursor(egui::CursorIcon::PointingHand).clicked()
}

/// The pages of the menu the search knows, by their names there.
const MENU: [(super::pages::Page, &str); 6] = [
    (super::pages::Page::Read, "menu.read"),
    (super::pages::Page::Plugins, "plugins.title"),
    (super::pages::Page::Letters, "letters.title"),
    (super::pages::Page::Believers, "home.believers"),
    (super::pages::Page::Nodes, "nodes.title"),
    (super::pages::Page::Settings, "home.settings"),
];

/// Where a line of the search leads out of the manual.
#[derive(Clone, Copy)]
enum Door {
    /// A page of the menu.
    Menu(super::pages::Page),
    /// A writing beside the Scripture.
    Writing(&'static str),
    /// Where something is set.
    Set(Group, &'static str),
}

/// What of the window itself is called `query`: its name, the line under it, and the way.
fn doors(cx: &Cx<'_>, query: &str) -> Vec<(String, String, Door)> {
    let lang = cx.lang;
    let mut out = Vec::new();
    // Before there is a name only the writings can be opened.
    let begun = !super::chrome::before(cx);
    for (page, key) in MENU {
        if (begun || page == super::pages::Page::Read) && super::pages::there(cx, page) && settings::answered(lang, key, query) {
            out.push((tr(lang, key).to_string(), String::new(), Door::Menu(page)));
        }
    }
    if cx.has("scripture") {
        for word in crate::writings::others() {
            let key = format!("read.{word}");
            if settings::answered(lang, &key, query) {
                out.push((tr(lang, &key).to_string(), tr(lang, "menu.read").to_string(), Door::Writing(word)));
            }
        }
    }
    for (key, group) in if begun { settings::known(cx, query) } else { Vec::new() } {
        let (name, of) = (tr(lang, key), tr(lang, group.name()));
        let under = if name == of { tr(lang, "home.settings").to_string() } else { format!("{} > {of}", tr(lang, "home.settings")) };
        out.push((name.to_string(), under, Door::Set(group, key)));
    }
    out
}

/// The ways out of the manual to what is itself called `query`: who looks for the Scripture
/// wants to read it.
fn ways(ui: &mut Ui, cx: &mut Cx<'_>, all: Vec<(String, String, Door)>) {
    let (lang, t) = (cx.lang, cx.t);
    if all.is_empty() {
        return;
    }
    let mut to = None;
    widgets::section(ui, &t, tr(lang, "manual.go"));
    card(ui, &t, |ui| {
        for (i, (name, under, door)) in all.iter().enumerate() {
            if i > 0 {
                divider(ui, &t);
            }
            let item = widgets::Item::new(name);
            if (if under.is_empty() { item } else { item.about(under) }).open(ui, &t) {
                to = Some(*door);
            }
        }
    });
    widgets::section(ui, &t, tr(lang, "manual.title"));
    match to {
        Some(Door::Menu(page)) => super::pages::go(ui, cx, page),
        Some(Door::Writing(word)) => {
            leave(ui.ctx());
            super::read::open(ui, word, 0);
        }
        Some(Door::Set(group, key)) => {
            leave(ui.ctx());
            settings::seek(ui, group, key);
        }
        None => {}
    }
}

/// What the search found: what of the window is called so, then in the manual the heading,
/// its page, and the words around it.
fn found(ui: &mut Ui, cx: &mut Cx<'_>, query: &str, whole: bool) {
    let (lang, t) = (cx.lang, cx.t);
    let all = doors(cx, query);
    ways(ui, cx, all);
    let hits = manual::search(lang, query);
    let all = manual::pages(lang);
    if hits.is_empty() {
        widgets::note(ui, RichText::new(tr(lang, "manual.none")).size(t.look.label).color(t.dim));
        return;
    }
    let lines = |ui: &mut Ui| {
        for (i, h) in hits.iter().enumerate() {
            let Some((p, s)) = all.get(h.page).and_then(|p| Some((p, p.sections.get(h.section)?))) else { continue };
            if whole && i > 0 {
                divider(ui, &t);
            }
            if hit(ui, &t, p, s, &h.around) {
                go(ui.ctx(), Some(h.page), h.section);
            }
        }
    };
    if whole { card(ui, &t, lines) } else { lines(ui) }
}

/// One line of [`found`]. Pressed: `true`.
fn hit(ui: &mut Ui, t: &Tokens, p: &Page, s: &Section, around: &[String; 3]) -> bool {
    let mut job = LayoutJob::default();
    job.wrap.max_width = ui.available_width();
    let form = |size: f32, family: FontFamily, color| TextFormat { line_height: Some(size + 7.0), ..TextFormat::simple(FontId::new(size, family), color) };
    let head = if s.title == p.title() { s.title.clone() } else { format!("{} > {}", p.title(), s.title) };
    job.append(&head, 0.0, form(t.look.label + 1.0, medium(), t.ink));
    let [before, it, after] = around;
    if !it.is_empty() {
        job.append("\n", 0.0, form(t.look.meta, FontFamily::Proportional, t.dim));
        job.append(before, 0.0, form(t.look.meta, FontFamily::Proportional, t.dim));
        job.append(it, 0.0, form(t.look.meta, strong(), t.seal_ink));
        job.append(after, 0.0, form(t.look.meta, FontFamily::Proportional, t.dim));
    }
    let g = ui.painter().layout_job(job);
    let (rect, r) = ui.allocate_exact_size(vec2(ui.available_width(), g.size().y + 22.0), Sense::click());
    if r.hovered() || r.has_focus() {
        t.look.small.fill(ui.painter(), rect.expand2(vec2(12.0, 0.0)), t.raised);
    }
    ui.painter().galley(pos2(rect.left(), rect.top() + 11.0), g, t.ink);
    r.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Link, true, &head));
    r.on_hover_cursor(egui::CursorIcon::PointingHand).clicked()
}

/// Draws `all` at a size; the link pressed in them, if one was.
fn blocks(ui: &mut Ui, cx: &Cx<'_>, all: &[Block], size: (f32, f32)) -> Option<String> {
    let t = cx.t;
    let mut to = None;
    for (i, b) in all.iter().enumerate() {
        match b {
            Block::Text(s) => to = rich(ui, &t, s, size, t.look.body(&t)).or(to),
            Block::Item(n, s) => {
                to = ui
                    .horizontal_top(|ui| {
                        ui.spacing_mut().item_spacing.x = 0.0;
                        let (r, _) = ui.allocate_exact_size(vec2(if n.is_some() { 24.0 } else { 18.0 }, size.1), Sense::hover());
                        match n {
                            Some(n) => {
                                let g = ui.painter().layout_no_wrap(n.clone(), FontId::new(size.0 - 1.0, medium()), t.dim);
                                ui.painter().galley(pos2(r.left(), r.center().y - g.size().y / 2.0), g, t.dim);
                            }
                            None => t.look.dot(ui.painter(), pos2(r.left() + 5.0, r.center().y), 2.0, t.faint),
                        }
                        ui.vertical(|ui| rich(ui, &t, s, size, t.look.body(&t))).inner
                    })
                    .inner
                    .or(to);
            }
            Block::Table(rows) => to = table(ui, &t, rows).or(to),
            Block::Picture(pixels, alt) => {
                ui.add_space(6.0);
                super::parts::picture(ui, cx, pixels, alt, None);
                ui.add_space(6.0);
            }
            Block::Figure(name, alt) => {
                ui.add_space(6.0);
                figures::draw(ui, cx, name, alt);
                ui.add_space(6.0);
            }
        }
        // Lines of one list stand closer than paragraphs.
        let listed = |b: &Block| matches!(b, Block::Item(..));
        ui.add_space(if listed(b) && all.get(i + 1).is_some_and(listed) { size.1 * 0.28 } else { size.1 * 0.5 });
    }
    to
}

/// Two columns with a hairline between the rows.
fn table(ui: &mut Ui, t: &Tokens, rows: &[[Vec<Span>; 2]]) -> Option<String> {
    let mut to = None;
    let (whole, size) = (ui.available_width(), (t.look.text - 1.0, 24.0));
    for [a, b] in rows.iter().filter(|[a, _]| !a.is_empty()) {
        divider(ui, t);
        ui.add_space(9.0);
        ui.horizontal_top(|ui| {
            ui.spacing_mut().item_spacing.x = 0.0;
            for (cells, width, ink) in [(a, whole * 0.34, t.dim), (b, whole * 0.62, t.ink)] {
                ui.vertical(|ui| {
                    ui.set_width(width);
                    to = rich(ui, t, cells, size, ink).or(to.take());
                });
                ui.add_space(whole * 0.04);
            }
        });
        ui.add_space(9.0);
    }
    divider(ui, t);
    to
}

/// Words in their styles, wrapped; the link pressed in them, if one was.
pub(super) fn rich(ui: &mut Ui, t: &Tokens, spans: &[Span], (size, leading): (f32, f32), ink: egui::Color32) -> Option<String> {
    let mut job = LayoutJob::default();
    // Where each link's letters are.
    let mut links: Vec<(usize, usize, &str, &str)> = Vec::new();
    let mut letters = 0;
    for s in spans {
        let family = if s.code {
            FontFamily::Monospace
        } else if s.bold {
            strong()
        } else {
            FontFamily::Proportional
        };
        let form = TextFormat {
            font_id: FontId::new(if s.code { size - 1.5 } else { size }, family),
            color: if s.link.is_some() {
                t.seal_ink
            } else if s.bold {
                t.ink
            } else {
                ink
            },
            line_height: Some(leading),
            valign: Align::Center,
            ..TextFormat::default()
        };
        job.append(&s.text, 0.0, form);
        let end = letters + s.text.chars().count();
        if let Some(to) = &s.link {
            links.push((letters, end, to, &s.text));
        }
        letters = end;
    }
    let label = Label::new(job).wrap();
    if links.is_empty() {
        ui.add(label);
        return None;
    }
    let (at, galley, whole) = label.layout_in_ui(ui);
    ui.painter().galley(at, galley.clone(), ink);
    let mut to = None;
    for (from, end, link, name) in links {
        if pressed(ui, t, whole.id.with(from), &pieces(&galley, at, from..end), name) {
            to = Some(link.to_string());
        }
    }
    to
}

/// Where the letters of `range` stand, a piece for each line they are on, without
/// the space a line ends in.
fn pieces(galley: &egui::Galley, at: egui::Pos2, range: std::ops::Range<usize>) -> Vec<Rect> {
    let (mut all, mut n) = (Vec::new(), 0);
    for row in &galley.rows {
        let mine = row.glyphs.iter().enumerate().filter(|(i, g)| range.contains(&(n + i)) && !g.chr.is_whitespace()).map(|(_, g)| g);
        let (left, right) = mine.fold((f32::INFINITY, f32::NEG_INFINITY), |(l, r), g| (l.min(g.pos.x), r.max(g.max_x())));
        if left < right {
            let from = at + row.pos.to_vec2();
            all.push(Rect::from_min_max(pos2(from.x + left, from.y), pos2(from.x + right, from.y + row.size.y)));
        }
        n += row.glyphs.len();
    }
    all
}

/// Whether the link `name` was pressed, whose words stand in `pieces`.
fn pressed(ui: &Ui, t: &Tokens, id: Id, pieces: &[Rect], name: &str) -> bool {
    let mut hit = false;
    for (i, &piece) in pieces.iter().enumerate() {
        let r = ui.interact(piece, id.with(i), Sense::click());
        // Its own line, close under the letters: the text's own underline falls at
        // the foot of the tall line.
        ui.painter().hline(piece.x_range(), piece.center().y + 11.0, Stroke::new(1.0, t.seal_ink));
        if r.has_focus() {
            ui.painter().rect_stroke(piece.expand(2.0), CornerRadius::same(4), Stroke::new(2.0, t.ring), egui::StrokeKind::Outside);
        }
        r.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Link, true, name));
        hit |= r.on_hover_cursor(egui::CursorIcon::PointingHand).clicked();
    }
    hit
}
