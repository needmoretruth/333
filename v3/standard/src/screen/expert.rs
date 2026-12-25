//! The node's settings, behind the expert switch: K and neighbours, the listen
//! address, the five ways in and direct addresses, encryption, the VPN lock,
//! the network duties, serving. They
//! apply when the node starts, so Apply saves them and restarts it.

use super::draft::{Draft, HISTORY_RANGE, NEIGHBOURS_RANGE, WATCH_RANGE, Wrong};
use super::{Cx, explained, setting};
use crate::catalog::{Lang, bytes, count, say, tr};
use crate::clock;
use crate::link::Order;
use crate::ui::tokens::Tokens;
use crate::ui::widgets::{self, button, card, divider, field, section, switch, tag};
use egui::{Id, RichText, Ui, vec2};

/// The text under a field that does not read.
fn wrong_line(ui: &mut Ui, lang: Lang, t: &Tokens, wrong: &[Wrong], which: Wrong) {
    if !wrong.contains(&which) {
        return;
    }
    let text = match which {
        Wrong::Watch => say(lang, "set.bad_number", &[&count(lang, WATCH_RANGE.0 as u64), &count(lang, WATCH_RANGE.1 as u64)]),
        Wrong::Neighbours => say(lang, "set.bad_number", &[&NEIGHBOURS_RANGE.0.to_string(), &NEIGHBOURS_RANGE.1.to_string()]),
        Wrong::History => say(lang, "set.bad_number", &[&HISTORY_RANGE.0.to_string(), &HISTORY_RANGE.1.to_string()]),
        _ => tr(lang, "set.bad_address").to_string(),
    };
    widgets::note(ui, RichText::new(text).size(t.look.meta).color(t.bad));
    ui.add_space(8.0);
}

/// A row with a switch bound to `value`.
fn toggle(ui: &mut Ui, cx: &Cx<'_>, key: &str, value: &mut bool, enabled: bool) {
    let lang = cx.lang;
    let t = cx.t;
    let (name, about) = (tr(lang, key), about_of(lang, key));
    let on = *value;
    if explained(ui, cx, key, name, about, |ui| switch(ui, &t, Id::unique(("set", key)), on, enabled, name).clicked()) {
        *value = !on;
    }
}

fn about_of(lang: Lang, key: &str) -> &'static str {
    let about = format!("{key}.about");
    let text = tr(lang, &about);
    if text == about { "" } else { text }
}

/// A row with a one-line field at its right.
fn short_field(ui: &mut Ui, cx: &Cx<'_>, key: &str, value: &mut String, hint: &str, width: f32) {
    let t = cx.t;
    let lang = cx.lang;
    explained(ui, cx, key, tr(lang, key), about_of(lang, key), |ui| field(ui, &t, value, hint, width, 1));
}

/// A row with its name, then a field of several lines across the card.
fn long_field(ui: &mut Ui, cx: &Cx<'_>, key: &str, value: &mut String, hint: &str) {
    let t = cx.t;
    let lang = cx.lang;
    explained(ui, cx, key, tr(lang, key), about_of(lang, key), |_| ());
    field(ui, &t, value, hint, ui.available_width(), 2);
    ui.add_space(12.0);
}

/// The round running: a ruler of 333 minutes (every third drawn, every 33rd
/// longer), the minutes gone in ink, now a bar in the orange.
fn ruler(ui: &mut Ui, t: &Tokens, done: f32) {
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

/// What the node counts for itself, which the first screen leaves out: its
/// neighbours, who took its leaf, the last contact, and the round running.
pub(super) fn figures(ui: &mut Ui, cx: &Cx<'_>) {
    let (lang, t) = (cx.lang, cx.t);
    let Some(s) = cx.snap.status.as_ref() else { return };
    section(ui, &t, tr(lang, "stat.title"));
    let at = |age: Option<u64>| age.map_or_else(|| "–".to_string(), |a| clock::when(lang, s.now.saturating_sub(a), s.now));
    let most = u64::try_from(cx.snap.settings.neighbours).unwrap_or(u64::MAX);
    let rows = [
        ("stat.leaf.took", say(lang, "stat.leaf.rounds", &[&count(lang, s.took_leaf.0), &count(lang, s.took_leaf.1)])),
        ("stat.neighbours", format!("{} ({})", count(lang, s.neighbours), say(lang, "stat.neighbours.of", &[&count(lang, most)]))),
        ("stat.praying.now", s.praying.map_or_else(|| "–".into(), |n| count(lang, n))),
        ("touch.dialled", at(s.contact_age)),
        ("touch.reached", at(s.reached_age)),
        ("stat.next", clock::when(lang, (s.epoch + 1) * s.net, s.now)),
    ];
    card(ui, &t, |ui| {
        for (i, (key, value)) in rows.into_iter().enumerate() {
            if i > 0 {
                divider(ui, &t);
            }
            setting(ui, cx, tr(lang, key), "", |ui| {
                ui.add(egui::Label::new(RichText::new(value).size(t.look.text).color(t.dim)).selectable(false));
            });
        }
        if let Some(p) = s.epoch_progress() {
            ruler(ui, &t, p);
            ui.add_space(16.0);
        }
    });
}

fn node_card(ui: &mut Ui, cx: &mut Cx<'_>, d: &mut Draft, wrong: &[Wrong]) {
    let (lang, t) = (cx.lang, cx.t);
    section(ui, &t, tr(lang, "set.node"));
    let s = cx.snap.status.as_ref();
    let epoch = s.map_or("–".to_string(), |s| count(lang, s.epoch));
    let watching = s.map_or("–".to_string(), |s| say(lang, "set.watching.value", &[&count(lang, s.watched), &count(lang, s.limit)]));
    let connections = s.map_or("–".to_string(), |s| say(lang, "set.connections.value", &[&count(lang, s.sealed), &count(lang, s.plain)]));
    card(ui, &t, |ui| {
        for (key, value) in [("set.epoch", epoch), ("set.watching", watching), ("set.connections", connections)] {
            explained(ui, cx, key, tr(lang, key), about_of(lang, key), |ui| {
                ui.add(egui::Label::new(RichText::new(value).size(t.look.text).color(t.dim)).selectable(false));
            });
            divider(ui, &t);
        }
        short_field(ui, cx, "set.watch", &mut d.watch, "3000", 96.0);
        wrong_line(ui, lang, &t, wrong, Wrong::Watch);
        divider(ui, &t);
        short_field(ui, cx, "set.neighbours", &mut d.neighbours, "8", 96.0);
        wrong_line(ui, lang, &t, wrong, Wrong::Neighbours);
        divider(ui, &t);
        short_field(ui, cx, "set.history", &mut d.history, "333", 96.0);
        wrong_line(ui, lang, &t, wrong, Wrong::History);
        divider(ui, &t);
        short_field(ui, cx, "set.listen", &mut d.listen, "IP:PORT", 180.0);
        wrong_line(ui, lang, &t, wrong, Wrong::Listen);
    });
}

fn ways_card(ui: &mut Ui, cx: &mut Cx<'_>, d: &mut Draft, wrong: &[Wrong]) {
    let (lang, t) = (cx.lang, cx.t);
    section(ui, &t, tr(lang, "set.ways"));
    card(ui, &t, |ui| {
        toggle(ui, cx, "set.nearby", &mut d.nearby, true);
        divider(ui, &t);
        long_field(ui, cx, "set.seeds", &mut d.seeds, "IP:PORT");
        wrong_line(ui, lang, &t, wrong, Wrong::Seeds);
        divider(ui, &t);
        toggle(ui, cx, "set.mainline", &mut d.mainline_dht, true);
        if d.mainline_dht {
            long_field(ui, cx, "set.mainline_nodes", &mut d.mainline, "HOST:PORT");
            wrong_line(ui, lang, &t, wrong, Wrong::Mainline);
        }
        divider(ui, &t);
        long_field(ui, cx, "set.meet", &mut d.meets, "HOST:PORT");
        wrong_line(ui, lang, &t, wrong, Wrong::Meets);
        divider(ui, &t);
        toggle(ui, cx, "set.defaults", &mut d.default_sources, true);
        divider(ui, &t);
        let hint = cx.home.join("contacts").display().to_string();
        short_field(ui, cx, "set.contacts", &mut d.contacts, &hint, 200.0);
        long_field(ui, cx, "set.direct", &mut d.direct, "IP:PORT");
        wrong_line(ui, lang, &t, wrong, Wrong::Direct);
    });
}

fn privacy_card(ui: &mut Ui, cx: &mut Cx<'_>, d: &mut Draft) {
    let (lang, t) = (cx.lang, cx.t);
    section(ui, &t, tr(lang, "set.privacy"));
    card(ui, &t, |ui| {
        toggle(ui, cx, "set.encrypt", &mut d.encrypt, true);
        divider(ui, &t);
        let encrypt = d.encrypt;
        toggle(ui, cx, "set.only", &mut d.only, encrypt);
    });
}

/// Pushing, passing on and answering lookups: on by default, the user's to turn
/// off (spec/stable.md 8 "Switches").
fn duties_card(ui: &mut Ui, cx: &mut Cx<'_>, d: &mut Draft) {
    let (lang, t) = (cx.lang, cx.t);
    section(ui, &t, tr(lang, "set.duties"));
    card(ui, &t, |ui| {
        toggle(ui, cx, "set.push", &mut d.push, true);
        divider(ui, &t);
        toggle(ui, cx, "set.relay", &mut d.relay, true);
        divider(ui, &t);
        toggle(ui, cx, "set.lookups", &mut d.lookups, true);
        ui.add_space(4.0);
        widgets::note(ui, RichText::new(tr(lang, "set.duties.note")).size(t.look.meta).color(t.dim));
        ui.add_space(12.0);
    });
}

fn serving_card(ui: &mut Ui, cx: &mut Cx<'_>, d: &mut Draft) {
    let (lang, t) = (cx.lang, cx.t);
    section(ui, &t, tr(lang, "set.serving"));
    let window = say(lang, "set.period.value", &["333"]);
    let caps = say(lang, "set.caps.value", &[&bytes(lang, n333_engine::SERVE_NODE), &bytes(lang, n333_engine::SERVE_PEER)]);
    card(ui, &t, |ui| {
        toggle(ui, cx, "set.serve", &mut d.serve, true);
        for (key, value) in [("set.period", window), ("set.caps", caps)] {
            divider(ui, &t);
            setting(ui, cx, tr(lang, key), "", |ui| {
                tag(ui, &t, tr(lang, "set.fixed"), t.dim);
                ui.add(egui::Label::new(RichText::new(value).size(t.look.meta).color(t.dim)).selectable(false));
            });
        }
    });
}

/// Whether the fields differ from what is saved.
pub(super) fn edited(cx: &Cx<'_>) -> bool {
    *cx.draft != Draft::of(&cx.snap.settings, &cx.snap.contacts)
}

/// Undo and Apply, in a bar at the foot of the window while the fields differ
/// from what is saved.
pub(super) fn apply_bar(ui: &mut Ui, cx: &mut Cx<'_>) {
    let (lang, t) = (cx.lang, cx.t);
    let saved = Draft::of(&cx.snap.settings, &cx.snap.contacts);
    let ready = cx.draft.to_settings(&cx.snap.settings, cx.home);
    let (mut undo, mut apply) = (false, false);
    card(ui, &t, |ui| {
        widgets::row(
            ui,
            52.0,
            |ui| {
                widgets::note(ui, RichText::new(tr(lang, "set.apply.note")).size(t.look.meta).color(t.dim));
            },
            |ui| {
                apply = button(ui, &t, tr(lang, "set.apply"), true, ready.is_some()).clicked();
                undo = button(ui, &t, tr(lang, "set.undo"), false, true).clicked();
            },
        );
    });
    if undo {
        *cx.draft = saved;
    }
    if apply && let Some((s, contacts)) = ready {
        cx.orders.push(Order::Apply(Box::new(s), contacts));
    }
}

/// The expert settings.
pub(super) fn settings(ui: &mut Ui, cx: &mut Cx<'_>) {
    let mut d = cx.draft.clone();
    let wrong = d.wrong();
    node_card(ui, cx, &mut d, &wrong);
    ways_card(ui, cx, &mut d, &wrong);
    privacy_card(ui, cx, &mut d);
    duties_card(ui, cx, &mut d);
    serving_card(ui, cx, &mut d);
    if d != *cx.draft {
        *cx.draft = d;
    }
}
