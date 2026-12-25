//! The choices of the letters: whose are shown, what is told to who wrote one, how much
//! of other people's this computer holds and carries, and who is blocked.

use super::super::{Cx, choose as files, plugins, setting};
use super::{Desk, For, called, trouble};
use crate::catalog::{bytes, say, tr};
use crate::letters::View;
use crate::ui::fonts::strong;
use crate::ui::tokens;
use crate::ui::widgets::{self, divider, quiet_button, switch};
use egui::{FontFamily, Id, Label, RichText, Ui, vec2};

/// The disk it may take, in MB.
const ROOMS: [u64; 4] = [100, 256, 1000, 5000];

/// What it may send and take in a day, in MB.
const DAYS: [u64; 4] = [100, 500, 2000, 10_000];

/// The work asked of a stranger's first letter: each step doubles it.
const WORKS: [(u64, &str); 5] =
    [(0, "letters.work.none"), (11, "letters.work.usual"), (14, "letters.work.more"), (17, "letters.work.much"), (20, "letters.work.most")];

fn choose(cx: &Cx<'_>, d: &mut Desk, key: &str, value: &str) {
    d.waits.push((cx.letters.tell(&format!("set {key} {value}")), For::Choice));
}

/// One of a few amounts, and the one set by other means beside them.
fn amounts(ui: &mut Ui, cx: &Cx<'_>, d: &mut Desk, key: &str, offered: [u64; 4], now: u64) {
    let mb = now / 1_000_000;
    let mut all: Vec<u64> = offered.to_vec();
    if !all.contains(&mb) && mb > 0 {
        all.push(mb);
        all.sort_unstable();
    }
    let word = |mb: u64| if mb >= 1000 { format!("{} GB", mb / 1000) } else { format!("{mb} MB") };
    let all: Vec<(u64, String)> = all.into_iter().map(|a| (a, word(a))).collect();
    few(ui, cx, d, key, &all, mb);
}

/// The few values `key` is offered, the one it has picked.
fn few(ui: &mut Ui, cx: &Cx<'_>, d: &mut Desk, key: &str, all: &[(u64, String)], now: u64) {
    let t = cx.t;
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing = vec2(6.0, 6.0);
        for (a, word) in all {
            let here = *a == now;
            let g = ui.painter().layout_no_wrap(word.clone(), egui::FontId::new(t.look.label, crate::ui::fonts::medium()), if here { t.ink } else { t.dim });
            let (rect, r) = ui.allocate_exact_size(vec2(g.size().x + 24.0, t.look.control_sm), egui::Sense::click());
            if here || r.hovered() {
                t.look.small.fill(ui.painter(), rect, if here { t.picked } else { t.raised });
            }
            t.look.small.line(ui.painter(), rect, egui::Stroke::new(t.look.line, if here { t.picked_edge } else { t.edge }), egui::StrokeKind::Inside);
            widgets::focus_ring(ui, rect, &r, &t, t.look.small);
            ui.painter().galley(rect.center() - g.size() / 2.0, g, t.ink);
            r.widget_info(|| egui::WidgetInfo::selected(egui::Role::RadioButton, true, here, word));
            if r.on_hover_cursor(egui::CursorIcon::PointingHand).clicked() && !here {
                choose(cx, d, key, &a.to_string());
            }
        }
    });
    ui.add_space(14.0);
}

/// What a notice on the desktop says of a new letter, if there is one.
fn notices(ui: &mut Ui, cx: &Cx<'_>, d: &mut Desk, now: &str) {
    let (lang, t) = (cx.lang, cx.t);
    setting(ui, cx, tr(lang, "letters.set.tell"), tr(lang, "letters.set.tell.about"), |_| ());
    for (word, name) in [("off", "letters.tell.off"), ("came", "letters.tell.came"), ("name", "letters.tell.name"), ("words", "letters.tell.words")] {
        let here = now == word || word == "off" && now == "ask";
        if widgets::option(ui, &t, tr(lang, name), "", here).clicked() && !here {
            choose(cx, d, "tell", word);
        }
        ui.add_space(6.0);
    }
}

pub(super) fn show(ui: &mut Ui, cx: &mut Cx<'_>, d: &mut Desk, view: &View) {
    let (lang, t) = (cx.lang, cx.t);
    ui.set_width(ui.available_width() - 10.0);
    ui.spacing_mut().item_spacing.y = 0.0;
    ui.add(Label::new(RichText::new(tr(lang, "letters.set")).family(strong()).size(t.look.section).color(t.ink)).selectable(false));
    ui.add_space(6.0);
    trouble(ui, &t, d);
    let f = &view.figures;
    notices(ui, cx, d, f.word("tell"));
    ui.add_space(8.0);
    divider(ui, &t);
    let believers = f.word("show") == "believers";
    let press = |ui: &mut Ui, id: &str, on: bool, name: &str| switch(ui, &t, Id::unique(("letters-set", id)), on, view.on, name).clicked();
    let name = tr(lang, "letters.set.believers");
    if setting(ui, cx, name, tr(lang, "letters.set.believers.about"), |ui| press(ui, "show", believers, name)) {
        choose(cx, d, "show", if believers { "all" } else { "believers" });
    }
    divider(ui, &t);
    let receipts = f.word("receipts") != "off";
    let name = tr(lang, "letters.set.receipts");
    if setting(ui, cx, name, tr(lang, "letters.set.receipts.about"), |ui| press(ui, "receipts", receipts, name)) {
        choose(cx, d, "receipts", if receipts { "off" } else { "on" });
    }
    divider(ui, &t);
    let held = say(lang, "letters.set.room.about", &[&bytes(lang, f.held())]);
    setting(ui, cx, tr(lang, "letters.set.room"), &held, |_| ());
    amounts(ui, cx, d, "room", ROOMS, f.number("room"));
    divider(ui, &t);
    let went = say(lang, "letters.set.traffic.about", &[&bytes(lang, f.number("sent") + f.number("taken"))]);
    setting(ui, cx, tr(lang, "letters.set.traffic"), &went, |_| ());
    amounts(ui, cx, d, "traffic", DAYS, f.number("traffic"));
    divider(ui, &t);
    setting(ui, cx, tr(lang, "letters.set.work"), tr(lang, "letters.set.work.about"), |_| ());
    let now = f.number("work");
    let mut works: Vec<(u64, String)> = WORKS.iter().map(|(n, key)| (*n, tr(lang, key).to_string())).collect();
    if !works.iter().any(|w| w.0 == now) {
        works.push((now, now.to_string()));
        works.sort_unstable();
    }
    few(ui, cx, d, "work", &works, now);
    divider(ui, &t);
    elsewhere(ui, cx, d, view.on);
    blocked(ui, cx, view);
}

/// The letters into a file for another computer, and out of one.
fn elsewhere(ui: &mut Ui, cx: &mut Cx<'_>, d: &mut Desk, on: bool) {
    let (lang, t) = (cx.lang, cx.t);
    let (out_id, in_id) = (Id::unique("letters-export"), Id::unique("letters-import"));
    let busy = d.waits(&For::Moved(true)) || d.waits(&For::Moved(false));
    let word = tr(lang, "letters.export.go");
    if setting(ui, cx, tr(lang, "letters.export"), tr(lang, "letters.export.about"), |ui| widgets::button(ui, &t, word, false, on && !busy).clicked()) {
        files::ask(ui, out_id, word, false);
    }
    if let Some(folder) = plugins::picked(ui, out_id).or_else(|| plugins::written(ui, cx, out_id, "share.by_hand")) {
        let to = free(std::path::Path::new(&folder));
        d.waits.push((cx.letters.tell(&format!("export {}", to.display())), For::Moved(true)));
    }
    let word = tr(lang, "letters.import.go");
    if setting(ui, cx, tr(lang, "letters.import"), tr(lang, "letters.import.about"), |ui| widgets::button(ui, &t, word, false, on && !busy).clicked()) {
        files::ask(ui, in_id, word, true);
    }
    if let Some(file) = plugins::picked(ui, in_id).or_else(|| plugins::written(ui, cx, in_id, "share.by_hand")) {
        d.waits.push((cx.letters.tell(&format!("import {file}")), For::Moved(false)));
    }
    if let Some(said) = &d.moved {
        widgets::note(ui, RichText::new(said).size(t.look.label).color(t.ink));
        ui.add_space(tokens::GAP);
    }
}

/// A file of this name in `folder` that is not there yet.
fn free(folder: &std::path::Path) -> std::path::PathBuf {
    let named = |n: u32| folder.join(if n == 1 { "333-letters.txt".to_string() } else { format!("333-letters-{n}.txt") });
    (1..1000).map(named).find(|p| !p.exists()).unwrap_or_else(|| named(1))
}

/// The names whose letters do not show, each with the way back.
fn blocked(ui: &mut Ui, cx: &Cx<'_>, view: &View) {
    let (lang, t) = (cx.lang, cx.t);
    let mut blocked: Vec<&String> = view.names.iter().filter(|(_, n)| n.blocked).map(|(id, _)| id).collect();
    if blocked.is_empty() {
        return;
    }
    blocked.sort();
    divider(ui, &t);
    ui.add_space(14.0);
    widgets::note(ui, RichText::new(tr(lang, "letters.set.blocked")).size(t.look.text).color(t.ink));
    for name in blocked {
        let (word, family) = called(view, name);
        let size = if family == FontFamily::Monospace { t.look.meta } else { t.look.text };
        let free = widgets::row(
            ui,
            t.look.control,
            |ui| drop(widgets::line(ui, RichText::new(word).family(family).size(size).color(t.ink))),
            |ui| quiet_button(ui, &t, tr(lang, "letters.unblock")).clicked(),
        );
        if free {
            cx.letters.tell(&format!("unblock {name}"));
        }
    }
    ui.add_space(tokens::GAP);
}
