//! The card over the nodes: how many there are and whether all prayed this round, and
//! what 333 takes of this computer now.

use super::super::Cx;
use super::super::home::short;
use super::super::pages::{self, Page};
use super::super::settings::Group;
use super::{Stands, others, stands};
use crate::catalog::{ago, bytes, count, say, tr};
use crate::link::Order;
use crate::machine::Machine;
use crate::ui::fonts::{medium, strong};
use crate::ui::widgets::{self, button, card, divider, line, note, quiet_button};
use egui::{RichText, Ui, vec2};

/// The size of how many there are, the first thing to read here.
const MANY: f32 = 28.0;

/// `n` nodes, in words.
pub(super) fn many(cx: &Cx<'_>, n: usize) -> String {
    let n = u64::try_from(n).unwrap_or_default();
    say(cx.lang, "nodes.many", &[&count(cx.lang, n)])
}

/// Whether they prayed this round, in a sentence, and the colour of its light.
fn round(cx: &Cx<'_>) -> (String, egui::Color32) {
    let (lang, t) = (cx.lang, cx.t);
    let names = cx.snap.status.as_ref().map(|s| s.names.clone()).unwrap_or_default();
    let mine: Vec<_> = names.iter().filter(|n| n.mine).collect();
    let prayed = mine.iter().filter(|n| n.praying).count();
    let text = |k: &str| tr(lang, k).to_string();
    let all = if mine.len() == 1 { "nodes.prayed" } else { "nodes.all.prayed" };
    match stands(cx) {
        Stands::Off => (text("nodes.all.off"), t.faint),
        Stands::Between => (text("nodes.all.between"), t.faint),
        Stands::On if mine.is_empty() || prayed == 0 => (text("nodes.all.none"), t.faint),
        Stands::On if prayed == mine.len() => (text(all), t.dot_good),
        Stands::On => (say(lang, "nodes.all.some", &[&mine.len().to_string(), &prayed.to_string()]), t.faint),
    }
}

/// One of the three figures: what, how much, and of what.
fn figure(ui: &mut Ui, cx: &Cx<'_>, name: &str, much: Option<u64>, about: &str) {
    let t = cx.t;
    ui.spacing_mut().item_spacing.y = 0.0;
    line(ui, RichText::new(tr(cx.lang, name)).family(medium()).size(t.look.label).color(t.dim));
    ui.add_space(4.0);
    let (said, ink) = much.map_or_else(|| (tr(cx.lang, "nodes.measuring").to_string(), t.dim), |n| (bytes(cx.lang, n), t.ink));
    line(ui, RichText::new(said).family(strong()).size(if much.is_some() { 26.0 } else { t.look.text }).color(ink));
    ui.add_space(4.0);
    if !about.is_empty() {
        note(ui, RichText::new(about).size(t.look.meta).color(t.dim));
    }
}

/// What 333 takes: memory by who holds it, disk by how much is left, and the traffic
/// since the node started.
fn figures(ui: &mut Ui, cx: &Cx<'_>, m: Option<&Machine>) {
    let lang = cx.lang;
    let of = m.map(|m| {
        let node = m.node.map(|n| format!("{} {}", tr(lang, "nodes.memory.node"), bytes(lang, n)));
        let modules: u64 = m.modules.iter().map(|x| x.1).sum();
        let modules = (modules > 0).then(|| format!("{} {}", tr(lang, "nodes.memory.modules"), bytes(lang, modules)));
        let window = format!("{} {}", tr(lang, "nodes.memory.window"), bytes(lang, m.app));
        node.into_iter().chain([window]).chain(modules).collect::<Vec<_>>().join(", ")
    });
    let left = m.and_then(|m| m.free).map(|f| say(lang, "machine.disk.free", &[&bytes(lang, f)]));
    let traffic = cx.snap.status.as_ref().filter(|_| stands(cx) == Stands::On).and_then(|s| s.traffic.map(|t| (t, s.now.saturating_sub(t.since))));
    let since = traffic.map(|(x, up)| say(lang, "nodes.traffic.since", &[&ago(lang, up), &bytes(lang, x.sent), &bytes(lang, x.received)]));
    let off = tr(lang, "nodes.traffic.off").to_string();
    let traffic_about = if stands(cx) == Stands::Off { off } else { since.unwrap_or_default() };
    let all = [
        ("machine.memory", m.map(Machine::uses), of.unwrap_or_default()),
        ("machine.disk", m.map(Machine::fills), left.unwrap_or_default()),
        ("nodes.traffic", if stands(cx) == Stands::Off { Some(0) } else { traffic.map(|(x, _)| x.sent + x.received) }, traffic_about),
    ];
    if ui.available_width() < 620.0 {
        for (i, (name, n, about)) in all.iter().enumerate() {
            ui.add_space(if i > 0 { 16.0 } else { 0.0 });
            figure(ui, cx, name, *n, about);
        }
        return;
    }
    ui.spacing_mut().item_spacing.x = 28.0;
    ui.columns(3, |uis| {
        for (ui, (name, n, about)) in uis.iter_mut().zip(&all) {
            // The columns would stretch the lines of a text to their width.
            ui.with_layout(egui::Layout::top_down(egui::Align::Min), |ui| figure(ui, cx, name, *n, about));
        }
    });
}

/// How many nodes, and whether they prayed.
fn words(ui: &mut Ui, cx: &Cx<'_>, all: usize) {
    let t = cx.t;
    let (said, dot) = round(cx);
    widgets::centred(ui, |ui| {
        line(ui, RichText::new(many(cx, all)).family(strong()).size(MANY).color(t.ink));
        ui.add_space(6.0);
        ui.horizontal_top(|ui| {
            ui.spacing_mut().item_spacing.x = 8.0;
            ui.vertical(|ui| {
                ui.add_space(4.0);
                widgets::light(ui, dot, None);
            });
            note(ui, RichText::new(&said).size(t.look.text).color(t.ink));
        });
    });
}

/// Whether [`buttons`] draws any.
fn has_buttons(ui: &Ui, cx: &Cx<'_>, may: bool) -> bool {
    stands(cx) == Stands::Off || (may && !super::add::open(ui))
}

/// The way to more nodes, and the switch while 333 is off.
fn buttons(ui: &mut Ui, cx: &mut Cx<'_>, may: bool) {
    let (lang, t) = (cx.lang, cx.t);
    let off = stands(cx) == Stands::Off;
    ui.spacing_mut().item_spacing = vec2(10.0, 10.0);
    if may && !super::add::open(ui) && button(ui, &t, tr(lang, "nodes.add.go"), !off, true).clicked() {
        super::add::begin(ui);
    }
    if off && button(ui, &t, tr(lang, "home.on"), true, true).clicked() {
        cx.orders.push(Order::Start);
    }
}

/// The card, with the button that opens the way to more of them.
pub(super) fn show(ui: &mut Ui, cx: &mut Cx<'_>, m: Option<&Machine>) {
    let (lang, t) = (cx.lang, cx.t);
    let own = cx.snap.names.own.clone();
    let all = own.len() + others(cx).len();
    let may = !super::super::apart::away(ui, cx);
    let mut to = false;
    card(ui, &t, |ui| {
        ui.add_space(14.0);
        if ui.available_width() < 660.0 {
            words(ui, cx, all);
            if has_buttons(ui, cx, may) {
                ui.add_space(14.0);
                ui.horizontal_wrapped(|ui| buttons(ui, cx, may));
            }
        } else {
            let mut at = egui::Rect::NOTHING;
            widgets::row(ui, MANY * 1.35 + 34.0, |ui| words(ui, cx, all), |ui| at = ui.max_rect());
            let mut right = ui.new_child(egui::UiBuilder::new().max_rect(at).layout(egui::Layout::right_to_left(egui::Align::Center)));
            buttons(&mut right, cx, may);
        }
        if let Some(first) = own.first().filter(|_| all > 1) {
            ui.add_space(10.0);
            note(ui, RichText::new(say(lang, "nodes.whose", &[&short(first)])).size(t.look.label).color(t.dim));
        }
        ui.add_space(16.0);
        divider(ui, &t);
        ui.add_space(18.0);
        figures(ui, cx, m);
        ui.add_space(16.0);
        to = quiet_button(ui, &t, tr(lang, "nodes.details")).clicked();
        ui.add_space(8.0);
    });
    if to {
        pages::open(ui, Page::Set(Group::Space));
    }
}
