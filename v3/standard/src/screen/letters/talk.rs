//! The letters with one name, the last at the foot, and the paper to write on.

use super::super::{Cx, choose};
use super::{Desk, For, Sure, called, files, mark, own, paper, trouble};
use crate::catalog::{bytes, count, say, tr};
use crate::clock;
use crate::letters::{Inside, Letter, State, View};
use crate::ui::fonts::strong;
use crate::ui::logo;
use crate::ui::look::Hold;
use crate::ui::tokens;
use crate::ui::widgets::{self, button, quiet_button};
use egui::text::{LayoutJob, TextFormat};
use egui::{Align, Color32, CursorIcon, FontFamily, FontId, Id, Label, Layout, Rect, RichText, ScrollArea, Sense, Stroke, StrokeKind, Ui, UiBuilder, pos2, vec2};

/// How many letters are drawn before the earlier ones are asked for.
const LAST: usize = 60;

/// How much of a long letter shows until all of it is asked for.
const LONG: usize = 1_800;

pub(super) fn show(ui: &mut Ui, cx: &Cx<'_>, d: &mut Desk, view: &View, name: &str) {
    let t = cx.t;
    top(ui, cx, d, view, name);
    let talk = view.talk(name);
    let stranger = talk.is_some_and(|k| k.stranger);
    let none = Vec::new();
    let letters = talk.map_or(&none, |k| &k.letters);
    // What is written on takes what it needed the last time; the letters have the rest.
    let foot = Id::unique("letters-foot");
    let under = ui.data(|m| m.get_temp::<f32>(foot)).unwrap_or(150.0);
    let room = (ui.available_height() - under).max(90.0);
    ScrollArea::vertical().id_salt(("letters-with", name)).max_height(room).min_scrolled_height(room).auto_shrink(false).stick_to_bottom(true).show(ui, |ui| {
        ui.spacing_mut().item_spacing.y = 0.0;
        ui.add_space(6.0);
        let from = letters.len().saturating_sub(LAST + d.earlier);
        if from > 0 {
            ui.vertical_centered(|ui| {
                if quiet_button(ui, &t, tr(cx.lang, "letters.earlier")).clicked() {
                    d.earlier += LAST;
                }
            });
        }
        if letters.is_empty() {
            widgets::para(ui, &t, tr(cx.lang, "letters.first"));
        }
        let mut day = String::new();
        // The last one written here says in full how it stands.
        let latest = letters.iter().rev().find(|l| l.out).map(|l| l.n);
        for l in letters.iter().skip(from) {
            let on = clock::date(cx.lang, l.at, cx.now());
            if on != day {
                ui.add_space(12.0);
                ui.vertical_centered(|ui| widgets::note(ui, RichText::new(&on).size(12.5).color(t.dim)));
                day = on;
            }
            ui.add_space(8.0);
            one(ui, cx, d, l, latest == Some(l.n));
        }
        ui.add_space(8.0);
    });
    // Seen in the window: read.
    if ui.input(|i| i.focused || i.viewport().focused.is_none()) {
        for l in letters.iter().filter(|l| !l.out && l.state == State::Unread) {
            if d.read.insert(l.n) {
                cx.letters.tell(&format!("read {}", l.n));
            }
        }
    }
    let from = ui.cursor().top();
    ui.add_space(8.0);
    if stranger {
        meet(ui, cx, d, name);
    }
    write(ui, cx, d, view, name, letters.iter().any(|l| l.out && matches!(l.state, State::Arrived | State::Carried(_))));
    let took = ui.cursor().top() - from;
    if (took - under).abs() > 0.5 {
        ui.data_mut(|m| m.insert_temp(foot, took));
        ui.ctx().request_repaint();
    }
}

/// Whose letters these are, and what can be done about that name.
fn top(ui: &mut Ui, cx: &Cx<'_>, d: &mut Desk, view: &View, name: &str) {
    let (lang, t) = (cx.lang, cx.t);
    let (word, family) = called(view, name);
    let given = view.called(name).is_some();
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing = vec2(tokens::GAP, 2.0);
        let family = if given { strong() } else { family };
        ui.add(Label::new(RichText::new(&word).family(family).size(if given { t.look.section } else { t.look.text }).color(t.ink)).truncate().selectable(false));
        let said = view.talk(name).and_then(|k| k.letters.last()).is_some_and(|l| l.believer);
        mark(ui, cx, super::believes(cx, name, said));
    });
    if given {
        widgets::note(ui, RichText::new(name).family(FontFamily::Monospace).size(12.0).color(t.dim));
    }
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing = vec2(0.0, 0.0);
        ui.add_space(-tokens::PAD_SM);
        if quiet_button(ui, &t, tr(lang, if given { "letters.call.again" } else { "letters.call" })).clicked() {
            d.word = if d.word.is_some() { None } else { Some(view.called(name).unwrap_or_default().into()) };
        }
        widgets::copy(ui, &t, name, (tr(lang, "letters.copy"), tr(lang, "copied")));
        if quiet_button(ui, &t, tr(lang, "letters.block")).clicked() {
            d.sure = Some(Sure::Block(name.into()));
        }
    });
    if let Some(mut w) = d.word.take() {
        let mut done = false;
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = tokens::GAP;
            let wide = (ui.available_width() - widgets::button_width(ui, &t, tr(lang, "letters.call.keep")) - tokens::GAP - 4.0).min(300.0);
            let r = widgets::field(ui, &t, &mut w, tr(lang, "letters.call.hint"), wide, 1);
            if w.chars().count() > 32 {
                w = w.chars().take(32).collect();
            }
            let entered = r.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
            done = button(ui, &t, tr(lang, "letters.call.keep"), true, true).clicked() || entered;
        });
        widgets::para(ui, &t, tr(lang, "letters.call.about"));
        if done && !d.waits(&For::Call) {
            let word = w.split_whitespace().collect::<Vec<_>>().join(" ");
            let ticket = cx.letters.tell(format!("call {name} {word}").trim_end());
            d.waits.push((ticket, For::Call));
        }
        d.word = Some(w);
    }
    ui.add_space(6.0);
    widgets::divider(ui, &t);
}

/// What is asked of the first letters of a name nobody said yes to.
fn meet(ui: &mut Ui, cx: &Cx<'_>, d: &mut Desk, name: &str) {
    let (lang, t) = (cx.lang, cx.t);
    widgets::boxed(ui, &t, t.look.card, [t.raised, t.edge], egui::Margin::symmetric(14, 12), false, |ui| {
        ui.set_width(ui.available_width());
        widgets::note(ui, RichText::new(tr(lang, "letters.stranger")).size(t.look.label).color(t.ink));
        ui.add_space(8.0);
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing = vec2(tokens::GAP, tokens::GAP);
            if button(ui, &t, tr(lang, "letters.accept"), false, true).clicked() {
                cx.letters.tell(&format!("accept {name}"));
            }
            if widgets::danger_button(ui, &t, tr(lang, "letters.block"), true).clicked() {
                d.sure = Some(Sure::Block(name.into()));
            }
        });
    });
    ui.add_space(10.0);
}

/// The paper, the file to go with it, and what sends them.
fn write(ui: &mut Ui, cx: &Cx<'_>, d: &mut Desk, view: &View, name: &str, went: bool) {
    let (lang, t) = (cx.lang, cx.t);
    trouble(ui, &t, d);
    if own(cx, name) {
        widgets::para(ui, &t, tr(lang, "letters.whom.me"));
        return;
    }
    // Before it is written: it waits until they turn letters on.
    if view.on && !went && !view.readers.contains(name) {
        widgets::note(ui, RichText::new(tr(lang, "letters.not_on")).size(t.look.label).color(t.quiet));
        ui.add_space(6.0);
    }
    let asked = Id::unique("letters-file");
    match choose::answer(ui, asked) {
        Some(choose::Chosen::Path(p)) => drop(d.file.insert(name.into(), p)),
        Some(choose::Chosen::NoWindow) => d.trouble = Some(tr(lang, "letters.file.drop").into()),
        _ => {}
    }
    if let Some(p) = choose::dropped(ui) {
        d.file.insert(name.into(), p);
    }
    let (words, file) = (For::Words(name.into()), For::File(name.into()));
    let busy = d.waits(&words) || d.waits(&file);
    if let Some(path) = d.file.get(name).cloned() {
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 8.0;
            logo::icon(ui, "file", 18.0, t.dim);
            let shown = std::path::Path::new(&path).file_name().map_or_else(|| path.clone(), |f| f.to_string_lossy().into_owned());
            let wide = ui.available_width() - 90.0;
            ui.scope(|ui| {
                ui.set_max_width(wide);
                widgets::line(ui, RichText::new(shown).size(t.look.label).color(t.ink));
            });
            if quiet_button(ui, &t, tr(lang, "letters.file.not")).clicked() {
                d.file.remove(name);
            }
        });
    }
    let mut text = d.drafts.remove(name).unwrap_or_default();
    let hint = if choose::held_over(ui) { "letters.file.here" } else { "letters.hint" };
    let (r, keys) = paper(ui, &t, "letters-paper", &mut text, tr(lang, hint), 3);
    if std::mem::take(&mut d.focus) {
        r.request_focus();
    }
    ui.add_space(8.0);
    let anything = !text.trim().is_empty() || d.file.contains_key(name);
    let mut go = keys;
    ui.horizontal(|ui| {
        ui.add_space(-tokens::PAD_SM);
        if quiet_button(ui, &t, tr(lang, "letters.file")).clicked() {
            choose::ask(ui, asked, tr(lang, "letters.file"), true);
        }
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            go |= button(ui, &t, tr(lang, "letters.send"), true, anything && !busy && view.on).clicked();
        });
    });
    if go && anything && !busy && view.on {
        d.trouble = None;
        if !text.trim().is_empty() {
            d.waits.push((cx.letters.send(name, text.trim_end()), words));
        }
        if let Some(path) = d.file.get(name) {
            d.waits.push((cx.letters.send_file(name, path), file));
        }
        r.request_focus();
    }
    if !text.is_empty() {
        d.drafts.insert(name.into(), text);
    }
}

/// How a letter from here stands: in a few words, and in full.
fn stands(cx: &Cx<'_>, state: State) -> (String, String) {
    let lang = cx.lang;
    let of = |key: &str| (tr(lang, key).to_string(), tr(lang, &format!("{key}.full")).to_string());
    match state {
        State::Waiting => of("letters.waiting"),
        State::Sending => of("letters.sending"),
        State::Carried(n) => (tr(lang, "letters.carried").into(), say(lang, "letters.carried.full", &[&count(u64::from(n))])),
        State::Arrived => of("letters.arrived"),
        State::GaveUp => of("letters.gave_up"),
        State::Unread | State::Read | State::Unchecked => (String::new(), String::new()),
    }
}

/// One letter in a box of its own: from here at the right, from them at the left.
fn one(ui: &mut Ui, cx: &Cx<'_>, d: &mut Desk, l: &Letter, latest: bool) {
    let (lang, t) = (cx.lang, cx.t);
    let whole = ui.available_width() - 10.0;
    let pad = vec2(14.0, 10.0);
    let most = (whole * 0.82).min(560.0);
    let (fill, edge) = if l.out { (t.seal_tint, t.seal_edge) } else if t.look.hold == Hold::Card { (t.raised, t.edge) } else { (t.surface, t.edge) };
    let left = ui.cursor().left();
    let at = |wide: f32| if l.out { left + whole - wide } else { left };
    let draw = |ui: &mut Ui, size: egui::Vec2| {
        let (row, _) = ui.allocate_exact_size(vec2(whole, size.y), Sense::hover());
        let rect = Rect::from_min_size(pos2(at(size.x), row.top()), size);
        t.look.card.fill(ui.painter(), rect, fill);
        t.look.card.line(ui.painter(), rect, Stroke::new(t.look.line, edge), StrokeKind::Inside);
        rect
    };
    match &l.inside {
        Inside::Words(text, more) => {
            let long = text.chars().count() > LONG && !d.whole.contains(&l.n);
            let shown: String = if long { text.chars().take(LONG).chain("…".chars()).collect() } else { text.clone() };
            let format = TextFormat { font_id: FontId::proportional(t.look.text), color: t.ink, line_height: Some((t.look.text * 1.5).round()), ..TextFormat::default() };
            let mut job = LayoutJob::single_section(shown, format);
            job.wrap.max_width = most - 2.0 * pad.x;
            // An address without a space breaks anywhere rather than leaving its box.
            job.wrap.break_anywhere = false;
            let g = ui.painter().layout_job(job);
            let rect = draw(ui, g.size() + 2.0 * pad);
            let mut inner = ui.new_child(UiBuilder::new().max_rect(rect.shrink2(pad)).id_salt(("letter", l.n)));
            inner.add(Label::new(g).selectable(true));
            if long || *more {
                side(ui, whole, l.out, |ui| {
                    if long && quiet_button(ui, &t, tr(lang, "letters.all")).clicked() {
                        d.whole.insert(l.n);
                    }
                    if *more && !long {
                        save(ui, cx, d, l, "letter.txt");
                    }
                });
            }
        }
        Inside::File(name, size) => {
            let label = |text: &str, size: f32, colour: Color32| super::cut(ui, text, FontId::proportional(size), colour, most - 2.0 * pad.x - 34.0);
            let (g, about) = (label(name, t.look.text, t.ink), label(&bytes(*size), t.look.meta, t.dim));
            let wide = 34.0 + g.size().x.max(about.size().x) + 2.0 * pad.x;
            let tall = g.size().y + about.size().y + 2.0 * pad.y + 2.0;
            let rect = draw(ui, vec2(wide, tall)).shrink2(pad);
            let mut icon = ui.new_child(UiBuilder::new().max_rect(Rect::from_min_size(pos2(rect.left(), rect.center().y - 11.0), vec2(22.0, 22.0))));
            logo::icon(&mut icon, "file", 22.0, t.dim);
            let x = rect.left() + 34.0;
            let below = rect.top() + g.size().y + 2.0;
            ui.painter().galley(pos2(x, rect.top()), g, t.ink);
            ui.painter().galley(pos2(x, below), about, t.dim);
            if !l.out {
                side(ui, whole, false, |ui| save(ui, cx, d, l, name));
            }
        }
    }
    under(ui, cx, d, l, latest, whole);
}

/// A row on the side of the letter it is about.
fn side(ui: &mut Ui, whole: f32, out: bool, add: impl FnOnce(&mut Ui)) {
    let layout = if out { Layout::right_to_left(Align::Center) } else { Layout::left_to_right(Align::Center) };
    ui.allocate_ui_with_layout(vec2(whole, 30.0), layout, |ui| {
        ui.spacing_mut().item_spacing.x = 4.0;
        add(ui);
    });
}

/// What puts the file in a letter on this computer, or says where it is.
fn save(ui: &mut Ui, cx: &Cx<'_>, d: &mut Desk, l: &Letter, name: &str) {
    let (lang, t) = (cx.lang, cx.t);
    if let Some(path) = d.saved.get(&l.n) {
        let folder = path.parent().map(std::path::Path::to_path_buf);
        if choose::can_show() && quiet_button(ui, &t, tr(lang, "letters.file.show")).clicked() {
            folder.iter().for_each(|f| choose::show(f));
        }
        let where_ = path.file_name().map(|f| f.to_string_lossy().into_owned()).unwrap_or_default();
        widgets::line(ui, RichText::new(say(lang, "letters.file.saved", &[&where_])).size(t.look.meta).color(t.dim));
    } else if quiet_button(ui, &t, tr(lang, "letters.file.save")).clicked()
        && let Some(folder) = files::folder()
    {
        let path = files::free(&folder, name);
        d.waits.push((cx.letters.save(l.n, &path), For::Save(path.clone())));
        d.saved.insert(l.n, path);
    }
}

/// When it was written, how it stands, and what can be done with it.
fn under(ui: &mut Ui, cx: &Cx<'_>, d: &mut Desk, l: &Letter, latest: bool, whole: f32) {
    let (lang, t) = (cx.lang, cx.t);
    let (short, full) = stands(cx, l.state);
    let when = clock::time(lang, l.at);
    let mut said = if short.is_empty() { when } else { format!("{when}  {short}") };
    if l.state == State::Unchecked {
        said = format!("{said}  {}", tr(lang, "letters.unchecked"));
    }
    side(ui, whole, l.out, |ui| {
        let (rect, r) = ui.allocate_exact_size(vec2(26.0, 26.0), Sense::click());
        if r.hovered() || d.acts == Some(l.n) {
            t.look.small.fill(ui.painter(), rect, t.raised_strong);
        }
        widgets::focus_ring(ui, rect, &r, &t, t.look.small);
        let mut icon = ui.new_child(UiBuilder::new().max_rect(rect.shrink(5.0)));
        logo::icon(&mut icon, "ellipsis", 16.0, t.dim);
        r.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, tr(lang, "letters.more")));
        if r.on_hover_cursor(CursorIcon::PointingHand).clicked() {
            d.acts = if d.acts == Some(l.n) { None } else { Some(l.n) };
        }
        ui.add(Label::new(RichText::new(said).size(12.5).color(t.dim)).selectable(false));
    });
    if d.acts == Some(l.n) {
        side(ui, whole, l.out, |ui| {
            if quiet_button(ui, &t, tr(lang, "letters.delete")).clicked() {
                d.sure = Some(Sure::Delete(l.n));
            }
            if let Inside::Words(text, _) = &l.inside {
                widgets::copy(ui, &t, text, (tr(lang, "copy"), tr(lang, "copied")));
            }
        });
    }
    if latest && !full.is_empty() {
        let colour = if matches!(l.state, State::GaveUp) { t.bad } else { t.dim };
        let g = ui.painter().layout(full.clone(), FontId::proportional(t.look.meta), colour, (whole * 0.82).min(560.0));
        let (row, r) = ui.allocate_exact_size(vec2(whole, g.size().y + 2.0), Sense::hover());
        r.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Label, true, &full));
        ui.painter().galley(pos2(row.right() - g.size().x, row.top()), g, colour);
    }
}
