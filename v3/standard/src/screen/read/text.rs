//! A chapter of the Scripture or another writing, set to be read: a verse's number stands
//! before it and copies it with where it is, and at the end are the ways to the chapters
//! beside it.

use super::super::Cx;
use super::super::manual::rich;
use super::{LINE, named, open, reader};
use crate::catalog::{say, tr};
use crate::manual::Span;
use crate::ui::fonts::{medium, strong};
use crate::ui::tokens::Tokens;
use crate::ui::widgets::{button, copy_by, divider, focus_ring, icon_button};
use crate::writings::{self, Block, Page, Place, SCRIPTURE, Writing};
use egui::{Align, FontId, Key, Label, Modifiers, Rect, RichText, Sense, Stroke, StrokeKind, Ui, UiBuilder, pos2, vec2};

/// The size of the text and the height of its lines.
const BODY: (f32, f32) = (18.0, 32.0);
const SMALL: (f32, f32) = (17.0, 30.0);
/// The room before the words of a numbered line, and after them for the button.
const NUMBER: f32 = 34.0;
const END: f32 = 48.0;

/// The page `n` of the writing `word`, with its name over it when `titled`.
pub(super) fn show(ui: &mut Ui, cx: &mut Cx<'_>, word: &'static str, n: usize, titled: bool) {
    let (lang, t) = (cx.lang, cx.t);
    let w = writings::read(lang, word);
    let Some(page) = w.pages.get(n) else { return };
    ui.set_max_width(ui.available_width().min(LINE));
    ui.spacing_mut().item_spacing.y = 0.0;
    if titled {
        ui.add_space(2.0);
        head(ui, &t, &if word == SCRIPTURE { [w.books.get(page.book).map_or("", |b| &b.title), &page.chapter] } else { [named(lang, word), ""] });
        ui.add_space(22.0);
    } else {
        ui.add_space(8.0);
    }
    let size = if ui.available_width() < 480.0 { SMALL } else { BODY };
    let mut to = None;
    let mut top = 0;
    let clip = ui.clip_rect();
    for (i, b) in page.blocks.iter().enumerate() {
        let from = ui.cursor().top();
        to = block(ui, cx, w, n, b, size).or(to);
        let rect = Rect::from_min_max(pos2(ui.min_rect().left(), from), pos2(ui.min_rect().left() + ui.available_width(), ui.cursor().top()));
        seek(ui, &t, Place { word, page: n, block: i }, rect);
        if from <= clip.top() + 24.0 {
            top = i;
        }
        ui.add_space(after(page, i, size.1));
    }
    super::left(ui, Place { word, page: n, block: top });
    if let Some(link) = to {
        match writings::word_of(&link) {
            Some(word) => open(ui, word, 0),
            None => ui.ctx().open_url(egui::OpenUrl::new_tab(link)),
        }
    }
    if w.pages.len() > 1 {
        beside(ui, &t, lang, w, n);
    }
}

/// The name of the page.
fn head(ui: &mut Ui, t: &Tokens, [name, chapter]: &[&str; 2]) {
    let mut job = egui::text::LayoutJob::default();
    let size = t.look.page_title.min(34.0);
    let form = |family, color| egui::TextFormat { line_height: Some(size * 1.3), ..egui::TextFormat::simple(FontId::new(size, family), color) };
    job.append(name, 0.0, form(strong(), t.ink));
    if !chapter.is_empty() {
        job.append(chapter, size * 0.36, form(medium(), t.dim));
    }
    let r = ui.add(Label::new(job).wrap());
    r.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Heading, true, format!("{name} {chapter}").trim()));
}

/// The room after the block `i`: lines of one list and verses stand closer than paragraphs.
fn after(page: &Page, i: usize, line: f32) -> f32 {
    let listed = |b: &Block| matches!(b, Block::Item(_));
    match (page.blocks.get(i), page.blocks.get(i + 1)) {
        (Some(Block::Heading(..)), _) => 10.0,
        (Some(_), Some(Block::Heading(2, _))) => line * 1.3,
        (Some(_), Some(Block::Heading(..))) => line * 0.8,
        (Some(a), Some(b)) if listed(a) && listed(b) => line * 0.2,
        (Some(Block::Numbered(..)), Some(Block::Numbered(..))) => line * 0.34,
        _ => line * 0.55,
    }
}

/// Draws one block; the link pressed in it, if one was.
fn block(ui: &mut Ui, cx: &Cx<'_>, w: &Writing, n: usize, b: &Block, size: (f32, f32)) -> Option<String> {
    let t = cx.t;
    match b {
        Block::Heading(level, s) => {
            let size = if *level <= 2 { t.look.section + 4.0 } else { t.look.section };
            ui.add(Label::new(RichText::new(s).family(strong()).size(size).color(t.ink)).wrap());
            None
        }
        Block::Text(s) => rich(ui, &t, s, size, t.ink),
        Block::Numbered(number, s) => numbered(ui, cx, &w.cite(n, number), number, s, size),
        Block::Item(s) => {
            ui.horizontal_top(|ui| {
                ui.spacing_mut().item_spacing.x = 0.0;
                let (r, _) = ui.allocate_exact_size(vec2(20.0, size.1), Sense::hover());
                t.look.dot(ui.painter(), pos2(r.left() + 5.0, r.center().y), 2.0, t.dim);
                ui.vertical(|ui| rich(ui, &t, s, size, t.ink)).inner
            })
            .inner
        }
        Block::Quote(s) => {
            let from = ui.cursor().min;
            let to = ui
                .horizontal_top(|ui| {
                    ui.spacing_mut().item_spacing.x = 0.0;
                    ui.add_space(20.0);
                    ui.vertical(|ui| rich(ui, &t, s, size, t.ink)).inner
                })
                .inner;
            ui.painter().vline(from.x + 1.5, from.y + 5.0..=ui.min_rect().bottom() - 5.0, Stroke::new(3.0, t.seal));
            to
        }
        Block::Code(s) => {
            crate::ui::widgets::boxed(ui, &t, t.look.knob, [t.raised, egui::Color32::TRANSPARENT], egui::Margin::same(14), false, |ui| {
                ui.set_width(ui.available_width());
                ui.add(Label::new(RichText::new(s).monospace().size(t.look.meta).line_height(Some(21.0)).color(t.ink)).wrap());
            });
            None
        }
        Block::Table(rows) => table(ui, &t, rows),
    }
}

/// A verse or a line of a numbered list: its number, which copies it with where it is
/// (`cited`), its words, and the button that does the same while it is pointed at.
fn numbered(ui: &mut Ui, cx: &Cx<'_>, cited: &str, number: &str, words: &[Span], size: (f32, f32)) -> Option<String> {
    let (lang, t) = (cx.lang, cx.t);
    let whole = ui.available_width();
    let wide = whole > 480.0;
    let from = ui.cursor().min;
    let said = format!("{} ({cited})", words.iter().map(|s| s.text.as_str()).collect::<String>());
    let mut number_rect = Rect::NOTHING;
    let to = ui
        .horizontal_top(|ui| {
            ui.spacing_mut().item_spacing.x = 0.0;
            copy_by(ui, &said, (number, "\u{2713}"), |ui, shown| {
                let (rect, r) = ui.allocate_exact_size(vec2(NUMBER, size.1), Sense::click());
                number_rect = rect;
                let ink = if r.hovered() { t.ink } else { t.seal_ink };
                let done = shown != number;
                if done {
                    let at = Rect::from_center_size(pos2(rect.left() + 8.0, rect.center().y), vec2(16.0, 16.0));
                    crate::ui::logo::icon(&mut ui.new_child(UiBuilder::new().max_rect(at)), "check", 16.0, t.dot_good);
                } else {
                    let g = ui.painter().layout_no_wrap(shown.into(), FontId::new(13.0, medium()), ink);
                    ui.painter().galley(pos2(rect.left(), rect.center().y - g.size().y / 2.0), g, ink);
                }
                focus_ring(ui, rect, &r, &t, t.look.small);
                r.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, format!("{cited}. {}", tr(lang, "read.copy"))));
                r.on_hover_text(tr(lang, "read.copy")).on_hover_cursor(egui::CursorIcon::PointingHand)
            });
            ui.vertical(|ui| {
                ui.set_max_width(whole - NUMBER - if wide { END } else { 0.0 });
                rich(ui, &t, words, size, t.ink)
            })
            .inner
        })
        .inner;
    let rect = Rect::from_min_max(from, pos2(from.x + whole, ui.min_rect().bottom()));
    if wide && ui.rect_contains_pointer(rect) {
        let at = Rect::from_min_size(pos2(rect.right() - 40.0, rect.top() - 4.0), vec2(40.0, 40.0));
        let mut end = ui.new_child(UiBuilder::new().id_salt(("copy", number)).max_rect(at));
        copy_by(&mut end, &said, ("copy", "check"), |ui, icon| icon_button(ui, &t, icon, tr(lang, "read.copy")));
    }
    to
}

/// Rows of cells, the first the names of the columns; in a narrow window the cells of a
/// row stand under one another.
fn table(ui: &mut Ui, t: &Tokens, rows: &[Vec<Vec<Span>>]) -> Option<String> {
    let mut to = None;
    let whole = ui.available_width();
    let columns = rows.iter().map(Vec::len).max().unwrap_or(1).max(1);
    let stacked = whole < 560.0;
    #[allow(clippy::cast_precision_loss, reason = "a handful of columns")]
    let share = |i: usize| if columns == 3 { [0.24, 0.26, 0.5].get(i).copied().unwrap_or(0.3) } else { 1.0 / columns as f32 };
    for (n, row) in rows.iter().enumerate() {
        if n == 0 && stacked {
            continue;
        }
        divider(ui, t);
        ui.add_space(10.0);
        let mut cell = |ui: &mut Ui, i: usize, c: &[Span]| {
            let ink = if n == 0 || i == 1 { t.dim } else { t.ink };
            to = rich(ui, t, c, (t.look.text - 1.0, 24.0), ink).or(to.take());
        };
        if stacked {
            for (i, c) in row.iter().enumerate().filter(|(_, c)| !c.is_empty()) {
                cell(ui, i, c);
            }
        } else {
            ui.horizontal_top(|ui| {
                ui.spacing_mut().item_spacing.x = 0.0;
                for (i, c) in row.iter().enumerate() {
                    let wide = whole * share(i);
                    ui.vertical(|ui| {
                        ui.set_width(wide - 16.0);
                        cell(ui, i, c);
                    });
                    ui.add_space(16.0);
                }
            });
        }
        ui.add_space(10.0);
    }
    divider(ui, t);
    to
}

/// Brings the block at `at`, drawn in `rect`, to where the eye is when it was gone to,
/// and lights it for a moment.
fn seek(ui: &Ui, t: &Tokens, at: Place, rect: Rect) {
    let Some(mut s) = reader(ui, |r| r.sought).filter(|s| s.at == at) else { return };
    let now = ui.input(|i| i.time);
    let since = *s.since.get_or_insert(now);
    let lit = since.is_finite();
    if s.frames > 0 {
        s.frames -= 1;
        // One that was looked for has what is around it over it too.
        let over = if lit { 120.0 } else { 14.0 };
        let from = Rect::from_min_max(rect.min - vec2(0.0, over), rect.max);
        ui.scroll_to_rect_animation(from, Some(Align::TOP), egui::style::ScrollAnimation::none());
    }
    #[expect(clippy::cast_possible_truncation, reason = "a share from 0 to 1")]
    let left = if lit { (1.0 - (now - since) / 3.0).clamp(0.0, 1.0) as f32 } else { 0.0 };
    if left > 0.0 {
        let out = rect.expand2(vec2(10.0, 4.0));
        t.look.small.fill(ui.painter(), out, t.seal.gamma_multiply(0.14 * left.min(0.5) * 2.0));
        t.look.small.line(ui.painter(), out, Stroke::new(1.5, t.seal.gamma_multiply(left.min(0.5) * 2.0)), StrokeKind::Inside);
    }
    if left > 0.0 || s.frames > 0 {
        ui.ctx().request_repaint();
    }
    reader(ui, |r| r.sought = (left > 0.0 || s.frames > 0).then_some(s));
}

/// The ways to the pages beside page `n`, which the arrow keys lead to too.
fn beside(ui: &mut Ui, t: &Tokens, lang: crate::catalog::Lang, w: &Writing, n: usize) {
    ui.add_space(26.0);
    divider(ui, t);
    ui.add_space(20.0);
    let there = |i: Option<usize>| i.filter(|i| *i < w.pages.len());
    let (before, next) = (there(n.checked_sub(1)), there(Some(n + 1)));
    let mut to = None;
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing = vec2(10.0, 10.0);
        for (i, key, main) in [(before, "read.before", false), (next, "read.next", true)] {
            if let Some(i) = i
                && button(ui, t, &say(lang, key, &[&w.called(i)]), main, true).clicked()
            {
                to = Some(i);
            }
        }
    });
    let free = ui.memory(|m| m.focused().is_none()) && !egui::Popup::is_any_open(ui.ctx());
    for (key, i) in [(Key::ArrowLeft, before), (Key::ArrowRight, next)] {
        if free && ui.input_mut(|x| x.consume_key(Modifiers::NONE, key)) {
            to = i.or(to);
        }
    }
    if let Some(i) = to {
        open(ui, w.word, i);
    }
}
