//! The letters with one name, the last at the foot, and the paper to write on.

use super::super::{Cx, choose};
use super::{Desk, For, Sure, called, dots, files, in_a_row, mark, own, paper, trouble, written};
use crate::catalog::{bytes, count, say, tr};
use crate::clock;
use crate::letters::{Inside, Letter, State, View};
use crate::ui::fonts::strong;
use crate::ui::logo;
use crate::ui::look::Hold;
use crate::ui::tokens;
use crate::ui::widgets::{self, button, quiet_button};
use egui::text::{LayoutJob, TextFormat};
use egui::{Align, Color32, FontFamily, FontId, Id, Label, Layout, Rect, RichText, ScrollArea, Sense, Stroke, StrokeKind, Ui, UiBuilder, pos2, vec2};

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
    d.alone = view.alone();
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
    seen(ui, cx, d, letters);
    let from = ui.cursor().top();
    ui.add_space(8.0);
    if stranger {
        meet(ui, cx, d, name);
    }
    write(ui, cx, d, view, name, letters.iter().any(|l| l.out));
    let took = ui.cursor().top() - from;
    if (took - under).abs() > 0.5 {
        ui.data_mut(|m| m.insert_temp(foot, took));
        ui.ctx().request_repaint();
    }
}

/// Those that came and show in the window in front are read.
fn seen(ui: &Ui, cx: &Cx<'_>, d: &mut Desk, letters: &[std::sync::Arc<Letter>]) {
    if ui.input(|i| i.focused || i.viewport().focused.is_none()) {
        for l in letters.iter().filter(|l| !l.out && l.state == State::Unread) {
            if d.read.insert(l.n) {
                cx.letters.tell(&format!("read {}", l.n));
            }
        }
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
        ui.add(
            Label::new(RichText::new(&word).family(family).size(if given { t.look.section } else { t.look.text }).color(t.ink)).truncate().selectable(false),
        );
        let said = view.talk(name).and_then(|k| k.letters.last()).is_some_and(|l| l.believer);
        mark(ui, cx, super::believes(cx, name, said));
        // A narrow window has its height for the letters.
        if d.narrow && dots(ui, &t, d.about, tr(lang, "home.more")) {
            d.about = !d.about;
        }
    });
    let all = !d.narrow || d.about;
    if given && all {
        widgets::note(ui, RichText::new(name).family(FontFamily::Monospace).size(12.0).color(t.dim));
    }
    if let Some(old) = view.was(name).next().filter(|_| all) {
        widgets::note(ui, RichText::new(crate::catalog::say(lang, "name.was", &[&super::super::home::short(old)])).size(12.0).color(t.dim));
    }
    let acts = |ui: &mut Ui| {
        if quiet_button(ui, &t, tr(lang, if given { "letters.call.again" } else { "letters.call" })).clicked() {
            d.word = if d.word.is_some() { None } else { Some(view.called(name).unwrap_or_default().into()) };
            d.focus |= d.word.is_some();
        }
        widgets::copy(ui, &t, name, (tr(lang, "letters.copy"), tr(lang, "copied")));
        if quiet_button(ui, &t, tr(lang, "letters.block")).clicked() {
            d.sure = Some(Sure::Block(name.into()));
        }
    };
    if all {
        ui.add_space(8.0);
        in_a_row(ui, acts);
    }
    if d.word.is_some() {
        call(ui, cx, d, name);
    }
    ui.add_space(6.0);
    widgets::divider(ui, &t);
}

/// The place to give the name a word of one's own.
fn call(ui: &mut Ui, cx: &Cx<'_>, d: &mut Desk, name: &str) {
    let (lang, t) = (cx.lang, cx.t);
    let mut w = d.word.take().unwrap_or_default();
    let mut done = false;
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing = vec2(tokens::GAP, tokens::GAP);
        // Beside the button where the hint has room there, over it where a narrow window has none.
        let beside = ui.available_width() - widgets::button_width(ui, &t, tr(lang, "letters.call.keep")) - tokens::GAP - 4.0;
        let wide = if beside < 260.0 { ui.available_width() } else { beside.min(320.0) };
        let r = widgets::field(ui, &t, &mut w, tr(lang, "letters.call.hint"), wide, 1);
        if std::mem::take(&mut d.focus) {
            r.request_focus();
        }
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

/// What is asked of the first letters of a name nobody said yes to.
fn meet(ui: &mut Ui, cx: &Cx<'_>, d: &mut Desk, name: &str) {
    let (lang, t) = (cx.lang, cx.t);
    widgets::boxed(ui, &t, t.look.card, [t.surface, t.edge_strong], egui::Margin::symmetric(14, 12), false, |ui| {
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
    // Before the first is written (the letter itself says it after): it waits until they turn letters on.
    // Alone, this computer cannot know whether they did.
    if view.on && !went && !view.readers.contains(name) {
        let key = if view.alone() { "letters.alone" } else { "letters.not_on" };
        widgets::note(ui, RichText::new(tr(lang, key)).size(t.look.label).color(t.quiet));
        ui.add_space(6.0);
    }
    let asked = Id::unique("letters-file");
    given(ui, cx, d, name, asked);
    let (words, file) = (For::Words(name.into()), For::File(name.into()));
    let busy = d.waits(&words) || d.waits(&file);
    let mut text = d.drafts.remove(name).unwrap_or_default();
    let hint = if choose::held_over(ui) { "letters.file.here" } else { "letters.hint" };
    let (r, keys) = paper(ui, &t, "letters-paper", &mut text, tr(lang, hint), 3);
    if std::mem::take(&mut d.focus) {
        r.request_focus();
    }
    ui.add_space(8.0);
    let anything = !text.trim().is_empty() || d.file.contains_key(name);
    let mut go = keys;
    in_a_row(ui, |ui| {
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
            d.waits.push((cx.letters.send(name, written(&text)), words));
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

/// Takes the file chosen or dropped, and shows the one that goes with the next letter.
fn given(ui: &mut Ui, cx: &Cx<'_>, d: &mut Desk, name: &str, asked: Id) {
    let (lang, t) = (cx.lang, cx.t);
    match choose::answer(ui, asked) {
        Some(choose::Chosen::Path(p)) => drop(d.file.insert(name.into(), p)),
        Some(choose::Chosen::NoWindow) => d.trouble = Some(tr(lang, "letters.file.drop").into()),
        _ => {}
    }
    if let Some(p) = choose::dropped(ui) {
        d.file.insert(name.into(), p);
    }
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
}

/// How a letter from here stands: in a few words, and in full. `alone`: no computer
/// that carries letters is connected ([`View::alone`]).
fn stands(cx: &Cx<'_>, state: State, alone: bool) -> (String, String) {
    let lang = cx.lang;
    let of = |key: &str| (tr(lang, key).to_string(), tr(lang, &format!("{key}.full")).to_string());
    match state {
        State::Waiting if alone => (tr(lang, "letters.waiting").into(), tr(lang, "letters.alone.full").into()),
        State::Waiting => of("letters.waiting"),
        State::Sending => of("letters.sending"),
        State::Carried(1) => (tr(lang, "letters.carried").into(), tr(lang, "letters.carried.one").into()),
        State::Carried(n) => (tr(lang, "letters.carried").into(), say(lang, "letters.carried.full", &[&count(lang, u64::from(n))])),
        // The word is all there is to say.
        State::Arrived => (tr(lang, "letters.arrived").into(), String::new()),
        State::GaveUp => of("letters.gave_up"),
        State::Unread | State::Read | State::Unchecked => (String::new(), String::new()),
    }
}

/// One letter in a box of its own: from here at the right, from them at the left.
fn one(ui: &mut Ui, cx: &Cx<'_>, d: &mut Desk, l: &Letter, latest: bool) {
    let whole = ui.available_width() - 10.0;
    match &l.inside {
        Inside::Words(text, more) => words(ui, cx, d, l, (text, *more), whole),
        Inside::File(name, size) => file(ui, cx, d, l, (name, *size), whole),
    }
    under(ui, cx, d, l, latest, whole);
}

/// The widest a letter gets in a row this `whole`.
fn most(whole: f32) -> f32 {
    (whole * 0.82).min(560.0)
}

/// The room around what is in a letter.
const PAD: egui::Vec2 = vec2(14.0, 10.0);

/// The box of a letter, on its side of the row.
fn boxed(ui: &mut Ui, cx: &Cx<'_>, l: &Letter, whole: f32, size: egui::Vec2) -> Rect {
    let t = cx.t;
    let (fill, edge) = if l.out {
        (t.seal_tint, t.seal_edge)
    } else if t.look.hold == Hold::Card {
        (t.raised, t.edge)
    } else {
        (t.surface, t.edge)
    };
    let (row, _) = ui.allocate_exact_size(vec2(whole, size.y), Sense::hover());
    let left = if l.out { row.right() - size.x } else { row.left() };
    let rect = Rect::from_min_size(pos2(left, row.top()), size);
    t.look.card.fill(ui.painter(), rect, fill);
    t.look.card.line(ui.painter(), rect, Stroke::new(t.look.line, edge), StrokeKind::Inside);
    rect
}

/// The words of a letter; whether there are `more` than came in the list.
fn words(ui: &mut Ui, cx: &Cx<'_>, d: &mut Desk, l: &Letter, (text, more): (&str, bool), whole: f32) {
    let (lang, t) = (cx.lang, cx.t);
    let long = text.chars().count() > LONG && !d.whole.contains(&l.n);
    let shown: String = if long { text.chars().take(LONG).chain("…".chars()).collect() } else { text.into() };
    let format =
        TextFormat { font_id: FontId::proportional(t.look.text), color: t.ink, line_height: Some((t.look.text * 1.5).round()), ..TextFormat::default() };
    let mut job = LayoutJob::single_section(shown, format);
    job.wrap.max_width = most(whole) - 2.0 * PAD.x;
    // An address without a space breaks anywhere rather than leaving its box.
    job.wrap.break_anywhere = false;
    let g = ui.painter().layout_job(job);
    let rect = boxed(ui, cx, l, whole, g.size() + 2.0 * PAD);
    let mut inner = ui.new_child(UiBuilder::new().max_rect(rect.shrink2(PAD)).id_salt(("letter", l.n)));
    inner.add(Label::new(g).selectable(true));
    if long || more {
        side(ui, whole, l.out, |ui| {
            if long && quiet_button(ui, &t, tr(lang, "letters.all")).clicked() {
                d.whole.insert(l.n);
            }
            if more && !long {
                save(ui, cx, d, l, "letter.txt");
            }
        });
    }
}

/// The file in a letter: its name and size, and what saves it.
fn file(ui: &mut Ui, cx: &Cx<'_>, d: &mut Desk, l: &Letter, (name, size): (&str, u64), whole: f32) {
    let t = cx.t;
    let label = |text: &str, size: f32, colour: Color32| super::cut(ui, text, FontId::proportional(size), colour, most(whole) - 2.0 * PAD.x - 34.0);
    let (g, about) = (label(name, t.look.text, t.ink), label(&bytes(cx.lang, size), t.look.meta, t.dim));
    let wide = 34.0 + g.size().x.max(about.size().x) + 2.0 * PAD.x;
    let tall = g.size().y + about.size().y + 2.0 * PAD.y + 2.0;
    let rect = boxed(ui, cx, l, whole, vec2(wide, tall)).shrink2(PAD);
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
    let (short, full) = stands(cx, l.state, d.alone);
    let when = clock::time(lang, l.at);
    let mut said = if short.is_empty() { when } else { format!("{when}  {short}") };
    if l.state == State::Unchecked {
        said = format!("{said}  {}", tr(lang, "letters.unchecked"));
    }
    side(ui, whole, l.out, |ui| {
        if dots(ui, &t, d.acts == Some(l.n), tr(lang, "letters.more")) {
            d.acts = if d.acts == Some(l.n) { None } else { Some(l.n) };
        }
        // A narrow window has room for two lines of it, not for one that long.
        ui.add(Label::new(RichText::new(said).size(12.5).color(t.dim)).selectable(false).wrap());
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
