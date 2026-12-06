//! The node's state, the top of the window as the graph is the top of the
//! site's network page: whether the node is in touch and how, what happens next
//! in a sentence for someone who just made their node, then three figures (its
//! own leaf, the network's believers, its neighbours) over the epoch's ruler.
//! The epoch's own number and the connection counts mean nothing to a newcomer
//! and live in expert mode.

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
            Touch::Alone if tor_waits(s) => (text("node.tor"), t.quiet, String::new()),
            Touch::Alone => (text("node.alone"), t.quiet, text("touch.alone")),
        },
        (Node::Starting | Node::Unknown | Node::Running, _) => (text("node.starting"), t.quiet, String::new()),
        (Node::Restarting, _) => (text("node.restarting"), t.quiet, String::new()),
        (Node::Failed(why), _) => (text("node.stopped"), t.bad, say(lang, "node.failed", &[why])),
        (Node::Stopped, _) if !snap.has_identity => (text("node.no_home"), t.faint, text("node.no_home_about")),
        (Node::Stopped, _) => (text("node.stopped"), t.faint, String::new()),
    }
}

/// Whether the node goes through Tor and Tor is not ready yet.
fn tor_waits(s: &Status) -> bool {
    s.transport.as_ref().is_some_and(|(_, ready)| !ready)
}

/// What happens next, as the catalogue says it, while the node runs: Tor
/// connecting, nodes being found, the first leaf on its way, or a believer.
fn next(s: &Status) -> &'static str {
    match s.touch() {
        Touch::Alone if tor_waits(s) => "next.tor",
        Touch::Alone | Touch::Lost(_) => "next.alone",
        // A believer by its own record, and other nodes have its leaves.
        Touch::Dialled(_) | Touch::Reached(_) if s.own_standing && s.took_leaf.0 + s.took_leaf.1 > 0 => "next.believer",
        Touch::Dialled(_) | Touch::Reached(_) => "next.new",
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

/// The three figures, a dash while the node does not answer: the nodes that
/// took this node's leaf, the believers with those praying now, the neighbours;
/// then the time to the next epoch over its ruler.
fn figures(ui: &mut Ui, lang: Lang, t: &Tokens, s: Option<&Status>, most: usize) {
    let dash = "–";
    let took = s.map_or(dash.to_string(), |s| count(s.took_leaf.0));
    // The official count when the node gives it; an older node's own figures otherwise.
    let shown = |s: &Status| s.believers.unwrap_or(if s.exact { s.active } else { s.estimate });
    let believers = s.map_or(dash.to_string(), |s| if s.exact { count(shown(s)) } else { say(lang, "stat.about", &[&count(shown(s))]) });
    let praying = s.and_then(|s| s.praying).map_or(String::new(), |n| say(lang, "stat.praying", &[&count(n)]));
    let neighbours = s.map_or(dash.to_string(), |s| count(s.neighbours));
    let of = s.map_or(String::new(), |_| say(lang, "stat.neighbours.of", &[&count(u64::try_from(most).unwrap_or(u64::MAX))]));
    ui.columns(3, |cols| {
        let mut it = cols.iter_mut();
        if let Some(c) = it.next() {
            figure(c, t, tr(lang, "stat.leaf"), &took, if s.is_some() { tr(lang, "stat.leaf.took") } else { "" });
        }
        if let Some(c) = it.next() {
            figure(c, t, tr(lang, "stat.believers"), &believers, &praying);
        }
        if let Some(c) = it.next() {
            figure(c, t, tr(lang, "stat.neighbours"), &neighbours, &of);
        }
    });
    if let Some((p, s)) = s.and_then(|s| s.epoch_progress().map(|p| (p, s))) {
        ui.add_space(18.0);
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss, clippy::cast_precision_loss, reason = "seconds left in an epoch")]
        let left = ((1.0 - p) * s.net as f32).round() as u64;
        widgets::line(ui, RichText::new(say(lang, "stat.next", &[&ago(lang, left)])).size(tokens::META).color(t.faint));
        ui.add_space(4.0);
        epoch_ruler(ui, t, p);
    }
}

/// The state: the light and the state line, the line under it, what happens
/// next, then the figures over an ink rule. Flat on the ground, no card around it.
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
    let status = cx.snap.status.as_ref().filter(|_| cx.snap.node == Node::Running);
    let indented = |ui: &mut Ui, add: &dyn Fn(&mut Ui)| {
        ui.horizontal(|ui| {
            ui.add_space(28.0);
            ui.vertical(|ui| add(ui));
        });
    };
    if !under.is_empty() {
        indented(ui, &|ui| {
            widgets::line(ui, RichText::new(&under).size(tokens::TEXT).color(t.dim));
        });
    }
    if let Some(s) = status {
        ui.add_space(12.0);
        indented(ui, &|ui| {
            ui.add(egui::Label::new(RichText::new(tr(lang, next(s))).size(tokens::TEXT).color(t.ink)).wrap().selectable(false));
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_comes_next_follows_the_node() {
        let base = Status { net: 19_980, ..Status::default() };
        let tor = Status { transport: Some(("arti".into(), false)), ..base.clone() };
        assert_eq!(next(&tor), "next.tor");
        assert_eq!(next(&base), "next.alone");
        let touched = Status { contact_age: Some(5), ..base };
        assert_eq!(next(&touched), "next.new");
        assert_eq!(next(&Status { own_standing: true, ..touched.clone() }), "next.new", "no node took its leaf yet");
        assert_eq!(next(&Status { own_standing: true, took_leaf: (0, 2), ..touched }), "next.believer");
    }
}
