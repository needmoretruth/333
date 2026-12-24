//! The plugins that are installed: each with its switch, and unfolded its modules,
//! the settings its user has kept to themselves, and the ways to put it first and
//! to remove it.

use super::super::{Cx, away, setting};
use super::found::question;
use super::{folded, gallery, list, named, valued};
use crate::catalog::{say, tr};
use crate::link::{Order, renames};
use crate::plugins::{Ask, Name, is_ours, sets, short};
use crate::ui::fonts::strong;
use crate::ui::tokens;
use crate::ui::widgets::{ask, card, choices, danger_button, divider, note, para, quiet_button, switch};
use egui::{Id, RichText, Ui};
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

pub(super) fn show(ui: &mut Ui, cx: &mut Cx<'_>) {
    let plan = std::sync::Arc::clone(&cx.snap.plugins.plan);
    answer(ui, cx);
    if plan.plugins.is_empty() {
        return;
    }
    let (lang, t) = (cx.lang, cx.t);
    card(ui, &t, |ui| {
        for (i, p) in plan.plugins.iter().enumerate() {
            if i > 0 {
                divider(ui, &t);
            }
            one(ui, cx, p, i == 0);
        }
    });
    if plan.plugins.len() > 1 {
        ui.add_space(tokens::GAP);
        para(ui, &t, tr(lang, "plugins.order"));
    }
}

/// Gives the order `f` makes once what it asks was said yes to.
fn once(cx: &mut Cx<'_>, ui: Option<&Ui>, p: &Shown, entry: &Entry, f: impl FnOnce(BTreeSet<String>) -> Ask) {
    let units = p.opened.as_ref().map(|o| o.units(entry)).unwrap_or_default();
    let open: Vec<Question> = asks(&units).into_iter().filter(|q| !entry.yes.contains(&q.word())).collect();
    let order = f(open.iter().map(Question::word).collect());
    let name = (entry.on && renames(cx.snap, &units)).then(|| away::start(cx));
    match ui.filter(|_| !open.is_empty() || name.is_some()) {
        Some(ui) => {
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
fn answer(ui: &Ui, cx: &mut Cx<'_>) {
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

/// Under the plugin `id` that was switched on and takes the node to Tor: which name.
fn which_name(ui: &mut Ui, cx: &mut Cx<'_>, id: &str) {
    let Some(mut w) = ui.data(|d| d.get_temp::<Waits>(waits_id())).filter(|w| w.id == id && w.open.is_empty()) else { return };
    let Some(mut chosen) = w.name.clone() else { return };
    let (lang, t) = (cx.lang, cx.t);
    ui.add_space(6.0);
    note(ui, RichText::new(tr(lang, "plugins.name.title")).family(strong()).size(t.look.text).color(t.ink));
    ui.add_space(4.0);
    away::choose(ui, cx, &mut chosen);
    ui.add_space(14.0);
    w.name = Some(chosen);
    match choices(ui, &t, Some(tr(lang, "plugins.name.go")), tr(lang, "plugins.cancel")) {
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
    ui.add_space(14.0);
}

fn one(ui: &mut Ui, cx: &mut Cx<'_>, p: &Shown, first: bool) {
    let (lang, t, id) = (cx.lang, cx.t, &p.entry.id);
    let (name, about) = match &p.opened {
        Ok(o) => (o.manifest.name.get(lang.code()).to_string(), o.manifest.about.get(lang.code()).to_string()),
        Err(e) => (id.clone(), say(lang, "plugins.bad.gone", &[&e.0])),
    };
    let (on, seen) = (p.entry.on, seen(cx, p));
    if setting(ui, cx, &name, if seen { "" } else { &about }, |ui| switch(ui, &t, Id::unique(("plugin", id)), on, p.opened.is_ok() || on, &name).clicked()) {
        switch_to(ui, cx, p, !on);
    }
    which_name(ui, cx, id);
    ended(ui, cx, p);
    if seen && setting(ui, cx, tr(lang, "plugins.seen"), "", |ui| quiet_button(ui, &t, tr(lang, "plugins.seen.go")).clicked()) {
        super::super::way::seek(ui);
    }
    let version = p.opened.as_ref().map(|o| o.manifest.version.clone()).unwrap_or_default();
    if let Some(new) = gallery::newer(cx, id, &version).filter(|_| is_ours(p.entry.key.as_deref())) {
        gallery::get(ui, cx, &new, "plugins.update");
        ui.add_space(10.0);
    }
    let open = Id::unique(("plugin-more", id));
    if folded(ui, cx, open, tr(lang, "plugins.details"), tr(lang, "plugins.details.hide")) {
        ui.add_space(10.0);
        para(ui, &t, &whose(cx, p));
        if is_ours(p.entry.key.as_deref()) && p.entry.making.is_none() && cx.has("maker") {
            super::super::maker_link(ui, cx);
        }
        ui.add_space(12.0);
        // Those of one that is off are shown as they are when it is on.
        let as_on = p.opened.as_ref().map(|o| o.units(&Entry { on: true, ..p.entry.clone() })).unwrap_or_default();
        if let Some((path, to)) = list::show(ui, cx, id, &as_on) {
            let mut switched: BTreeMap<String, bool> = p.entry.switched.clone();
            switched.insert(path.clone(), to);
            let entry = Entry { switched, ..p.entry.clone() };
            let id = id.clone();
            once(cx, Some(ui), p, &entry, |yes| Ask::Module(id, path, to, yes, Name::Keep));
        }
        ui.add_space(10.0);
        by_hand(ui, cx, p);
        log(ui, cx, p);
        last(ui, cx, p, &name, first);
    }
    ui.add_space(6.0);
}

/// That a program of it ended, which its switch does not say.
fn ended(ui: &mut Ui, cx: &mut Cx<'_>, p: &Shown) {
    let start = format!("{}/", p.entry.id);
    let plan = std::sync::Arc::clone(&cx.snap.plugins.plan);
    let Some(r) = plan.programs.iter().find(|r| r.path.starts_with(&start) && cx.programs.ended(&r.path).is_some()) else { return };
    let (lang, t) = (cx.lang, cx.t);
    if super::super::setting(ui, cx, tr(lang, "plugins.ended"), "", |ui| quiet_button(ui, &t, tr(lang, "plugins.again")).clicked()) {
        cx.orders.push(Order::Plugin(Ask::Again(r.path.clone())));
    }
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
    for w in wants.iter().filter(|w| w.by.starts_with(&start) && record.hand.contains(&w.name)) {
        let now = cx.snap.plugins.values.get(&w.name).cloned().unwrap_or_default();
        let name = named(cx, "setting", &w.name);
        let about = say(lang, "plugins.by_hand", &[&valued(cx, &w.name, &now), &valued(cx, &w.name, &w.value)]);
        if setting(ui, cx, name, &about, |ui| quiet_button(ui, &t, tr(lang, "plugins.give_back")).clicked()) {
            cx.orders.push(Order::Plugin(Ask::GiveBack(w.name.clone())));
        }
    }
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
    para(ui, &cx.t, tr(cx.lang, "plugins.log"));
    for l in lines {
        note(ui, RichText::new(l).monospace().size(cx.t.look.meta).color(cx.t.dim));
    }
    ui.add_space(12.0);
}

/// Putting it over the others, and removing it.
fn last(ui: &mut Ui, cx: &mut Cx<'_>, p: &Shown, name: &str, first: bool) {
    let (lang, t) = (cx.lang, cx.t);
    let sure = Id::unique(("plugin-remove", &p.entry.id));
    ui.horizontal(|ui| {
        if danger_button(ui, &t, tr(lang, "plugins.remove"), true).clicked() {
            ui.data_mut(|d| d.insert_temp(sure, true));
        }
        if !first && quiet_button(ui, &t, tr(lang, "plugins.top")).clicked() {
            cx.orders.push(Order::Plugin(Ask::Top(p.entry.id.clone())));
        }
    });
    ui.add_space(10.0);
    if ui.data(|d| d.get_temp(sure)).unwrap_or(false) {
        let title = say(lang, "plugins.remove.title", &[name]);
        if let Some(yes) = ask(ui, &t, sure, &title, tr(lang, "plugins.remove.body"), tr(lang, "plugins.remove"), tr(lang, "plugins.cancel")) {
            ui.data_mut(|d| d.insert_temp(sure, false));
            if yes {
                cx.orders.push(Order::Plugin(Ask::Remove(p.entry.id.clone())));
            }
        }
    }
}
