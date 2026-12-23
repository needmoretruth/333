//! The node's state, under its name: whether the node is in touch and how, what happens next
//! in a sentence for someone who just made their node, then three figures (its
//! own leaf, the network's believers, its neighbours) over the epoch's ruler.
//! The epoch's own number and the connection counts mean nothing to a newcomer
//! and live in expert mode.

use super::{Cx, way};
use crate::catalog::{Lang, ago, count, say, tr};
use crate::entry::Pick;
use crate::link::{Node, Order};
use crate::status::{Round, Status, Touch};
use crate::ui::fonts::{self, strong};
use crate::ui::tokens::{self, Tokens};
use crate::ui::widgets::{self, button, light, row};
use egui::{Color32, RichText, Ui, vec2};

/// How a node that goes through Tor stands with it.
#[derive(Clone, Debug, PartialEq, Eq)]
enum TorWay {
    /// No Tor, or Tor is ready.
    Clear,
    /// Tor is connecting.
    Waiting,
    /// Tor has been connecting longer than a first connection takes.
    Slow,
    /// The Tor module cannot run, for this reason.
    Failed(String),
}

/// Seconds of connecting after which Tor is slow, not just starting.
const TOR_SLOW: f64 = 300.0;

/// How the node stands with Tor, `waited` seconds after the window first saw
/// it connecting.
fn tor_way(s: &Status, waited: f64) -> TorWay {
    let Some((name, false)) = s.transport.as_ref().map(|(n, ready)| (n.as_str(), *ready)) else { return TorWay::Clear };
    if let Some(why) = s.module(name).and_then(|m| m.problems.first()) {
        return TorWay::Failed(why.clone());
    }
    if waited >= TOR_SLOW { TorWay::Slow } else { TorWay::Waiting }
}

/// How long the window has seen Tor connecting, in seconds (none while it is
/// not), kept between frames.
fn tor_waited(ui: &Ui, s: &Status) -> f64 {
    let id = egui::Id::unique("tor-waiting-since");
    let now = ui.input(|i| i.time);
    if s.transport.as_ref().is_none_or(|(_, ready)| *ready) {
        ui.data_mut(|d| d.remove::<f64>(id));
        return 0.0;
    }
    let since = ui.data_mut(|d| *d.get_temp_mut_or_insert_with(id, || now));
    now - since
}

/// The state line, the colour of its light, and the line under it. The light
/// takes the tokens' dot colours (`n-yellow`, `n-red`), not the text colours
/// of the same tones, as the site's state dots do.
fn headline(cx: &Cx<'_>, way: &TorWay) -> (String, Color32, String) {
    let (lang, t, snap) = (cx.lang, cx.t, cx.snap);
    let text = |k: &str| tr(lang, k).to_string();
    match (&snap.node, &snap.status) {
        (Node::Running, Some(s)) if let Some(round) = s.round => round_headline(lang, &t, s, round),
        // Tor off in a home that ran through it, or how it ran unreadable: nothing leaves.
        (Node::Running, Some(Status { held: Some(tor), .. })) => (text(if tor.is_empty() { "node.lost_way" } else { "node.held" }), t.dot_bad, String::new()),
        // The VPN lock holds everything back while its VPN is off.
        (Node::Running, Some(Status { vpn: Some((name, false)), .. })) => (text("node.vpn_off"), t.dot_bad, say(lang, "touch.vpn_off", &[name])),
        (Node::Running, Some(s)) => match s.touch() {
            // In touch until a moment ago, and nothing leaves until Tor is back.
            Touch::Dialled(a) | Touch::Reached(a) if *way != TorWay::Clear => {
                let failed = matches!(way, TorWay::Failed(_));
                (
                    text(if failed { "node.tor.failed" } else { "node.tor" }),
                    if failed { t.dot_bad } else { t.dot_wait },
                    say(lang, "touch.lost", &[&ago(lang, a)]),
                )
            }
            Touch::Dialled(a) => (text(connected(s)), t.seal, say(lang, "touch.dialled", &[&ago(lang, a)])),
            Touch::Reached(a) => (text(connected(s)), t.seal, say(lang, "touch.reached", &[&ago(lang, a)])),
            Touch::Alone | Touch::Lost(_) if matches!(way, TorWay::Failed(_)) => (text("node.tor.failed"), t.dot_bad, String::new()),
            Touch::Lost(a) => (text("node.lost"), t.dot_bad, say(lang, "touch.lost", &[&ago(lang, a)])),
            Touch::Alone if *way != TorWay::Clear => (text("node.tor"), t.dot_wait, String::new()),
            Touch::Alone => (text("node.alone"), t.dot_wait, text("touch.alone")),
        },
        (Node::Starting | Node::Unknown | Node::Running, _) => (text("node.starting"), t.dot_wait, String::new()),
        (Node::Stopping, _) => (text("node.stopping"), t.dot_wait, String::new()),
        (Node::Restarting, _) => (text("node.restarting"), t.dot_wait, String::new()),
        (Node::Failed(why), _) => (text("node.stopped"), t.dot_bad, say(lang, "node.failed", &[why])),
        (Node::Stopped, _) if !snap.has_identity => (text("node.no_home"), t.faint, text("node.no_home_about")),
        (Node::Stopped, _) => (text("node.stopped"), t.faint, String::new()),
    }
}

/// The same while the node's own way is gone and its kill switch is off: the way it
/// goes meanwhile. Yellow: it works, and not the way its user chose.
fn round_headline(lang: Lang, t: &Tokens, s: &Status, round: Round) -> (String, Color32, String) {
    let text = |k: &str| tr(lang, k).to_string();
    let gone = if s.held.is_some() {
        "node.held"
    } else if s.transport.is_some() {
        "node.tor"
    } else {
        "node.vpn_gone"
    };
    let there = if round == Round::Vpn { "node.connected.vpn" } else { "node.direct" };
    match (round, s.touch()) {
        (Round::Soon, _) => (text(gone), t.dot_wait, String::new()),
        (_, Touch::Dialled(a)) => (text(there), t.dot_wait, say(lang, "touch.dialled", &[&ago(lang, a)])),
        (_, Touch::Reached(a)) => (text(there), t.dot_wait, say(lang, "touch.reached", &[&ago(lang, a)])),
        _ => (text("node.alone"), t.dot_wait, text("touch.alone")),
    }
}

/// What that means for its user, and what ends it.
const fn round_next(s: &Status, round: Round) -> &'static str {
    match (round, s.transport.is_some()) {
        (Round::Direct, true) if s.held.is_some() => "next.round.held",
        (Round::Direct, true) => "next.round.tor",
        (Round::Direct, false) => "next.round.vpn",
        (Round::Vpn, _) => "next.round.by_vpn",
        (Round::Soon, true) => "next.soon.tor",
        (Round::Soon, false) => "next.soon.vpn",
    }
}

/// The state line of a node in touch: through the VPN under the VPN lock.
fn connected(s: &Status) -> &'static str {
    if s.vpn.is_some() { "node.connected.vpn" } else { "node.connected" }
}

/// What happens next, as the catalogue says it, while the node runs: Tor off in a
/// home that ran through it, the VPN of the VPN lock off, Tor connecting, slow, or unable to start (a folder others can change, or
/// another reason), nodes being found, the first leaf on its way, or a believer.
fn next(s: &Status, way: &TorWay) -> &'static str {
    if let Some(round) = s.round {
        return round_next(s, round);
    }
    if let Some(tor) = &s.held {
        return if tor.is_empty() { "next.lost_way" } else { "next.held" };
    }
    if matches!(s.vpn, Some((_, false))) {
        return "next.vpn_off";
    }
    match (s.touch(), way) {
        (_, TorWay::Failed(why)) if why.to_lowercase().contains("permission") => "next.tor.folder",
        (_, TorWay::Failed(_)) => "next.tor.failed",
        (_, TorWay::Slow) => "next.tor.slow",
        (Touch::Alone, TorWay::Waiting) => "next.tor",
        (_, TorWay::Waiting) => "next.tor.again",
        (touch, _) => next_on_the_network(s, touch),
    }
}

/// What happens next once Tor is out of the way.
fn next_on_the_network(s: &Status, touch: Touch) -> &'static str {
    match touch {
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
/// a bar in the ecosystem's orange, the minutes to come in a hairline grey.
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

/// The buttons under a node that does not connect: `main`, when one press here
/// can mend it, and the way to the three choices below, which is the thing to do
/// when the screen has to ask (`pick`).
fn ways_on(ui: &mut Ui, cx: &mut Cx<'_>, main: Option<(&str, Order)>, pick: bool) {
    let (lang, t) = (cx.lang, cx.t);
    ui.add_space(12.0);
    let (go, other) = ui
        .horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing = vec2(tokens::GAP, tokens::GAP);
            let go = main.as_ref().is_some_and(|(key, _)| button(ui, &t, tr(lang, key), true, true).clicked());
            let other = tr(lang, if pick { "way.pick" } else { "way.other" });
            (go, button(ui, &t, other, pick, true).clicked())
        })
        .inner;
    if go {
        cx.orders.extend(main.map(|(_, order)| order));
    } else if other {
        way::seek(ui);
    }
}

/// What happens next, in a sentence, and under it what the user can do where the
/// node does not connect by itself.
fn guidance(ui: &mut Ui, cx: &mut Cx<'_>, s: &Status, way: &TorWay) {
    let (lang, t) = (cx.lang, cx.t);
    let key = next(s, way);
    let text = if key == "next.tor.folder" { say(lang, key, &[&cx.home.display().to_string()]) } else { tr(lang, key).to_string() };
    ui.add(egui::Label::new(RichText::new(text).size(tokens::TEXT).color(t.ink)).wrap().selectable(false));
    // What Tor said stays in the Connection card, a few lines below.
    match (&s.held, &s.vpn, way) {
        (Some(tor), _, _) => ways_on(ui, cx, (!tor.is_empty()).then(|| ("way.tor_on", Order::Way(Pick::Tor(Vec::new())))), tor.is_empty()),
        (None, Some((_, false)), _) if s.round.is_none() => ways_on(ui, cx, None, false),
        (None, _, TorWay::Failed(_)) => ways_on(ui, cx, Some(("button.retry", Order::Restart)), false),
        (None, _, TorWay::Slow) => ways_on(ui, cx, None, false),
        _ => {}
    }
}

/// The state, in a card as the shared one: the light and the state line, the
/// line under it, what happens next, then the figures under a hairline.
pub(super) fn card(ui: &mut Ui, cx: &mut Cx<'_>) {
    let (lang, t) = (cx.lang, cx.t);
    let status = cx.snap.status.as_ref().filter(|_| cx.snap.node == Node::Running);
    let way = status.map_or(TorWay::Clear, |s| tor_way(s, tor_waited(ui, s)));
    let (title, colour, under) = headline(cx, &way);
    let can_start = matches!(cx.snap.node, Node::Stopped | Node::Failed(_)) && cx.snap.has_identity;
    let ring = cx.ring;
    let mut start = false;
    ui.add_space(f32::from(tokens::CARD_X));
    widgets::panel(ui, &t, |ui| {
        ui.spacing_mut().item_spacing.y = 0.0;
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
        if let Some(s) = status {
            ui.add_space(12.0);
            ui.horizontal(|ui| {
                ui.add_space(28.0);
                ui.vertical(|ui| guidance(ui, cx, s, &way));
            });
        }
        ui.add_space(20.0);
        widgets::divider(ui, &t);
        ui.add_space(16.0);
        figures(ui, lang, &t, cx.snap.status.as_ref(), cx.snap.settings.neighbours);
    });
    if start {
        cx.orders.push(Order::Start);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::status::ModuleState;

    #[test]
    fn what_comes_next_follows_the_node() {
        let base = Status { net: 19_980, ..Status::default() };
        let tor = Status { transport: Some(("arti".into(), false)), ..base.clone() };
        let at = |s: &Status, waited: f64| next(s, &tor_way(s, waited));
        assert_eq!(at(&tor, 10.0), "next.tor");
        assert_eq!(at(&tor, 600.0), "next.tor.slow", "never connecting forever");
        assert_eq!(at(&base, 600.0), "next.alone");
        let touched = Status { contact_age: Some(5), ..base };
        assert_eq!(at(&touched, 0.0), "next.new");
        assert_eq!(at(&Status { own_standing: true, ..touched.clone() }, 0.0), "next.new", "no node took its leaf yet");
        assert_eq!(at(&Status { own_standing: true, took_leaf: (0, 2), ..touched.clone() }, 0.0), "next.believer");
        assert_eq!(at(&Status { held: Some("arti".into()), ..tor.clone() }, 600.0), "next.held", "Tor is off, not slow");
        assert_eq!(at(&Status { held: Some(String::new()), ..tor.clone() }, 0.0), "next.lost_way");
        let off = Status { vpn: Some(("wg0".into(), false)), ..touched.clone() };
        assert_eq!(at(&off, 0.0), "next.vpn_off", "the VPN lock holds everything back");
        let round = |s: &Status, r: Round| next(&Status { round: Some(r), ..s.clone() }, &TorWay::Clear);
        assert_eq!((round(&off, Round::Soon), round(&off, Round::Direct)), ("next.soon.vpn", "next.round.vpn"), "the kill switch off");
        assert_eq!((round(&tor, Round::Soon), round(&tor, Round::Direct)), ("next.soon.tor", "next.round.tor"));
        assert_eq!(round(&Status { held: Some("arti".into()), ..tor.clone() }, Round::Direct), "next.round.held");
        assert_eq!(connected(&Status { vpn: Some(("wg0".into(), true)), ..touched }), "node.connected.vpn");
    }

    #[test]
    fn a_tor_module_that_cannot_start_says_so() {
        let failing = |why: &str| {
            let module = ModuleState { name: "arti".into(), state: "running".into(), problems: vec![why.into()], ..ModuleState::default() };
            Status { net: 19_980, transport: Some(("arti".into(), false)), modules: vec![module], ..Status::default() }
        };
        let why = "tor: problem with filesystem permissions: Error while trying to access persistent state";
        let folder = failing(why);
        assert_eq!(tor_way(&folder, 0.0), TorWay::Failed(why.into()));
        assert_eq!(next(&folder, &tor_way(&folder, 0.0)), "next.tor.folder");
        let other = failing("module set arti lyrebird PATH");
        assert_eq!(next(&other, &tor_way(&other, 0.0)), "next.tor.failed");
    }
}
