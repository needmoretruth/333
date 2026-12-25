//! The page of one plugin: its picture and its switch, what happens before it takes the
//! node to Tor, what is in it with a switch each, the settings its user has kept to
//! themselves, and handing it on, going back a version and removing it.

use super::super::pages::{self, Page};
use super::super::{Cx, away, choose, parts, setting};
use super::found::question;
use super::{bring, cards, list, make, named, newer, number, picked, unseen, valued, written};
use crate::catalog::{say, tr};
use crate::link::{Order, renames};
use crate::plugins::{Ask, Name, is_ours, sets, short};
use crate::ui::fonts::strong;
use crate::ui::widgets::{Item, ask, banner, button, card, choices, danger_button, divider, note, panel, para, quiet_button, section};
use egui::{Id, Label, RichText, Ui};
use n333_modkit::Way;
use n333_plugin::names::CONNECTION;
use n333_plugin::store::{Ask as Question, Entry, Shown, asks};
use std::collections::{BTreeMap, BTreeSet};

/// Something to be switched once its user has said yes to what it asks.
#[derive(Clone)]
struct Waits {
    /// The plugin.
    id: String,
    order: Ask,
    open: Vec<Question>,
    /// The name it goes on under on Tor, when that is to be chosen.
    name: Option<Name>,
}

impl Waits {
    /// The order, once everything was answered.
    fn answered(self) -> Order {
        let mut order = self.order;
        if let (Ask::On(.., name) | Ask::Module(.., name), Some(chosen)) = (&mut order, self.name) {
            *name = chosen;
        }
        Order::Plugin(order)
    }
}

fn waits_id() -> Id {
    Id::unique("plugin-waits")
}

/// The page of the plugin numbered `n`.
pub(super) fn show(ui: &mut Ui, cx: &mut Cx<'_>, n: u64) {
    let plan = std::sync::Arc::clone(&cx.snap.plugins.plan);
    let Some(p) = plan.plugins.iter().find(|p| number(&p.entry.id) == n) else { return };
    let (lang, t, id) = (cx.lang, cx.t, &p.entry.id);
    answer(ui, cx);
    head(ui, cx, p);
    which_name(ui, cx, id);
    again(ui, cx, p);
    newer::row(ui, cx, p);
    if !is_ours(p.entry.key.as_deref()) && p.entry.making.is_none() && !mine(cx, p) {
        ui.add_space(t.look.gap_card);
        banner(ui, &t, |ui| note(ui, RichText::new(tr(lang, "plugins.own_risk")).size(t.look.label).color(t.ink)));
    }
    // Those of one that is off are shown as they are when it is on.
    let as_on = p.opened.as_ref().map(|o| o.units(&Entry { on: true, ..p.entry.clone() })).unwrap_or_default();
    if !as_on.is_empty() {
        section(ui, &t, tr(lang, "plugins.inside"));
        if let Some((path, to)) = list::show(ui, cx, id, &as_on) {
            let mut switched: BTreeMap<String, bool> = p.entry.switched.clone();
            switched.insert(path.clone(), to);
            let entry = Entry { switched, ..p.entry.clone() };
            let id = id.clone();
            once(cx, Some(ui), p, &entry, |yes| Ask::Module(id, path, to, yes, Name::Keep));
        }
    }
    by_hand(ui, cx, p);
    log(ui, cx, p);
    section(ui, &t, tr(lang, "plugins.this"));
    card(ui, &t, |ui| last(ui, cx, p));
    make::came(ui, cx);
}

/// Its picture beside its words, or over them in a narrow window, and its switch.
fn head(ui: &mut Ui, cx: &mut Cx<'_>, p: &Shown) {
    let t = cx.t;
    let whole = ui.available_width();
    let picture = cards::drawn(cx, p);
    let beside = whole >= 720.0 && picture.is_some();
    let wide = if beside { (whole * 0.5).floor() } else { whole.min(620.0) };
    let name = cards::words(cx, p).0;
    let draw = |ui: &mut Ui, cx: &Cx<'_>| {
        if let Some(px) = &picture {
            parts::picture(ui, cx, px, &name, Some(wide));
        }
    };
    ui.add_space(4.0);
    if !beside {
        draw(ui, cx);
        ui.add_space(if picture.is_some() { 20.0 } else { 0.0 });
        said(ui, cx, p);
        return;
    }
    ui.horizontal_top(|ui| {
        ui.spacing_mut().item_spacing.x = 28.0;
        ui.vertical(|ui| {
            ui.set_width(wide);
            draw(ui, cx);
        });
        ui.vertical(|ui| {
            ui.set_width(whole - wide - 28.0);
            ui.spacing_mut().item_spacing.y = 0.0;
            said(ui, cx, p);
        });
    });
    ui.add_space(t.look.gap_card / 2.0);
}

/// What it says of itself, whose it is, and its switch.
fn said(ui: &mut Ui, cx: &mut Cx<'_>, p: &Shown) {
    let (lang, t, on) = (cx.lang, cx.t, p.entry.on);
    let (name, about) = cards::words(cx, p);
    ui.add(Label::new(RichText::new(&name).family(strong()).size(t.look.page_title).color(t.ink)).wrap().selectable(false));
    ui.add_space(8.0);
    if !seen(cx, p) {
        note(ui, RichText::new(about).size(t.look.text).line_height(Some(25.0)).color(t.ink));
        ui.add_space(8.0);
    }
    para(ui, &t, &whose(cx, p));
    if is_ours(p.entry.key.as_deref()) && p.entry.making.is_none() && cx.has("maker") {
        super::super::maker_link(ui, cx);
    }
    ui.add_space(18.0);
    let state = tr(lang, if on { "plugins.is_on" } else { "plugins.is_off" });
    card(ui, &t, |ui| {
        if Item::new(state).switch(ui, &t, Id::unique(("plugin", &p.entry.id)), on, p.opened.is_ok() || on) {
            switch_to(ui, cx, p, !on);
        }
        if seen(cx, p) {
            divider(ui, &t);
            if setting(ui, cx, tr(lang, "plugins.seen"), "", |ui| quiet_button(ui, &t, tr(lang, "plugins.seen.go")).clicked()) {
                super::super::way::seek(ui);
            }
        }
    });
}

/// Gives the order `f` makes once what it asks was said yes to.
fn once(cx: &mut Cx<'_>, ui: Option<&Ui>, p: &Shown, entry: &Entry, f: impl FnOnce(BTreeSet<String>) -> Ask) {
    let units = p.opened.as_ref().map(|o| o.units(entry)).unwrap_or_default();
    let open: Vec<Question> = asks(&units).into_iter().filter(|q| !entry.yes.contains(&q.word())).collect();
    let order = f(open.iter().map(Question::word).collect());
    let name = (entry.on && renames(cx.snap, &units)).then(|| away::start(cx));
    match ui.filter(|_| !open.is_empty() || name.is_some()) {
        Some(ui) => {
            // What it takes to go on Tor is said on its own page, before anything is done.
            if name.is_some() && pages::open_now(ui.ctx()) != Page::Plug(number(&entry.id)) {
                pages::open(ui, Page::Plug(number(&entry.id)));
            }
            ui.data_mut(|d| d.insert_temp(waits_id(), Waits { id: entry.id.clone(), order, open, name }));
        }
        None => cx.orders.push(Order::Plugin(order)),
    }
}

/// Switches the plugin `p`; what it was not yet allowed is asked in the list.
pub(super) fn switch_to(ui: &Ui, cx: &mut Cx<'_>, p: &Shown, on: bool) {
    let entry = Entry { on, ..p.entry.clone() };
    let id = p.entry.id.clone();
    once(cx, Some(ui), p, &entry, |yes| Ask::On(id, on, yes, Name::Keep));
}

/// Asks what a switch waits for, one thing at a time; the name last, in the row itself.
pub(super) fn answer(ui: &Ui, cx: &mut Cx<'_>) {
    let Some(mut w) = ui.data(|d| d.get_temp::<Waits>(waits_id())) else { return };
    let said = w.open.first().and_then(|q| question(ui, cx, q));
    match said {
        Some(true) => {
            w.open.remove(0);
            if w.open.is_empty() && w.name.is_none() {
                cx.orders.push(w.answered());
                ui.data_mut(|d| d.remove::<Waits>(waits_id()));
            } else {
                ui.data_mut(|d| d.insert_temp(waits_id(), w));
            }
        }
        Some(false) => {
            ui.data_mut(|d| d.remove::<Waits>(waits_id()));
        }
        None => {}
    }
}

/// Before the plugin `id` takes the node to Tor: what then happens, and which name to go
/// on under.
fn which_name(ui: &mut Ui, cx: &mut Cx<'_>, id: &str) {
    let shown = Id::unique("plugin-to-tor");
    let Some(mut w) = ui.data(|d| d.get_temp::<Waits>(waits_id())).filter(|w| w.id == id && w.open.is_empty()) else { return unseen(ui, shown) };
    let Some(mut chosen) = w.name.clone() else { return };
    let (lang, t) = (cx.lang, cx.t);
    ui.add_space(t.look.gap_card);
    let top = ui.cursor().min;
    let said = panel(ui, &t, |ui| {
        let strong = |text: &str, size: f32| RichText::new(text).family(strong()).size(size).color(t.ink);
        ui.add(Label::new(strong(tr(lang, "plugins.to_tor"), t.look.section)).wrap().selectable(false));
        ui.add_space(8.0);
        note(ui, RichText::new(tr(lang, "plugins.to_tor.about")).size(t.look.text).line_height(Some(25.0)).color(t.ink));
        ui.add_space(20.0);
        note(ui, strong(tr(lang, "plugins.name.title"), t.look.text));
        ui.add_space(4.0);
        away::choose(ui, cx, &mut chosen);
        ui.add_space(18.0);
        choices(ui, &t, Some(tr(lang, "plugins.name.go")), tr(lang, "plugins.cancel"))
    });
    bring(ui, shown, top, id);
    w.name = Some(chosen);
    match said {
        None => {
            ui.data_mut(|d| d.insert_temp(waits_id(), w));
        }
        Some(yes) => {
            ui.data_mut(|d| d.remove::<Waits>(waits_id()));
            if yes {
                cx.orders.push(w.answered());
            }
        }
    }
}

/// The path of a program of `p` that ended, which its switch does not say.
pub(super) fn ended(cx: &Cx<'_>, p: &Shown) -> Option<String> {
    let start = format!("{}/", p.entry.id);
    cx.snap.plugins.plan.programs.iter().find(|r| r.path.starts_with(&start) && cx.programs.ended(&r.path).is_some()).map(|r| r.path.clone())
}

/// The button that starts it again.
fn again(ui: &mut Ui, cx: &mut Cx<'_>, p: &Shown) {
    let Some(path) = ended(cx, p) else { return };
    let (lang, t) = (cx.lang, cx.t);
    ui.add_space(t.look.gap_card);
    card(ui, &t, |ui| {
        if setting(ui, cx, tr(lang, "plugins.ended"), "", |ui| quiet_button(ui, &t, tr(lang, "plugins.again")).clicked()) {
            cx.orders.push(Order::Plugin(Ask::Again(path)));
        }
    });
}

/// Whether the plugin was saved or made in this home.
fn mine(cx: &Cx<'_>, p: &Shown) -> bool {
    p.entry.key.is_some() && p.entry.key == cx.snap.plugins.mine
}

/// Whether others see the IP address all the same: its user chose to connect directly
/// after it took the node to Tor, and what it says of itself is not so now.
fn seen(cx: &Cx<'_>, p: &Shown) -> bool {
    let hides = p.entry.on && p.opened.as_ref().is_ok_and(|o| sets(&o.units(&p.entry), CONNECTION).as_deref() == Some("tor"));
    hides && cx.snap.way.as_ref().is_some_and(|w| w.way == Way::Direct)
}

/// Its version and who made it.
fn whose(cx: &Cx<'_>, p: &Shown) -> String {
    let lang = cx.lang;
    let version = p.opened.as_ref().map(|o| say(lang, "plugins.version", &[&o.manifest.version])).unwrap_or_default();
    let who = match (&p.entry.making, &p.entry.key) {
        (Some(dir), _) => say(lang, "plugins.made.folder", &[&dir.display().to_string()]),
        (None, k) if is_ours(k.as_deref()) => tr(lang, "plugins.made.333").to_string(),
        _ if mine(cx, p) => tr(lang, "plugins.made.me").to_string(),
        (None, Some(k)) => say(lang, "plugins.made.key", &[&short(k)]),
        (None, None) => tr(lang, "plugins.made.unsigned").to_string(),
    };
    format!("{version}. {who}")
}

/// The settings this plugin wants and its user changed by hand: theirs, until they
/// let go of them.
fn by_hand(ui: &mut Ui, cx: &mut Cx<'_>, p: &Shown) {
    let (lang, t) = (cx.lang, cx.t);
    let start = format!("{}/", p.entry.id);
    let wants = cx.snap.plugins.plan.wants.clone();
    let record = std::sync::Arc::clone(&cx.snap.plugins.record);
    let held: Vec<_> = wants.iter().filter(|w| w.by.starts_with(&start) && record.hand.contains(&w.name)).collect();
    if held.is_empty() {
        return;
    }
    section(ui, &t, tr(lang, "plugins.hand"));
    card(ui, &t, |ui| {
        for (i, w) in held.into_iter().enumerate() {
            if i > 0 {
                divider(ui, &t);
            }
            let now = cx.snap.plugins.values.get(&w.name).cloned().unwrap_or_default();
            let name = named(cx, "setting", &w.name);
            let about = say(lang, "plugins.by_hand", &[&valued(cx, &w.name, &now), &valued(cx, &w.name, &w.value)]);
            if setting(ui, cx, name, &about, |ui| quiet_button(ui, &t, tr(lang, "plugins.give_back")).clicked()) {
                cx.orders.push(Order::Plugin(Ask::GiveBack(w.name.clone())));
            }
        }
    });
}

/// What its programs said to their maker, while it is being made.
fn log(ui: &mut Ui, cx: &Cx<'_>, p: &Shown) {
    if p.entry.making.is_none() {
        return;
    }
    let start = format!("{}/", p.entry.id);
    let lines: Vec<String> =
        cx.snap.plugins.plan.programs.iter().filter(|r| r.path.starts_with(&start)).flat_map(|r| cx.programs.log(&r.path)).take(12).collect();
    if lines.is_empty() {
        return;
    }
    section(ui, &cx.t, tr(cx.lang, "plugins.log"));
    for l in lines {
        note(ui, RichText::new(l).monospace().size(cx.t.look.meta).color(cx.t.dim));
    }
    ui.add_space(12.0);
}

/// Handing it on, its earlier version, and putting it over the others.
fn last(ui: &mut Ui, cx: &mut Cx<'_>, p: &Shown) {
    let (lang, t, id) = (cx.lang, cx.t, &p.entry.id);
    let to = Id::unique(("plugin-export", id));
    if p.opened.is_ok() {
        let press = tr(lang, "plugins.export");
        if Item::new(press)
            .icon("download")
            .about(tr(lang, "plugins.export.about"))
            .with(ui, &t, |ui| button(ui, &t, tr(lang, "share.choose"), false, true).clicked())
        {
            choose::ask(ui, to, press, false);
        }
        if let Some(dir) = picked(ui, to).or_else(|| written(ui, cx, to, "share.path")) {
            cx.orders.push(Order::Plugin(Ask::Export(id.clone(), dir.into())));
        }
        divider(ui, &t);
    }
    if newer::details(ui, cx, p) {
        divider(ui, &t);
    }
    if cx.snap.plugins.plan.plugins.first().is_some_and(|f| f.entry.id != *id) {
        if Item::new(tr(lang, "plugins.top"))
            .icon("arrow-big-up")
            .about(tr(lang, "plugins.order"))
            .with(ui, &t, |ui| button(ui, &t, tr(lang, "plugins.top.go"), false, true).clicked())
        {
            cx.orders.push(Order::Plugin(Ask::Top(id.clone())));
        }
        divider(ui, &t);
    }
    remove(ui, cx, p);
}

/// Removing it, asked once more.
fn remove(ui: &mut Ui, cx: &mut Cx<'_>, p: &Shown) {
    let (lang, t, id) = (cx.lang, cx.t, &p.entry.id);
    let sure = Id::unique(("plugin-remove", id));
    // One the app carries comes back with a press.
    let carried = is_ours(p.entry.key.as_deref()) && cx.snap.plugins.carried.iter().any(|c| c.id == *id);
    let about = tr(lang, if carried { "plugins.remove.again" } else { "plugins.remove.about" });
    if Item::new(tr(lang, "plugins.remove"))
        .icon("trash-2")
        .bad()
        .about(about)
        .with(ui, &t, |ui| danger_button(ui, &t, tr(lang, "plugins.remove"), true).clicked())
    {
        ui.data_mut(|d| d.insert_temp(sure, true));
    }
    if ui.data(|d| d.get_temp(sure)).unwrap_or(false) {
        let title = say(lang, "plugins.remove.title", &[&cards::words(cx, p).0]);
        let tor = p.entry.on && p.opened.as_ref().is_ok_and(|o| sets(&o.units(&p.entry), CONNECTION).as_deref() == Some("tor"));
        let mut body = tr(lang, "plugins.remove.body").to_string();
        if tor {
            body = format!("{body} {}", tr(lang, "plugins.remove.tor"));
        }
        if let Some(yes) = ask(ui, &t, sure, &title, &body, tr(lang, "plugins.remove"), tr(lang, "plugins.cancel")) {
            ui.data_mut(|d| d.insert_temp(sure, false));
            if yes {
                cx.orders.push(Order::Plugin(Ask::Remove(id.clone())));
                pages::back(ui, cx);
            }
        }
    }
}
