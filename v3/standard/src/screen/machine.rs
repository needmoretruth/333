//! What 333 takes of this computer ([`crate::machine`]): its memory and its disk,
//! each as one bar of its parts and a line for each; the files that can go, each
//! with what goes with it, asked once more; and keeping the whole history, which
//! helps the network most and is the user's to turn on.

use super::pages::{self, Page};
use super::{Cx, choose, section_explained, setting};
use crate::catalog::{Lang, bytes, say, tr};
use crate::link::{Node, Order};
use crate::machine::{Ask, Machine, Part, Spare};
use crate::ui::fonts::strong;
use crate::ui::tokens::{self, Tokens};
use crate::ui::widgets::{self, button, card, divider, para, quiet_button};
use egui::{Color32, Id, Label, Rect, RichText, Ui, vec2};
use std::sync::Arc;

/// Seconds between two measures while the page is open.
const EVERY: f64 = 3.0;

/// Less than this is not worth a button.
const WORTH: u64 = MB;

const MB: u64 = 1024 * 1024;

/// What an archive that keeps everything takes in a year whatever the network's size:
/// the chain of its own record, 12 MB, and once more in the signed copy it hands out
/// (`v3/modules/archive`, the test `sizes`).
const YEAR: u64 = 24 * MB;

/// And for each name in its first year, the copy too: 27 bytes for the rounds it
/// prayed in, 200 for its keys and its newest value, which do not grow.
const YEAR_OF_A_NAME: u64 = 460;

/// The row of the settings that leads here.
pub(super) fn door(ui: &mut Ui, cx: &mut Cx<'_>) {
    let (lang, t) = (cx.lang, cx.t);
    ui.add_space(t.look.gap_card);
    let press = |ui: &mut Ui| button(ui, &t, tr(lang, "machine.open"), false, true).clicked();
    if card(ui, &t, |ui| setting(ui, cx, tr(lang, "machine.title"), tr(lang, "machine.about"), press)) {
        pages::open(ui, Page::Machine);
    }
}

/// The colours of `parts`, the largest first: the oranges from the deepest for those
/// the bar shows, and one grey for the rest, too thin to be told apart in it.
fn shades(t: &Tokens, parts: &[u64]) -> Vec<Color32> {
    let [a, b, c, d, e] = t.facets;
    let all = parts.iter().sum::<u64>();
    let mut seen = [e, c, a, t.dim, d, b].into_iter();
    parts.iter().map(|n| if n.saturating_mul(100) >= all { seen.next().unwrap_or(t.dim) } else { t.edge_strong }).collect()
}

/// One bar of `parts`, each as wide as its share.
#[allow(clippy::cast_precision_loss, reason = "shares for drawing")]
fn bar(ui: &mut Ui, parts: &[u64], shades: &[Color32]) {
    let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), 14.0), egui::Sense::hover());
    let all = parts.iter().sum::<u64>().max(1) as f32;
    let mut from = rect.left();
    for (i, (n, shade)) in parts.iter().zip(shades).enumerate() {
        let to = (from + *n as f32 / all * rect.width()).min(rect.right());
        // A hair between two parts: neighbours of one colour family stay two.
        let gap = if i + 1 < parts.len() && to - from > 3.0 { 1.5 } else { 0.0 };
        ui.painter().rect_filled(Rect::from_min_max(egui::pos2(from, rect.top()), egui::pos2(to - gap, rect.bottom())), 0.0, *shade);
        from = to;
    }
}

/// A line of the list under a bar: the part's colour, its name, what it is, how much,
/// and before it the word that leads to its page (`see`); whether that was pressed.
fn part(ui: &mut Ui, cx: &Cx<'_>, shade: Color32, [name, about]: [&str; 2], n: u64, see: Option<&str>) -> bool {
    let t = cx.t;
    ui.add_space(9.0);
    let size = ui.painter().layout_no_wrap(bytes(cx.lang, n), egui::FontId::proportional(t.look.text), t.ink);
    let word = see.map_or(0.0, |w| widgets::menu_width(ui, &t, w, tokens::PAD_SM));
    let (left, right, top) = (ui.cursor().left(), ui.cursor().left() + ui.available_width(), ui.cursor().top());
    ui.painter().rect_filled(Rect::from_min_size(egui::pos2(left, top + 6.0), vec2(12.0, 12.0)), 0.0, shade);
    let wide = right - left - 22.0 - size.size().x - word - 14.0;
    ui.horizontal_top(|ui| {
        ui.spacing_mut().item_spacing.x = 0.0;
        ui.add_space(22.0);
        ui.vertical(|ui| {
            ui.set_width(wide);
            widgets::note(ui, RichText::new(name).size(t.look.text).color(t.ink));
            if !about.is_empty() {
                ui.add_space(2.0);
                widgets::note(ui, RichText::new(about).size(t.look.meta).color(t.dim));
            }
        });
    });
    let at = egui::pos2(right - size.size().x, top);
    let middle = top + size.size().y / 2.0;
    ui.painter().galley(at, size, t.ink);
    let pressed = see.is_some_and(|w| {
        let place = Rect::from_center_size(egui::pos2(at.x - word / 2.0 - 2.0, middle), vec2(word, t.look.control_sm));
        // Beside the row, not after it: the parent's cursor stays under the words.
        quiet_button(&mut ui.new_child(egui::UiBuilder::new().max_rect(place)), &t, w).clicked()
    });
    ui.add_space(9.0);
    pressed
}

/// `n` to the whole megabyte or gigabyte: a guess, or what others change too.
fn roughly(lang: Lang, n: u64) -> String {
    let said = bytes(lang, n);
    // Of a figure below a kilobyte the mark groups its digits.
    if n < 1024 { said } else { said.replace(".0", "").replace(",0", "") }
}

/// The figure over a bar: how much, and of what.
fn sum(ui: &mut Ui, cx: &Cx<'_>, n: u64, of: &str) {
    let t = cx.t;
    ui.add_space(14.0);
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing.x = 10.0;
        ui.add(Label::new(RichText::new(bytes(cx.lang, n)).family(strong()).size(t.look.hero).color(t.ink)).selectable(false));
        if !of.is_empty() {
            ui.add(Label::new(RichText::new(of).size(t.look.label).color(t.dim)).wrap().selectable(false));
        }
    });
    ui.add_space(12.0);
}

fn memory(ui: &mut Ui, cx: &Cx<'_>, m: &Machine) {
    let (lang, t) = (cx.lang, cx.t);
    section_explained(ui, cx, /* i */ "machine.memory");
    let mut parts: Vec<(String, String, u64)> = vec![(tr(lang, "machine.memory.app").into(), tr(lang, "machine.memory.app.about").into(), m.app)];
    if let Some(n) = m.node {
        parts.push((tr(lang, "machine.memory.node").into(), tr(lang, "machine.memory.node.about").into(), n));
    }
    let mut modules = m.modules.clone();
    modules.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.cmp(&b.0)));
    parts.extend(modules.into_iter().map(|(name, n)| (super::modules::called(cx, &name), String::new(), n)));
    card(ui, &t, |ui| {
        sum(ui, cx, m.uses(), &say(lang, "machine.memory.of", &[&roughly(lang, m.memory)]));
        let sizes: Vec<u64> = parts.iter().map(|p| p.2).collect();
        let shades = shades(&t, &sizes);
        bar(ui, &sizes, &shades);
        ui.add_space(6.0);
        for (i, ((name, about, n), shade)) in parts.iter().zip(&shades).enumerate() {
            if i > 0 {
                divider(ui, &t);
            }
            part(ui, cx, *shade, [name, about], *n, None);
        }
        if m.node.is_none() {
            divider(ui, &t);
            ui.add_space(10.0);
            let why = if cx.snap.node == Node::Running { "machine.memory.unknown" } else { "machine.memory.off" };
            widgets::note(ui, RichText::new(tr(lang, why)).size(t.look.meta).color(t.dim));
            ui.add_space(12.0);
        }
    });
}

/// The page a part of the disk is decided on, when there is one.
fn page_of(cx: &Cx<'_>, p: Part) -> Option<Page> {
    match p {
        Part::Share => (pages::carried(cx) && cx.has("share")).then_some(Page::Share),
        Part::Letters => super::letters::on(cx).then_some(Page::Letters),
        Part::Plugins => Some(Page::Plugins),
        Part::Updates => cx.has("update").then_some(Page::Update),
        Part::Own => Some(Page::Backup).filter(|_| cx.snap.has_identity),
        _ => None,
    }
}

fn disk(ui: &mut Ui, cx: &Cx<'_>, m: &Machine) {
    let (lang, t) = (cx.lang, cx.t);
    section_explained(ui, cx, /* i */ "machine.disk");
    let mut to = None;
    card(ui, &t, |ui| {
        let left = m.free.map(|f| say(lang, "machine.disk.free", &[&roughly(lang, f)])).unwrap_or_default();
        sum(ui, cx, m.fills(), &left);
        let sizes: Vec<u64> = m.disk.iter().map(|p| p.1).collect();
        let shades = shades(&t, &sizes);
        bar(ui, &sizes, &shades);
        ui.add_space(6.0);
        for (i, ((p, n), shade)) in m.disk.iter().zip(&shades).enumerate() {
            if i > 0 {
                divider(ui, &t);
            }
            let page = page_of(cx, *p);
            let words = [tr(lang, p.key()), tr(lang, &format!("{}.about", p.key()))];
            if part(ui, cx, *shade, words, *n, page.is_some().then(|| tr(lang, "machine.see"))) {
                to = page;
            }
        }
        divider(ui, &t);
        let at = cx.home.display().to_string();
        let open = setting(ui, cx, tr(lang, "machine.folder"), &at, |ui| {
            if choose::can_show() {
                button(ui, &t, tr(lang, "machine.folder.open"), false, true).clicked()
            } else {
                widgets::copy(ui, &t, &at, (tr(lang, "copy"), tr(lang, "copied")));
                false
            }
        });
        if open {
            choose::show(cx.home);
        }
    });
    if let Some(p) = to {
        pages::open(ui, p);
    }
}

/// The files that can go, when there are any worth it.
fn spare(ui: &mut Ui, cx: &mut Cx<'_>, m: &Machine) {
    let (lang, t) = (cx.lang, cx.t);
    let id = Id::unique("machine-clear");
    let asked: Option<Spare> = ui.data(|d| d.get_temp(id)).unwrap_or_default();
    let all: Vec<(Spare, u64)> = m.spare.iter().filter(|s| s.1 >= WORTH).copied().collect();
    if all.is_empty() {
        ui.data_mut(|d| d.remove_temp::<Option<Spare>>(id));
        return;
    }
    section_explained(ui, cx, /* i */ "machine.spare");
    let mut press = None;
    card(ui, &t, |ui| {
        for (i, (s, n)) in all.iter().enumerate() {
            if i > 0 {
                divider(ui, &t);
            }
            let about = tr(lang, &format!("{}.about", s.key()));
            if setting(ui, cx, tr(lang, s.key()), about, |ui| button(ui, &t, &say(lang, "machine.spare.clear", &[&bytes(lang, *n)]), false, true).clicked()) {
                press = Some(*s);
            }
        }
    });
    if press.is_some() {
        ui.data_mut(|d| d.insert_temp(id, press));
    }
    if let Some((s, n)) = asked.and_then(|s| all.iter().find(|x| x.0 == s)) {
        let (title, body) = (say(lang, "machine.spare.sure", &[tr(lang, s.key()), &bytes(lang, *n)]), tr(lang, &format!("{}.about", s.key())));
        if let Some(yes) =
            widgets::ask(ui, &t, id.with("ask"), &title, body, &say(lang, "machine.spare.clear", &[&bytes(lang, *n)]), tr(lang, "machine.spare.keep"))
        {
            ui.data_mut(|d| d.remove_temp::<Option<Spare>>(id));
            if yes {
                cx.orders.push(Order::Machine(Ask::Clear(*s)));
            }
        }
    }
}

/// Whether the archive is on, and whether it keeps all of it.
fn archive(cx: &Cx<'_>) -> Option<(bool, bool)> {
    cx.snap.installed.iter().find(|(n, _)| n == "archive")?;
    let on = cx.snap.pending.iter().find(|(n, _)| n == "archive").map_or_else(|| !cx.snap.off.iter().any(|n| n == "archive"), |(_, on)| *on);
    let full = cx.snap.settings.modules.iter().any(|(k, v)| k == "mod.archive.mode" && v == "full");
    Some((on, full))
}

/// What keeping all of the history takes in a year, by how many names pray now.
fn year(cx: &Cx<'_>) -> u64 {
    let s = cx.snap.status.as_ref();
    let names = s.map_or(1, |s| s.believers.unwrap_or(0).max(s.active).max(1));
    YEAR + names * YEAR_OF_A_NAME
}

/// Asks the user to keep all of the history of 333, with what it does and takes;
/// it turns nothing on by itself.
pub(super) fn whole_history(ui: &mut Ui, cx: &mut Cx<'_>) {
    let Some((on, full)) = archive(cx) else { return };
    let (lang, t) = (cx.lang, cx.t);
    section_explained(ui, cx, /* i */ "machine.history");
    let whole = on && full;
    let free =
        cx.snap.machine.as_ref().and_then(|m| m.free).map(|f| format!(" {}", say(lang, "machine.history.free", &[&roughly(lang, f)]))).unwrap_or_default();
    let mut press = false;
    card(ui, &t, |ui| {
        ui.add_space(14.0);
        widgets::note(ui, RichText::new(tr(lang, if whole { "machine.history.on" } else { "machine.history.ask" })).size(t.look.text).color(t.ink));
        ui.add_space(6.0);
        para(ui, &t, &format!("{}{free}", say(lang, "machine.history.takes", &[&roughly(lang, year(cx) / MB * MB)])));
        ui.add_space(14.0);
        press = if whole {
            quiet_button(ui, &t, tr(lang, "machine.history.stop")).clicked()
        } else {
            button(ui, &t, tr(lang, "machine.history.go"), true, true).clicked()
        };
        ui.add_space(16.0);
    });
    if press {
        cx.orders.push(Order::Set("archive".into(), "mode".into(), vec![if whole { "half" } else { "full" }.into()]));
        if !on {
            cx.orders.push(Order::Switch("archive".into(), true));
        }
    }
}

/// The page.
pub(super) fn show(ui: &mut Ui, cx: &mut Cx<'_>) {
    let (lang, t) = (cx.lang, cx.t);
    let title = RichText::new(tr(lang, "machine.title")).family(strong()).size(t.look.hero).color(t.ink);
    ui.add(Label::new(title).selectable(false));
    ui.add_space(tokens::GAP);
    let (id, now) = (Id::unique("machine-looked"), ui.input(|i| i.time));
    if now - ui.data(|d| d.get_temp::<f64>(id)).unwrap_or(f64::MIN) >= EVERY {
        ui.data_mut(|d| d.insert_temp(id, now));
        cx.orders.push(Order::Machine(Ask::Look));
    }
    ui.ctx().request_repaint_after(std::time::Duration::from_secs_f64(EVERY));
    let Some(m) = cx.snap.machine.as_ref().map(Arc::clone) else {
        ui.add_space(16.0);
        widgets::wait_run(ui, &t);
        return;
    };
    memory(ui, cx, &m);
    disk(ui, cx, &m);
    spare(ui, cx, &m);
    whole_history(ui, cx);
}
