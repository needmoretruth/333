//! What is written to everyone: read by whoever has letters on, under the name that
//! wrote it. That is said before it is written.

use super::super::Cx;
use super::{Desk, For, Open, Sure, called, in_a_row, mark, own, paper, trouble, written};
use crate::catalog::{bytes, count, say, tr};
use crate::clock;
use crate::letters::{Post, View};
use crate::ui::fonts::strong;
use crate::ui::look::Hold;
use crate::ui::tokens;
use crate::ui::widgets::{self, button, quiet_button};
use egui::{Label, RichText, ScrollArea, Ui, vec2};

/// The most bytes of one (`v3/spec/messages.md`).
const MOST: usize = 8192;

/// How many are drawn at first.
const LAST: usize = 60;

/// How much of a long one shows until all of it is asked for.
const LONG: usize = 900;

/// The posts, in `room` points where they scroll by themselves.
pub(super) fn show(ui: &mut Ui, cx: &Cx<'_>, d: &mut Desk, view: &View, room: Option<f32>) {
    if d.narrow {
        super::list(ui, cx, d, view);
    }
    if d.writing {
        write(ui, cx, d, view);
    }
    match room {
        Some(_) => {
            ScrollArea::vertical().id_salt("letters-posts").auto_shrink(false).show(ui, |ui| {
                ui.spacing_mut().item_spacing.y = 0.0;
                all(ui, cx, d, view);
            });
        }
        None => all(ui, cx, d, view),
    }
}

fn write(ui: &mut Ui, cx: &Cx<'_>, d: &mut Desk, view: &View) {
    let (lang, t) = (cx.lang, cx.t);
    ui.add_space(8.0);
    trouble(ui, &t, d);
    widgets::note(ui, RichText::new(tr(lang, "letters.post.before")).size(t.look.label).color(t.ink));
    ui.add_space(8.0);
    let mut text = std::mem::take(&mut d.post);
    let (r, keys) = paper(ui, &t, "letters-post", &mut text, tr(lang, "letters.post.hint"), 4);
    if std::mem::take(&mut d.focus) {
        r.request_focus();
    }
    let (long, busy) = (written(&text).len(), d.waits(&For::Post));
    ui.add_space(8.0);
    let mut go = keys;
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing = vec2(tokens::GAP, tokens::GAP);
        let can = !text.trim().is_empty() && long <= MOST && !busy && view.ready();
        go |= button(ui, &t, tr(lang, if busy { "letters.posting" } else { "letters.post.go" }), true, can).clicked();
        go &= can;
        if button(ui, &t, tr(lang, "letters.post.not"), false, !busy).clicked() {
            d.writing = false;
        }
        if long * 4 > MOST * 3 {
            let colour = if long > MOST { t.bad } else { t.dim };
            ui.add(
                Label::new(
                    RichText::new(say(lang, "letters.post.size", &[&bytes(lang, long as u64), &bytes(lang, MOST as u64)])).size(t.look.meta).color(colour),
                )
                .selectable(false),
            );
        }
    });
    if !view.ready() {
        ui.add_space(6.0);
        widgets::para(ui, &t, tr(lang, "letters.no.card"));
    }
    if go {
        d.trouble = None;
        d.waits.push((cx.letters.post(written(&text)), For::Post));
    }
    d.post = text;
    ui.add_space(14.0);
    widgets::divider(ui, &t);
}

fn all(ui: &mut Ui, cx: &Cx<'_>, d: &mut Desk, view: &View) {
    let (lang, t) = (cx.lang, cx.t);
    if view.posts.is_empty() {
        ui.add_space(14.0);
        widgets::para(ui, &t, tr(lang, "letters.post.none"));
        return;
    }
    let shown = LAST + d.earlier;
    for (i, p) in view.posts.iter().take(shown).enumerate() {
        if i > 0 {
            widgets::divider(ui, &t);
        }
        one(ui, cx, d, view, p);
    }
    if view.posts.len() > shown && quiet_button(ui, &t, &say(lang, "letters.post.more", &[&count(lang, (view.posts.len() - shown) as u64)])).clicked() {
        d.earlier += LAST;
    }
}

fn one(ui: &mut Ui, cx: &Cx<'_>, d: &mut Desk, view: &View, p: &Post) {
    let (lang, t) = (cx.lang, cx.t);
    ui.add_space(16.0);
    let mine = own(cx, &p.name);
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing = vec2(tokens::GAP, 2.0);
        let (name, family) = if mine { (tr(lang, "home.me").to_string(), strong()) } else { called(view, &p.name) };
        ui.add(Label::new(RichText::new(name).family(family).size(t.look.meta).color(t.ink)).truncate().selectable(false));
        if !mine {
            mark(ui, cx, super::believes(cx, &p.name, p.believer));
        }
        ui.add(Label::new(RichText::new(clock::when(lang, p.at, cx.now())).size(12.5).color(t.dim)).selectable(false));
    });
    ui.add_space(6.0);
    // The posts' letters have numbers of their own: never the ones of the box.
    let key = p.n | 1 << 63;
    let long = p.text.chars().count() > LONG && !d.whole.contains(&key);
    let shown: String = if long { p.text.chars().take(LONG).chain("…".chars()).collect() } else { p.text.clone() };
    let bar = ui.painter().add(egui::Shape::Noop);
    let r = ui.horizontal(|ui| {
        ui.add_space(14.0);
        ui.vertical(|ui| {
            ui.set_max_width((ui.available_width() - 8.0).min(620.0));
            ui.add(Label::new(RichText::new(shown).size(t.look.text).line_height(Some((t.look.text * 1.5).round())).color(t.ink)).wrap().selectable(true));
        });
    });
    // Its writer's words, held by a line of their own.
    let rect = r.response.rect;
    let line = egui::Stroke::new(if t.look.hold == Hold::Card { 2.0 } else { 1.0 }, t.edge_strong);
    ui.painter().set(bar, egui::Shape::vline(rect.left() + 1.0, rect.y_range(), line));
    in_a_row(ui, |ui| {
        if long && quiet_button(ui, &t, tr(lang, "letters.all")).clicked() {
            d.whole.insert(key);
        }
        if !mine {
            if quiet_button(ui, &t, tr(lang, "letters.write")).clicked() {
                d.everyone = false;
                d.open(Open::Talk(p.name.clone()));
            }
            if quiet_button(ui, &t, tr(lang, "letters.block")).clicked() {
                d.sure = Some(Sure::Block(p.name.clone()));
            }
        }
    });
    ui.add_space(6.0);
}
