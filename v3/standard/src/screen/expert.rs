//! The node's settings, behind the expert switch: K and neighbours, the listen
//! address, the five ways in and direct addresses, encryption, the VPN lock,
//! the network duties, serving. Each is a line of a table with what it was at first.
//! They apply when the node starts, so Apply saves them and restarts it.

use super::draft::{Draft, HISTORY_RANGE, NEIGHBOURS_RANGE, WATCH_RANGE, Wrong};
use super::pages::{self, Page};
use super::settings::{Group, place};
use super::table::{Set, about_of, heads, part, untouched, value};
use super::{Cx, apply, with_mark};
use crate::catalog::{bytes, count, say, tr};
use crate::clock;
use crate::ui::tokens::Tokens;
use crate::ui::widgets::{self, Item, card, divider, section};
use egui::{Id, RichText, Ui, vec2};

/// What is wrong with the value `key` as the fields hold it: it does not read, or the node
/// did not start with it.
pub(super) fn trouble(cx: &Cx<'_>, d: &Draft, key: &str) -> Option<String> {
    let lang = cx.lang;
    let which = match key {
        "set.watch" => Wrong::Watch,
        "set.neighbours" => Wrong::Neighbours,
        "set.history" => Wrong::History,
        "set.listen" => Wrong::Listen,
        "set.seeds" => Wrong::Seeds,
        "set.mainline_nodes" => Wrong::Mainline,
        "set.meet" => Wrong::Meets,
        "set.direct" => Wrong::Direct,
        "set.contacts" => return apply::fault(cx, d, true),
        _ => return None,
    };
    let (low, high) = match which {
        Wrong::Watch => WATCH_RANGE,
        Wrong::Neighbours => NEIGHBOURS_RANGE,
        Wrong::History => HISTORY_RANGE,
        _ => (0, 0),
    };
    if !d.wrong().contains(&which) {
        return if which == Wrong::Listen { apply::fault(cx, d, false) } else { None };
    }
    Some(if high > 0 { say(lang, "set.bad_number", &[&count(lang, low as u64), &count(lang, high as u64)]) } else { tr(lang, which.form()).into() })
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
/// neighbours, who took its leaf, the last contact, and the round running. While it is off
/// the lines stay, with nothing in those only it knows: what stands under them must not
/// move away from whoever is looking at it.
fn figures(ui: &mut Ui, cx: &Cx<'_>) {
    let (lang, t) = (cx.lang, cx.t);
    let s = cx.snap.status.as_ref();
    let none = || "–".to_string();
    let (now, net) = s.map_or_else(|| (n333_run_std::unix_now(), u64::from(cx.snap.settings.net.max(1))), |s| (s.now, s.net.max(1)));
    let epoch = s.map_or(now / net, |s| s.epoch);
    section(ui, &t, tr(lang, "stat.title"));
    let at = |age: Option<u64>| age.map_or_else(none, |a| clock::when(lang, now.saturating_sub(a), now));
    let most = u64::try_from(cx.snap.settings.neighbours).unwrap_or(u64::MAX);
    let rows = [
        ("stat.leaf.took", s.map_or_else(none, |s| say(lang, "stat.leaf.rounds", &[&count(lang, s.took_leaf.0), &count(lang, s.took_leaf.1)]))),
        ("stat.neighbours", s.map_or_else(none, |s| format!("{} ({})", count(lang, s.neighbours), say(lang, "stat.neighbours.of", &[&count(lang, most)])))),
        ("stat.praying.now", s.and_then(|s| s.praying).map_or_else(none, |n| count(lang, n))),
        ("touch.dialled", at(s.and_then(|s| s.contact_age))),
        ("touch.reached", at(s.and_then(|s| s.reached_age))),
        ("stat.next", clock::when(lang, (epoch + 1) * net, now)),
        ("set.epoch", count(lang, epoch)),
        ("set.watching", s.map_or_else(none, |s| say(lang, "set.watching.value", &[&count(lang, s.watched), &count(lang, s.limit)]))),
        ("set.connections", s.map_or_else(none, |s| say(lang, "set.connections.value", &[&count(lang, s.sealed), &count(lang, s.plain)]))),
    ];
    card(ui, &t, |ui| {
        for (i, (key, value)) in rows.into_iter().enumerate() {
            if i > 0 {
                divider(ui, &t);
            }
            said(ui, cx, key, &value);
        }
        #[allow(clippy::cast_precision_loss, reason = "a fraction for a bar")]
        ruler(ui, &t, (now.saturating_sub(epoch * net) as f32 / net as f32).min(1.0));
        ui.add_space(16.0);
    });
}

/// A line of the table that only says something.
fn said(ui: &mut Ui, cx: &Cx<'_>, key: &str, value: &str) {
    let t = cx.t;
    with_mark(ui, cx, key, Item::new(tr(cx.lang, key)).about(about_of(cx.lang, key)).value(value).keeps(300.0), |item, ui| item.show(ui, &t));
}

/// A switch in words.
fn word(cx: &Cx<'_>, on: bool) -> &'static str {
    tr(cx.lang, if on { "plugins.on" } else { "plugins.off" })
}

fn node_card(ui: &mut Ui, cx: &Cx<'_>, d: &mut Draft) {
    let (lang, t) = (cx.lang, cx.t);
    let f = untouched();
    section(ui, &t, tr(lang, "set.node"));
    card(ui, &t, |ui| {
        heads(ui, cx);
        value(ui, cx, d, "set.watch", part!(watch), &f.watch, |d| Set::Line(&mut d.watch, "3000".into(), 130.0));
        divider(ui, &t);
        value(ui, cx, d, "set.neighbours", part!(neighbours), &f.neighbours, |d| Set::Line(&mut d.neighbours, "8".into(), 130.0));
        divider(ui, &t);
        value(ui, cx, d, "set.history", part!(history), &f.history, |d| Set::Line(&mut d.history, "333".into(), 130.0));
        divider(ui, &t);
        value(ui, cx, d, "set.listen", part!(listen), &f.listen, |d| Set::Line(&mut d.listen, "IP:PORT".into(), 250.0));
    });
}

fn ways_card(ui: &mut Ui, cx: &Cx<'_>, d: &mut Draft) {
    let (lang, t) = (cx.lang, cx.t);
    let f = untouched();
    let hint = cx.home.join("contacts").display().to_string();
    section(ui, &t, tr(lang, "set.ways"));
    card(ui, &t, |ui| {
        heads(ui, cx);
        value(ui, cx, d, "set.nearby", part!(nearby), word(cx, f.nearby), |d| Set::Switch(&mut d.nearby, true));
        divider(ui, &t);
        value(ui, cx, d, "set.seeds", part!(seeds), &f.seeds, |d| Set::Lines(&mut d.seeds, "IP:PORT".into()));
        divider(ui, &t);
        value(ui, cx, d, "set.mainline", part!(mainline_dht), word(cx, f.mainline_dht), |d| Set::Switch(&mut d.mainline_dht, true));
        if d.mainline_dht {
            divider(ui, &t);
            value(ui, cx, d, "set.mainline_nodes", part!(mainline), &f.mainline, |d| Set::Lines(&mut d.mainline, "HOST:PORT".into()));
        }
        divider(ui, &t);
        value(ui, cx, d, "set.meet", part!(meets), &f.meets, |d| Set::Lines(&mut d.meets, "HOST:PORT".into()));
        divider(ui, &t);
        value(ui, cx, d, "set.defaults", part!(default_sources), word(cx, f.default_sources), |d| Set::Switch(&mut d.default_sources, true));
        divider(ui, &t);

        value(ui, cx, d, "set.contacts", part!(contacts), &f.contacts, |d| Set::Line(&mut d.contacts, hint, 250.0));
        divider(ui, &t);
        value(ui, cx, d, "set.direct", part!(direct), &f.direct, |d| Set::Lines(&mut d.direct, "IP:PORT".into()));
    });
}

fn privacy_card(ui: &mut Ui, cx: &Cx<'_>, d: &mut Draft) {
    let (lang, t) = (cx.lang, cx.t);
    let f = untouched();
    section(ui, &t, tr(lang, "set.privacy"));
    card(ui, &t, |ui| {
        heads(ui, cx);
        value(ui, cx, d, "set.encrypt", part!(encrypt), word(cx, f.encrypt), |d| Set::Switch(&mut d.encrypt, true));
        divider(ui, &t);
        value(ui, cx, d, "set.only", part!(only), word(cx, f.only), |d| {
            let encrypt = d.encrypt;
            Set::Switch(&mut d.only, encrypt)
        });
    });
}

/// Pushing, passing on and answering lookups: on by default, the user's to turn
/// off (spec/stable.md 8 "Switches").
fn duties_card(ui: &mut Ui, cx: &Cx<'_>, d: &mut Draft) {
    let (lang, t) = (cx.lang, cx.t);
    let f = untouched();
    section(ui, &t, tr(lang, "set.duties"));
    card(ui, &t, |ui| {
        heads(ui, cx);
        value(ui, cx, d, "set.push", part!(push), word(cx, f.push), |d| Set::Switch(&mut d.push, true));
        divider(ui, &t);
        value(ui, cx, d, "set.relay", part!(relay), word(cx, f.relay), |d| Set::Switch(&mut d.relay, true));
        divider(ui, &t);
        value(ui, cx, d, "set.lookups", part!(lookups), word(cx, f.lookups), |d| Set::Switch(&mut d.lookups, true));
        divider(ui, &t);
        value(ui, cx, d, "set.serve", part!(serve), word(cx, f.serve), |d| Set::Switch(&mut d.serve, true));
    });
    ui.add_space(10.0);
    widgets::note(ui, RichText::new(tr(lang, "set.duties.note")).size(t.look.meta).color(t.dim));
}

/// What nobody can set: the numbers every node has alike.
fn fixed_card(ui: &mut Ui, cx: &Cx<'_>) {
    let (lang, t) = (cx.lang, cx.t);
    section(ui, &t, tr(lang, "set.fixed"));
    let window = say(lang, "set.period.value", &["333"]);
    let caps = say(lang, "set.caps.value", &[&bytes(lang, n333_engine::SERVE_NODE), &bytes(lang, n333_engine::SERVE_PEER)]);
    card(ui, &t, |ui| {
        said(ui, cx, "set.period", &window);
        divider(ui, &t);
        said(ui, cx, "set.caps", &caps);
    });
}

/// Whether the expert's part of the settings is open with its values.
fn open(ui: &Ui, cx: &Cx<'_>) -> bool {
    *cx.expert && pages::open_now(ui.ctx()) == Page::Set(Group::Expert) && !super::chrome::before(cx)
}

/// The bar that applies the values has a place of its own under the page the whole time:
/// it comes over nothing, and nothing moves when the first value is changed.
pub(super) fn has_foot(ui: &Ui, cx: &Cx<'_>) -> bool {
    open(ui, cx)
}

/// The expert's part of the settings: its switch, the values of the node as a table, what
/// the node counts, every command, and the programs beside the node.
pub(super) fn show(ui: &mut Ui, cx: &mut Cx<'_>) {
    let (lang, t) = (cx.lang, cx.t);
    ui.add_space(12.0);
    let on = *cx.expert;
    let mut to = false;
    card(ui, &t, |ui| {
        place(ui, &t, "expert", |ui| {
            let item = Item::new(tr(lang, "expert")).icon("terminal").about(tr(lang, "expert.about"));
            if with_mark(ui, cx, "expert", item, |item, ui| item.switch(ui, &t, Id::unique("expert"), on, true)) {
                *cx.expert = !on;
            }
        });
        if on {
            divider(ui, &t);
            place(ui, &t, "tools.title", |ui| {
                to = Item::new(tr(lang, "tools.title")).icon("code").about(tr(lang, "tools.about")).open(ui, &t);
            });
        }
    });
    if to {
        pages::open(ui, Page::Tools);
    }
    if on {
        place(ui, &t, "stat.title", |ui| figures(ui, cx));
        let mut d = cx.draft.clone();
        node_card(ui, cx, &mut d);
        ways_card(ui, cx, &mut d);
        privacy_card(ui, cx, &mut d);
        duties_card(ui, cx, &mut d);
        fixed_card(ui, cx);
        if d != *cx.draft {
            *cx.draft = d;
        }
    }
    place(ui, &t, "section.modules", |ui| super::modules::list(ui, cx));
    super::parts::at(ui, cx, "expert");
}
