//! The node's settings, behind the expert switch: K and neighbours, the listen
//! address, the five ways in and direct addresses, encryption, the VPN lock,
//! the network duties, serving. Each is a line of a table with what it was at first.
//! They apply when the node starts, so Apply saves them and restarts it.

use super::draft::{Draft, HISTORY_RANGE, NEIGHBOURS_RANGE, WATCH_RANGE, Wrong};
use super::pages::{self, Page};
use super::settings::{Group, place};
use super::table::{Set, about_of, heads, part, untouched, value};
use super::{Cx, with_mark};
use crate::catalog::{Lang, bytes, count, say, tr};
use crate::clock;
use crate::link::Order;
use crate::ui::tokens::Tokens;
use crate::ui::widgets::{self, Item, button, card, divider, section};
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
fn figures(ui: &mut Ui, cx: &Cx<'_>) {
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
        ("set.epoch", count(lang, s.epoch)),
        ("set.watching", say(lang, "set.watching.value", &[&count(lang, s.watched), &count(lang, s.limit)])),
        ("set.connections", say(lang, "set.connections.value", &[&count(lang, s.sealed), &count(lang, s.plain)])),
    ];
    card(ui, &t, |ui| {
        for (i, (key, value)) in rows.into_iter().enumerate() {
            if i > 0 {
                divider(ui, &t);
            }
            said(ui, cx, key, &value);
        }
        if let Some(p) = s.epoch_progress() {
            ruler(ui, &t, p);
            ui.add_space(16.0);
        }
    });
}

/// A line of the table that only says something.
fn said(ui: &mut Ui, cx: &Cx<'_>, key: &str, value: &str) {
    let t = cx.t;
    with_mark(ui, cx, key, Item::new(tr(cx.lang, key)).about(about_of(cx.lang, key)).value(value), |item, ui| item.show(ui, &t));
}

/// A switch in words.
fn word(cx: &Cx<'_>, on: bool) -> &'static str {
    tr(cx.lang, if on { "plugins.on" } else { "plugins.off" })
}

fn node_card(ui: &mut Ui, cx: &Cx<'_>, d: &mut Draft, wrong: &[Wrong]) {
    let (lang, t) = (cx.lang, cx.t);
    let f = untouched();
    section(ui, &t, tr(lang, "set.node"));
    card(ui, &t, |ui| {
        heads(ui, cx);
        value(ui, cx, d, "set.watch", part!(watch), &f.watch, |d| Set::Line(&mut d.watch, "3000".into(), 130.0));
        wrong_line(ui, lang, &t, wrong, Wrong::Watch);
        divider(ui, &t);
        value(ui, cx, d, "set.neighbours", part!(neighbours), &f.neighbours, |d| Set::Line(&mut d.neighbours, "8".into(), 130.0));
        wrong_line(ui, lang, &t, wrong, Wrong::Neighbours);
        divider(ui, &t);
        value(ui, cx, d, "set.history", part!(history), &f.history, |d| Set::Line(&mut d.history, "333".into(), 130.0));
        wrong_line(ui, lang, &t, wrong, Wrong::History);
        divider(ui, &t);
        value(ui, cx, d, "set.listen", part!(listen), &f.listen, |d| Set::Line(&mut d.listen, "IP:PORT".into(), 250.0));
        wrong_line(ui, lang, &t, wrong, Wrong::Listen);
    });
}

fn ways_card(ui: &mut Ui, cx: &Cx<'_>, d: &mut Draft, wrong: &[Wrong]) {
    let (lang, t) = (cx.lang, cx.t);
    let f = untouched();
    let hint = cx.home.join("contacts").display().to_string();
    section(ui, &t, tr(lang, "set.ways"));
    card(ui, &t, |ui| {
        heads(ui, cx);
        value(ui, cx, d, "set.nearby", part!(nearby), word(cx, f.nearby), |d| Set::Switch(&mut d.nearby, true));
        divider(ui, &t);
        value(ui, cx, d, "set.seeds", part!(seeds), &f.seeds, |d| Set::Lines(&mut d.seeds, "IP:PORT".into()));
        wrong_line(ui, lang, &t, wrong, Wrong::Seeds);
        divider(ui, &t);
        value(ui, cx, d, "set.mainline", part!(mainline_dht), word(cx, f.mainline_dht), |d| Set::Switch(&mut d.mainline_dht, true));
        if d.mainline_dht {
            divider(ui, &t);
            value(ui, cx, d, "set.mainline_nodes", part!(mainline), &f.mainline, |d| Set::Lines(&mut d.mainline, "HOST:PORT".into()));
            wrong_line(ui, lang, &t, wrong, Wrong::Mainline);
        }
        divider(ui, &t);
        value(ui, cx, d, "set.meet", part!(meets), &f.meets, |d| Set::Lines(&mut d.meets, "HOST:PORT".into()));
        wrong_line(ui, lang, &t, wrong, Wrong::Meets);
        divider(ui, &t);
        value(ui, cx, d, "set.defaults", part!(default_sources), word(cx, f.default_sources), |d| Set::Switch(&mut d.default_sources, true));
        divider(ui, &t);

        value(ui, cx, d, "set.contacts", part!(contacts), &f.contacts, |d| Set::Line(&mut d.contacts, hint, 250.0));
        divider(ui, &t);
        value(ui, cx, d, "set.direct", part!(direct), &f.direct, |d| Set::Lines(&mut d.direct, "IP:PORT".into()));
        wrong_line(ui, lang, &t, wrong, Wrong::Direct);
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

/// How many values differ from what is saved.
fn unsaved(cx: &Cx<'_>, saved: &Draft) -> usize {
    let d = &*cx.draft;
    [
        d.watch != saved.watch,
        d.neighbours != saved.neighbours,
        d.history != saved.history,
        d.listen != saved.listen,
        d.nearby != saved.nearby,
        d.seeds != saved.seeds,
        d.mainline_dht != saved.mainline_dht,
        d.mainline != saved.mainline,
        d.meets != saved.meets,
        d.default_sources != saved.default_sources,
        d.contacts != saved.contacts,
        d.direct != saved.direct,
        d.encrypt != saved.encrypt,
        d.only != saved.only,
        d.serve != saved.serve,
        d.push != saved.push,
        d.relay != saved.relay,
        d.lookups != saved.lookups,
    ]
    .into_iter()
    .filter(|c| *c)
    .count()
}

/// How many values wait to be applied, and the buttons that apply them or take them back.
pub(super) fn foot(ui: &mut Ui, cx: &mut Cx<'_>) {
    let (lang, t) = (cx.lang, cx.t);
    let saved = Draft::of(&cx.snap.settings, &cx.snap.contacts);
    let (n, bad) = (unsaved(cx, &saved), !cx.draft.wrong().is_empty());
    let ready = cx.draft.to_settings(&cx.snap.settings, cx.home).filter(|_| n > 0);
    let words = match n {
        0 => tr(lang, "set.none").to_string(),
        _ if bad => tr(lang, "set.wrong").to_string(),
        n => format!("{} {}", say(lang, "set.unsaved", &[&count(lang, n as u64)]), tr(lang, "set.apply.note")),
    };
    let (mut undo, mut apply) = (false, false);
    let (whole, _) = ui.allocate_exact_size(egui::vec2(ui.available_width(), t.look.control), egui::Sense::hover());
    let place = egui::Rect::from_x_y_ranges(super::settings::under(ui), whole.y_range());
    let mut ui = ui.new_child(egui::UiBuilder::new().max_rect(place));
    widgets::row(
        &mut ui,
        t.look.control,
        |ui| {
            let ink = if n == 0 {
                t.faint
            } else if bad {
                t.bad
            } else {
                t.ink
            };
            widgets::note(ui, RichText::new(words).size(t.look.label).color(ink));
        },
        |ui| {
            apply = n > 0 && button(ui, &t, tr(lang, "set.apply"), true, ready.is_some()).clicked();
            undo = n > 0 && button(ui, &t, tr(lang, "set.undo"), false, true).clicked();
        },
    );
    if undo {
        *cx.draft = saved;
    }
    if apply && let Some((s, contacts)) = ready {
        cx.orders.push(Order::Apply(Box::new(s), contacts));
    }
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
        let wrong = d.wrong();
        node_card(ui, cx, &mut d, &wrong);
        ways_card(ui, cx, &mut d, &wrong);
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
