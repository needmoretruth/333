//! The contents of the writings: the books of the Scripture with their chapters, the
//! other writings with their headings, and what the field over them found.

use super::super::Cx;
use super::{LINE, named, open, open_at, reader};
use crate::catalog::{count, say, tr};
use crate::ui::fonts::{medium, strong};
use crate::ui::tokens::Tokens;
use crate::ui::widgets::{self, divider, focus_ring, note};
use crate::writings::{self, Block, Hit, Place, SCRIPTURE};
use egui::text::{LayoutJob, TextFormat};
use egui::{FontFamily, FontId, Id, Label, RichText, ScrollArea, Sense, Ui, pos2, vec2};
use std::sync::Arc;

/// How far the ground of a line reaches past its words.
const OUT: f32 = 12.0;
/// How many places are listed of what was found.
const LISTED: usize = 99;

/// The contents with the page `at` marked. `whole` when they take the page.
pub(super) fn show(ui: &mut Ui, cx: &mut Cx<'_>, at: Option<(&'static str, usize)>, whole: bool) {
    ui.spacing_mut().item_spacing.y = 0.0;
    if whole {
        ui.add_space(4.0);
        ui.set_max_width(ui.available_width().min(LINE));
        list(ui, cx, at, true);
        return;
    }
    // The field stands still over what scrolls.
    let query = ui.horizontal_top(|ui| {
        ui.spacing_mut().item_spacing.x = 0.0;
        ui.add_space(OUT);
        ui.vertical(|ui| finder(ui, cx)).inner
    });
    ui.add_space(8.0);
    let salt = ("read-list", query.inner.is_empty());
    ScrollArea::vertical().id_salt(salt).auto_shrink(false).show(ui, |ui| {
        egui::Frame::new().inner_margin(egui::Margin { left: 12, right: 12, top: 4, bottom: 28 }).show(ui, |ui| {
            ui.spacing_mut().item_spacing.y = 0.0;
            if query.inner.is_empty() { all(ui, cx, at) } else { hits(ui, cx, &query.inner, false) }
        });
    });
}

fn list(ui: &mut Ui, cx: &mut Cx<'_>, at: Option<(&'static str, usize)>, whole: bool) {
    let query = finder(ui, cx);
    ui.add_space(8.0);
    if query.is_empty() { all(ui, cx, at) } else { hits(ui, cx, &query, whole) }
}

/// The field that finds a word in the writings, and what is in it.
pub(super) fn finder(ui: &mut Ui, cx: &Cx<'_>) -> String {
    let id = Id::unique("read-search");
    if ui.input_mut(|i| i.consume_key(egui::Modifiers::COMMAND, egui::Key::F)) {
        ui.memory_mut(|m| m.request_focus(id));
    }
    let mut query = reader(ui, |r| r.query.clone());
    let width = ui.available_width().min(LINE);
    if widgets::search(ui, &cx.t, id, &mut query, tr(cx.lang, "read.find"), width).changed() {
        reader(ui, |r| r.query.clone_from(&query));
    }
    query.trim().to_string()
}

/// Every writing, one after another.
fn all(ui: &mut Ui, cx: &Cx<'_>, at: Option<(&'static str, usize)>) {
    let (lang, t) = (cx.lang, cx.t);
    let head = |ui: &mut Ui, key: &str, over: f32| {
        ui.add_space(over);
        ui.add(Label::new(RichText::new(tr(lang, key)).size(t.look.meta).color(t.dim)).selectable(false));
        ui.add_space(5.0);
    };
    let visit = super::pages::visit(ui.ctx());
    let fresh = reader(ui, |r| r.seen.replace(visit) != Some(visit));
    let from = ui.cursor().top();
    let mut others = writings::others();
    if let Some(word) = others.next() {
        other(ui, cx, word, at);
    }
    head(ui, "read.scripture", 20.0);
    books(ui, cx, at.filter(|a| a.0 == SCRIPTURE).map(|a| a.1));
    head(ui, "read.doctrine", 20.0);
    for word in others {
        other(ui, cx, word, at);
    }
    // The open page is in sight when it was come to by another way.
    if fresh && let Some(y) = ui.data(|d| d.get_temp::<f32>(Id::unique("read-here"))) {
        let here = egui::Rect::from_min_size(pos2(ui.min_rect().left(), from + y), vec2(10.0, 90.0));
        ui.scroll_to_rect_animation(here, None, egui::style::ScrollAnimation::none());
    }
    ui.data_mut(|d| d.insert_temp(Id::unique("read-from"), from));
}

/// The row of a writing beside the Scripture, and its headings while it is open.
fn other(ui: &mut Ui, cx: &Cx<'_>, word: &'static str, at: Option<(&'static str, usize)>) {
    let (lang, t) = (cx.lang, cx.t);
    let here = at.is_some_and(|a| a.0 == word);
    if entry(ui, &t, named(lang, word), here) {
        open(ui, word, 0);
    }
    if !here {
        return;
    }
    let w = writings::read(lang, word);
    let Some(page) = w.pages.first() else { return };
    for (block, b) in page.blocks.iter().enumerate() {
        if let Block::Heading(2, name) = b
            && inner(ui, &t, name)
        {
            open_at(ui, Place { word, page: 0, block }, false);
        }
    }
    ui.add_space(6.0);
}

/// The books of the Scripture, and the chapters of the one page `now` is in.
pub(super) fn books(ui: &mut Ui, cx: &Cx<'_>, now: Option<usize>) {
    let t = cx.t;
    let w = writings::read(cx.lang, SCRIPTURE);
    let book = now.and_then(|n| w.pages.get(n)).map(|p| p.book);
    for (i, b) in w.books.iter().enumerate() {
        let here = book == Some(i);
        if entry(ui, &t, &b.title, here) {
            open(ui, SCRIPTURE, b.first);
        }
        if here && b.chapters > 1 {
            ui.add_space(4.0);
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing = vec2(6.0, 6.0);
                for n in 0..b.chapters {
                    let name = w.called(b.first + n);
                    if chapter(ui, &t, n + 1, &name, now == Some(b.first + n)) {
                        open(ui, SCRIPTURE, b.first + n);
                    }
                }
            });
            ui.add_space(8.0);
        }
    }
}

/// A chapter by its number.
fn chapter(ui: &mut Ui, t: &Tokens, n: usize, name: &str, here: bool) -> bool {
    let (rect, r) = ui.allocate_exact_size(vec2(40.0, 38.0), Sense::click());
    t.look.small.fill(
        ui.painter(),
        rect,
        if here {
            t.seal
        } else if r.hovered() {
            t.raised_strong
        } else {
            t.raised
        },
    );
    let ink = if here { t.on_seal } else { t.ink };
    let g = ui.painter().layout_no_wrap(n.to_string(), FontId::new(t.look.label, if here { strong() } else { medium() }), ink);
    ui.painter().galley(rect.center() - g.size() / 2.0, g, ink);
    focus_ring(ui, rect, &r, t, t.look.small);
    r.widget_info(|| egui::WidgetInfo::selected(egui::Role::Link, true, here, name));
    r.on_hover_cursor(egui::CursorIcon::PointingHand).clicked()
}

/// A line of the contents. Pressed: `true`.
fn entry(ui: &mut Ui, t: &Tokens, name: &str, here: bool) -> bool {
    let font = FontId::new(t.look.text, if here { strong() } else { FontFamily::Proportional });
    let g = ui.painter().layout(name.into(), font, t.ink, ui.available_width());
    let (rect, r) = ui.allocate_exact_size(vec2(ui.available_width(), (g.size().y + 18.0).max(40.0)), Sense::click());
    let out = rect.expand2(vec2(OUT, -1.0));
    if here || r.hovered() {
        t.look.small.fill(ui.painter(), out, if here { t.raised_strong } else { t.raised });
    }
    if here {
        let from = ui.data(|d| d.get_temp::<f32>(Id::unique("read-from"))).unwrap_or(rect.top());
        ui.data_mut(|d| d.insert_temp(Id::unique("read-here"), rect.top() - from));
    }
    focus_ring(ui, out.shrink(1.0), &r, t, t.look.small);
    ui.painter().galley(pos2(rect.left(), rect.center().y - g.size().y / 2.0), g, t.ink);
    r.widget_info(|| egui::WidgetInfo::selected(egui::Role::Link, true, here, name));
    r.on_hover_cursor(egui::CursorIcon::PointingHand).clicked()
}

/// A heading of the open writing under its line.
fn inner(ui: &mut Ui, t: &Tokens, name: &str) -> bool {
    let g = ui.painter().layout(name.into(), FontId::new(t.look.label, FontFamily::Proportional), t.dim, ui.available_width() - 16.0);
    let (rect, r) = ui.allocate_exact_size(vec2(ui.available_width(), g.size().y + 14.0), Sense::click());
    let ink = if r.hovered() || r.has_focus() { t.seal_ink } else { t.dim };
    ui.painter().galley_with_override_text_color(pos2(rect.left() + 16.0, rect.center().y - g.size().y / 2.0), g, ink);
    r.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Link, true, name));
    r.on_hover_cursor(egui::CursorIcon::PointingHand).clicked()
}

/// What `query` finds, each with where it is; a press goes there and lights it.
pub(super) fn hits(ui: &mut Ui, cx: &Cx<'_>, query: &str, whole: bool) {
    let (lang, t) = (cx.lang, cx.t);
    let known = reader(ui, |r| r.hits.clone()).filter(|(q, l, _)| q == query && *l == lang).map(|(.., h)| h);
    let all = known.unwrap_or_else(|| {
        let all = Arc::new(writings::search(lang, query, |w| named(lang, w).to_string()));
        reader(ui, |r| r.hits = Some((query.to_string(), lang, Arc::clone(&all))));
        all
    });
    ui.add_space(8.0);
    if all.is_empty() {
        note(ui, RichText::new(say(lang, "read.none", &[query])).size(t.look.label).color(t.dim));
        return;
    }
    let mut to = None;
    let mut lines = |ui: &mut Ui| {
        for (i, h) in all.iter().take(LISTED).enumerate() {
            if whole && i > 0 {
                divider(ui, &t);
            }
            if hit(ui, cx, h) {
                to = Some(h.clone());
            }
        }
    };
    if whole {
        widgets::card(ui, &t, lines)
    } else {
        lines(ui)
    }
    if all.len() > LISTED {
        ui.add_space(10.0);
        note(ui, RichText::new(say(lang, "read.more", &[&count(lang, (all.len() - LISTED) as u64)])).size(t.look.meta).color(t.dim));
    }
    match to {
        Some(Hit { word, page, block: Some(block), .. }) => open_at(ui, Place { word, page, block }, true),
        Some(h) => open(ui, h.word, h.page),
        None => {}
    }
}

/// One place that was found. Pressed: `true`.
fn hit(ui: &mut Ui, cx: &Cx<'_>, h: &Hit) -> bool {
    let t = cx.t;
    let head = match h.block {
        Some(block) => super::cited(cx, Place { word: h.word, page: h.page, block }),
        None if h.word == SCRIPTURE && h.page > 0 => {
            writings::read(cx.lang, h.word).books.iter().find(|b| b.first == h.page).map_or_else(String::new, |b| b.title.clone())
        }
        None => named(cx.lang, h.word).to_string(),
    };
    let mut job = LayoutJob::default();
    job.wrap.max_width = ui.available_width();
    let form = |size: f32, family: FontFamily, color| TextFormat { line_height: Some(size + 7.0), ..TextFormat::simple(FontId::new(size, family), color) };
    job.append(&head, 0.0, form(t.look.label + 1.0, medium(), t.ink));
    let [before, it, after] = &h.around;
    if !it.is_empty() {
        let small = |family, color| form(t.look.meta, family, color);
        job.append("\n", 0.0, small(FontFamily::Proportional, t.dim));
        job.append(before, 0.0, small(FontFamily::Proportional, t.dim));
        job.append(it, 0.0, small(strong(), t.seal_ink));
        job.append(after, 0.0, small(FontFamily::Proportional, t.dim));
    }
    let g = ui.painter().layout_job(job);
    let (rect, r) = ui.allocate_exact_size(vec2(ui.available_width(), (g.size().y + 20.0).max(44.0)), Sense::click());
    let out = rect.expand2(vec2(OUT, 0.0));
    if r.hovered() {
        t.look.small.fill(ui.painter(), out, t.raised);
    }
    focus_ring(ui, out.shrink(1.0), &r, &t, t.look.small);
    ui.painter().galley(pos2(rect.left(), rect.center().y - g.size().y / 2.0), g, t.ink);
    r.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Link, true, &head));
    r.on_hover_cursor(egui::CursorIcon::PointingHand).clicked()
}
