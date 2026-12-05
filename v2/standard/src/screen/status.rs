//! The status card: whether the node is in touch and how, then three figures
//! (believers and the time to their next count, neighbours, encryption). The
//! epoch's own number means nothing to a person and lives in expert mode.

use super::Cx;
use crate::catalog::{Lang, ago, count, say, tr};
use crate::link::Node;
use crate::status::{Status, Touch};
use crate::ui::fonts::strong;
use crate::ui::tokens::{self, Tokens};
use crate::ui::widgets::{self, button, card_lit, divider, light, row};
use egui::{Color32, RichText, Ui, vec2};

/// The state line, its colour, the line under it, and how strongly its colour
/// lights the card.
fn headline(cx: &Cx<'_>) -> (String, Color32, String, f32) {
    let (lang, t, snap) = (cx.lang, cx.t, cx.snap);
    let text = |k: &str| tr(lang, k).to_string();
    let lit = if t.dark { 0.11 } else { 0.08 };
    match (&snap.node, &snap.status) {
        (Node::Running, Some(s)) => match s.touch() {
            Touch::Dialled(a) => (text("node.connected"), t.ok, say(lang, "touch.dialled", &[&ago(lang, a)]), lit),
            Touch::Reached(a) => (text("node.connected"), t.ok, say(lang, "touch.reached", &[&ago(lang, a)]), lit),
            Touch::Lost(a) => (text("node.lost"), t.bad, say(lang, "touch.lost", &[&ago(lang, a)]), lit),
            Touch::Alone => (text("node.alone"), t.quiet, text("touch.alone"), lit / 2.0),
        },
        (Node::Starting | Node::Unknown | Node::Running, _) => (text("node.starting"), t.quiet, String::new(), lit / 2.0),
        (Node::Restarting, _) => (text("node.restarting"), t.quiet, String::new(), lit / 2.0),
        (Node::Failed(why), _) => (text("node.stopped"), t.bad, say(lang, "node.failed", &[why]), lit / 2.0),
        (Node::Stopped, _) if !snap.has_identity => (text("node.no_home"), t.faint, text("node.no_home_about"), 0.0),
        (Node::Stopped, _) => (text("node.stopped"), t.faint, String::new(), 0.0),
    }
}

/// One figure: its name, the number, and a line under it.
fn figure(ui: &mut Ui, t: &Tokens, name: &str, value: &str, under: &str) {
    ui.spacing_mut().item_spacing.y = 2.0;
    widgets::line(ui, RichText::new(name).size(tokens::META).color(t.faint));
    widgets::line(ui, RichText::new(value).family(strong()).size(tokens::FIGURE).color(t.ink));
    // Wraps rather than cuts: a narrow window has a third of its width per
    // figure. Columns justify, and justified wrapped text spreads its letters,
    // so the line is laid out flush left.
    ui.with_layout(egui::Layout::top_down(egui::Align::Min), |ui| {
        ui.add(egui::Label::new(RichText::new(under).size(tokens::META).color(t.dim)).wrap().selectable(false));
    });
}

/// The thin bar of the epoch that has run.
fn epoch_bar(ui: &mut Ui, t: &Tokens, done: f32) {
    ui.add_space(4.0);
    let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width().min(96.0), 3.0), egui::Sense::hover());
    let round = egui::CornerRadius::same(2);
    ui.painter().rect_filled(rect, round, t.edge_strong);
    let mut filled = rect;
    filled.set_width(rect.width() * done.clamp(0.0, 1.0));
    ui.painter().rect_filled(filled, round, t.ink);
}

/// The three figures, a dash while the node does not answer: believers with
/// the time to the next count, neighbours, encryption.
fn figures(ui: &mut Ui, lang: Lang, t: &Tokens, s: Option<&Status>, most: usize) {
    let dash = "–";
    // The official count when the node gives it; an older node's own figures otherwise.
    let shown = |s: &Status| s.believers.unwrap_or(if s.exact { s.active } else { s.estimate });
    let believers = s.map_or(dash.to_string(), |s| if s.exact { count(shown(s)) } else { say(lang, "stat.about", &[&count(shown(s))]) });
    let left = s.and_then(|s| s.epoch_progress().map(|p| (p, s)));
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss, clippy::cast_precision_loss, reason = "seconds left in an epoch")]
    let next = left.map_or_else(
        // "present last epoch" names an older node's figure, not the official count.
        || if s.is_some_and(|s| s.believers.is_none()) { tr(lang, "stat.believers.exact").to_string() } else { String::new() },
        |(p, s)| say(lang, "stat.next", &[&ago(lang, ((1.0 - p) * s.net as f32).round() as u64)]),
    );
    // Praying now goes first under the believers: the two official counts side by side.
    let next = match s.and_then(|s| s.praying) {
        Some(n) if next.is_empty() => say(lang, "stat.praying", &[&count(n)]),
        Some(n) => format!("{}, {next}", say(lang, "stat.praying", &[&count(n)])),
        None => next,
    };
    let neighbours = s.map_or(dash.to_string(), |s| count(s.neighbours));
    let of = say(lang, "stat.neighbours.of", &[&count(u64::try_from(most).unwrap_or(u64::MAX))]);
    let enc = s.map_or(dash, |s| match s.encrypt.as_str() {
        "only" => tr(lang, "enc.only"),
        "off" => tr(lang, "enc.off"),
        _ => tr(lang, "enc.on"),
    });
    let enc_under = s.map_or(String::new(), |s| say(lang, "stat.encrypt.count", &[&count(s.sealed), &count(s.plain)]));
    ui.columns(3, |cols| {
        let mut it = cols.iter_mut();
        if let Some(c) = it.next() {
            figure(c, t, tr(lang, "stat.believers"), &believers, &next);
            if let Some((p, _)) = left {
                epoch_bar(c, t, p);
            }
        }
        if let Some(c) = it.next() {
            figure(c, t, tr(lang, "stat.neighbours"), &neighbours, if s.is_some() { &of } else { "" });
        }
        if let Some(c) = it.next() {
            figure(c, t, tr(lang, "stat.encrypt"), enc, &enc_under);
        }
    });
}

/// The status card.
pub(super) fn card(ui: &mut Ui, cx: &mut Cx<'_>) {
    let (lang, t) = (cx.lang, cx.t);
    let (title, colour, under, lit) = headline(cx);
    let can_start = matches!(cx.snap.node, Node::Stopped | Node::Failed(_)) && cx.snap.has_identity;
    let ring = cx.ring;
    let mut start = false;
    // The state's colour lights the card from the state light.
    let glow = (lit > 0.0).then_some((vec2(f32::from(tokens::CARD_X) + 7.0, 26.0), colour, lit));
    card_lit(ui, &t, glow, |ui| {
        ui.add_space(8.0);
        row(
            ui,
            36.0,
            |ui| {
                light(ui, colour, ring);
                ui.add_space(4.0);
                widgets::line(ui, RichText::new(&title).family(strong()).size(tokens::HERO).color(t.ink_strong));
            },
            |ui| {
                if can_start {
                    start = button(ui, &t, tr(lang, "button.start"), true, true).clicked();
                }
            },
        );
        if !under.is_empty() {
            ui.horizontal(|ui| {
                ui.add_space(26.0);
                widgets::line(ui, RichText::new(&under).size(tokens::META).color(t.dim));
            });
        }
        ui.add_space(14.0);
        divider(ui, &t);
        ui.add_space(12.0);
        figures(ui, lang, &t, cx.snap.status.as_ref(), cx.snap.settings.neighbours);
        ui.add_space(12.0);
    });
    if start {
        cx.orders.push(crate::link::Order::Start);
    }
}
