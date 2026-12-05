//! The node's state, the top of the window as the graph is the top of the
//! site's network page: whether the node is in touch and how, then three figures
//! (believers and the time to their next count, neighbours, encryption). The
//! epoch's own number means nothing to a person and lives in expert mode.

use super::Cx;
use crate::catalog::{Lang, ago, count, say, tr};
use crate::link::Node;
use crate::status::{Status, Touch};
use crate::ui::fonts::{self, strong};
use crate::ui::tokens::{self, Tokens};
use crate::ui::widgets::{self, button, light, row, rule};
use egui::{Color32, RichText, Ui, vec2};

/// The state line, its colour, and the line under it.
fn headline(cx: &Cx<'_>) -> (String, Color32, String) {
    let (lang, t, snap) = (cx.lang, cx.t, cx.snap);
    let text = |k: &str| tr(lang, k).to_string();
    match (&snap.node, &snap.status) {
        (Node::Running, Some(s)) => match s.touch() {
            Touch::Dialled(a) => (text("node.connected"), t.seal, say(lang, "touch.dialled", &[&ago(lang, a)])),
            Touch::Reached(a) => (text("node.connected"), t.seal, say(lang, "touch.reached", &[&ago(lang, a)])),
            Touch::Lost(a) => (text("node.lost"), t.bad, say(lang, "touch.lost", &[&ago(lang, a)])),
            Touch::Alone => (text("node.alone"), t.quiet, text("touch.alone")),
        },
        (Node::Starting | Node::Unknown | Node::Running, _) => (text("node.starting"), t.quiet, String::new()),
        (Node::Restarting, _) => (text("node.restarting"), t.quiet, String::new()),
        (Node::Failed(why), _) => (text("node.stopped"), t.bad, say(lang, "node.failed", &[why])),
        (Node::Stopped, _) if !snap.has_identity => (text("node.no_home"), t.faint, text("node.no_home_about")),
        (Node::Stopped, _) => (text("node.stopped"), t.faint, String::new()),
    }
}

/// One figure: its name, the number, and a line under it.
fn figure(ui: &mut Ui, t: &Tokens, name: &str, value: &str, under: &str) {
    ui.spacing_mut().item_spacing.y = 2.0;
    widgets::line(ui, RichText::new(name).size(tokens::META).color(t.faint));
    widgets::line(ui, RichText::new(value).family(fonts::figure()).size(tokens::FIGURE).color(t.ink));
    ui.add_space(2.0);
    // Wraps rather than cuts: a narrow window has a third of its width per
    // figure. Columns justify, and justified wrapped text spreads its letters,
    // so the line is laid out flush left.
    ui.with_layout(egui::Layout::top_down(egui::Align::Min), |ui| {
        ui.add(egui::Label::new(RichText::new(under).size(tokens::META).color(t.dim)).wrap().selectable(false));
    });
}

/// The epoch running, as the site's network page draws it: a ruler of 333
/// minutes (every third drawn, every 33rd longer), the minutes gone in ink, now
/// a bar in the seal's colour, the minutes to come in a hairline grey.
fn epoch_ruler(ui: &mut Ui, t: &Tokens, done: f32) {
    let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), 22.0), egui::Sense::hover());
    let p = ui.painter();
    let minutes = 333_u16;
    let step = rect.width() / f32::from(minutes);
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss, reason = "a minute of 333")]
    let gone = ((done.clamp(0.0, 1.0) * f32::from(minutes)) as u16).min(minutes - 1);
    for m in (0..minutes).step_by(3) {
        let x = (rect.left() + (f32::from(m) + 0.5) * step).round() + 0.5;
        let tall = if m % 33 == 0 { 12.0 } else { 7.0 };
        let colour = if m < gone { t.ink } else { t.edge_strong };
        p.line_segment([egui::pos2(x, rect.bottom()), egui::pos2(x, rect.bottom() - tall)], egui::Stroke::new(1.0, colour));
    }
    let x = (rect.left() + (f32::from(gone) + 0.5) * step).round();
    p.rect_filled(egui::Rect::from_min_max(egui::pos2(x - 1.0, rect.top()), egui::pos2(x + 2.0, rect.bottom())), 0.0, t.seal);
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
        }
        if let Some(c) = it.next() {
            figure(c, t, tr(lang, "stat.neighbours"), &neighbours, if s.is_some() { &of } else { "" });
        }
        if let Some(c) = it.next() {
            figure(c, t, tr(lang, "stat.encrypt"), enc, &enc_under);
        }
    });
    if let Some((p, _)) = left {
        ui.add_space(18.0);
        epoch_ruler(ui, t, p);
    }
}

/// The state: the light and the state line, the line under it, then the
/// figures over an ink rule. Flat on the ground, no card around it.
pub(super) fn card(ui: &mut Ui, cx: &mut Cx<'_>) {
    let (lang, t) = (cx.lang, cx.t);
    let (title, colour, under) = headline(cx);
    let can_start = matches!(cx.snap.node, Node::Stopped | Node::Failed(_)) && cx.snap.has_identity;
    let ring = cx.ring;
    let mut start = false;
    ui.add_space(20.0);
    row(
        ui,
        40.0,
        |ui| {
            light(ui, colour, ring);
            ui.add_space(6.0);
            widgets::line(ui, RichText::new(&title).family(strong()).size(tokens::HERO).color(t.ink));
        },
        |ui| {
            if can_start {
                start = button(ui, &t, tr(lang, "button.start"), true, true).clicked();
            }
        },
    );
    if !under.is_empty() {
        ui.horizontal(|ui| {
            ui.add_space(28.0);
            widgets::line(ui, RichText::new(&under).size(tokens::TEXT).color(t.dim));
        });
    }
    ui.add_space(24.0);
    rule(ui, &t);
    ui.add_space(14.0);
    figures(ui, lang, &t, cx.snap.status.as_ref(), cx.snap.settings.neighbours);
    ui.add_space(4.0);
    if start {
        cx.orders.push(crate::link::Order::Start);
    }
}
