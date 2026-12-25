//! A plugin that was looked into and is not installed yet: whose it is, what it
//! adds, changes and takes away, its modules for who wants to choose among them,
//! what is asked on its own, and one button.

use super::super::Cx;
use super::super::parts::picture;
use super::list::{self, NAMED, Sum};
use super::{folded, newer};
use crate::catalog::{count, say, tr};
use crate::link::{Order, renames};
use crate::plugins::{Answers, Ask, Found, Name, is_ours, pixels, short};
use crate::ui::fonts::strong;
use crate::ui::widgets::{ask, banner, button, card, choices, divider, note, para, section};
use egui::{Id, Label, RichText, Ui};
use n333_plugin::store::{Ask as Question, Refused, Unit};

/// What a text of a plugin's maker may take of the page before it is cut.
const LONG: usize = 1200;

pub(super) fn show(ui: &mut Ui, cx: &mut Cx<'_>, f: &Found) {
    let id = Id::unique(("plugin-answers", &f.dir));
    let start = || Answers { name: super::super::away::start(cx), ..Answers::default() };
    let mut a: Answers = ui.data(|d| d.get_temp(id)).unwrap_or_else(start);
    ui.add_space(8.0);
    let ours = is_ours(f.key.as_deref());
    who(ui, cx, f);
    if let Some(why) = f.refused {
        refused(ui, cx, why);
        return;
    }
    let press = tr(cx.lang, if f.old.is_some() { "plugins.update" } else { "plugins.get" });
    let units = f.units(&a.switched);
    let named = renames(cx.snap, &units);
    let sum = Sum::of(cx, &units);
    if ours {
        // What it says of itself and what only its user can answer. The rest is there
        // for who wants to know.
        if named {
            name(ui, cx, &mut a);
            ui.add_space(cx.t.look.gap_card);
        }
        added(ui, cx, f, &a);
        press_and_ask(ui, cx, f, &mut a, (id.with("asking"), press, named));
        ui.add_space(14.0);
        if folded(ui, cx, id.with("what"), tr(cx.lang, "plugins.what"), tr(cx.lang, "plugins.details.hide")) {
            ui.add_space(8.0);
            changes(ui, cx, &sum);
            allows(ui, cx, &sum);
            modules(ui, cx, &mut a, (id, &units));
        }
    } else {
        // What a program of somebody else may use, and whose risk it is, are never
        // behind a press.
        if added(ui, cx, f, &a) {
            section(ui, &cx.t, tr(cx.lang, "plugins.whole"));
        }
        changes(ui, cx, &sum);
        allows(ui, cx, &sum);
        modules(ui, cx, &mut a, (id, &units));
        if named {
            name(ui, cx, &mut a);
        }
        newer::before(ui, cx, f);
        ui.add_space(cx.t.look.gap_card);
        para(ui, &cx.t, tr(cx.lang, "plugins.own_risk"));
        ui.add_space(14.0);
        press_and_ask(ui, cx, f, &mut a, (id.with("asking"), press, named));
    }
    ui.data_mut(|d| d.insert_temp(id, a));
}

/// What an update does that the version installed does not, before anything else of it;
/// whether there is any.
fn added(ui: &mut Ui, cx: &Cx<'_>, f: &Found, a: &Answers) -> bool {
    let Some(more) = f.more(&a.switched).filter(|m| !m.is_empty()) else { return false };
    section(ui, &cx.t, tr(cx.lang, "plugins.updates.adds"));
    if !more.units.is_empty() {
        let sum = Sum::of(cx, &more.units);
        changes(ui, cx, &sum);
        allows(ui, cx, &sum);
    }
    if let Some(host) = &more.site {
        ui.add_space(8.0);
        para(ui, &cx.t, &say(cx.lang, "plugins.updates.site.new", &[host]));
    }
    ui.add_space(cx.t.look.gap_card);
    true
}

/// Its modules, folded, each with its switch.
fn modules(ui: &mut Ui, cx: &Cx<'_>, a: &mut Answers, (id, units): (Id, &[Unit])) {
    ui.add_space(14.0);
    let see = say(cx.lang, "plugins.modules.see", &[&count(cx.lang, units.len() as u64)]);
    if folded(ui, cx, id.with("modules"), &see, tr(cx.lang, "plugins.modules.hide")) {
        ui.add_space(8.0);
        if let Some((path, on)) = list::show(ui, cx, "found", units) {
            a.switched.insert(path, on);
        }
    }
}

/// The button `press`, and after it what the plugin asks on its own, one thing at a
/// time; `asked` holds whether it was pressed, `named` whether the name was asked.
fn press_and_ask(ui: &mut Ui, cx: &mut Cx<'_>, f: &Found, a: &mut Answers, (asked, press, named): (Id, &str, bool)) {
    let (lang, t) = (cx.lang, cx.t);
    match choices(ui, &t, Some(press), tr(lang, "plugins.cancel")) {
        Some(true) => {
            ui.data_mut(|d| d.insert_temp(asked, true));
        }
        Some(false) => cx.orders.push(Order::Plugin(Ask::Leave)),
        None => {}
    }
    if ui.data(|d| d.get_temp(asked)).unwrap_or(false) {
        let open = f.questions(&a.switched).into_iter().find(|q| !a.yes.contains(&q.word()));
        match open {
            None => {
                let answers = Answers { name: if named { a.name.clone() } else { Name::Keep }, ..a.clone() };
                cx.orders.push(Order::Plugin(Ask::Put(answers)));
                ui.data_mut(|d| d.insert_temp(asked, false));
            }
            Some(q) => match question(ui, cx, &q) {
                Some(true) => drop(a.yes.insert(q.word())),
                Some(false) => {
                    ui.data_mut(|d| d.insert_temp(asked, false));
                }
                None => {}
            },
        }
    }
}

/// Asks about one thing on its own. What was answered.
pub(super) fn question(ui: &Ui, cx: &Cx<'_>, q: &Question) -> Option<bool> {
    let lang = cx.lang;
    let name = match q {
        Question::Setting(name, _) => name.as_str(),
        Question::Native => "native",
    };
    let key = format!("plugins.ask.{name}");
    let (title, body) = (tr(lang, &key), tr(lang, &format!("{key}.body")));
    ask(ui, &cx.t, Id::unique(("plugin-question", q.word())), title, body, tr(lang, "plugins.ask.go"), tr(lang, "plugins.cancel"))
}

/// Its picture, its name, who made it and what it says of itself.
fn who(ui: &mut Ui, cx: &Cx<'_>, f: &Found) {
    let (lang, t, m) = (cx.lang, cx.t, &f.opened.manifest);
    // On the card it was chosen from, it was seen already.
    if let Some(p) = Some(m.picture.get(cx.lang.code())).filter(|p| !p.is_empty() && !is_ours(f.key.as_deref())) {
        picture(ui, cx, &pixels(&f.dir, p), m.name.get(lang.code()), Some(f32::INFINITY));
        ui.add_space(20.0);
    }
    ui.add(Label::new(RichText::new(m.name.get(lang.code())).family(strong()).size(t.look.page_title).color(t.ink)).wrap());
    ui.add_space(6.0);
    para(ui, &t, &maker(cx, f));
    let about: String = m.about.get(lang.code()).chars().take(LONG).collect();
    if !about.is_empty() {
        ui.add_space(14.0);
        note(ui, RichText::new(about).size(t.look.text).line_height(Some(26.0)).color(t.ink));
    }
    ui.add_space(22.0);
}

/// Who made it, as far as its signature says: a name anybody can write is never
/// shown as known.
fn maker(cx: &Cx<'_>, f: &Found) -> String {
    let (lang, said) = (cx.lang, f.opened.manifest.maker.as_str());
    let version = say(lang, "plugins.version", &[&f.opened.manifest.version]);
    let who = match &f.key {
        k if is_ours(k.as_deref()) => tr(lang, "plugins.made.333").to_string(),
        _ if f.making.is_some() => tr(lang, "plugins.made.here").to_string(),
        k if k.is_some() && *k == cx.snap.plugins.mine => tr(lang, "plugins.made.me").to_string(),
        None => tr(lang, "plugins.made.unsigned").to_string(),
        Some(k) if f.old.as_ref().is_some_and(|o| o.key.as_ref() == Some(k)) => tr(lang, "plugins.made.same").to_string(),
        Some(k) if said.is_empty() => say(lang, "plugins.made.new", &[&short(k)]),
        Some(k) => say(lang, "plugins.made.says", &[said, &short(k)]),
    };
    format!("{version}. {who}")
}

fn refused(ui: &mut Ui, cx: &mut Cx<'_>, why: Refused) {
    let (lang, t) = (cx.lang, cx.t);
    let key = match why {
        Refused::Unsigned => "plugins.refused.unsigned",
        Refused::OtherMaker => "plugins.refused.other",
        Refused::Older => "plugins.refused.older",
    };
    banner(ui, &t, |ui| {
        note(ui, RichText::new(tr(lang, key)).size(t.look.text).color(t.ink));
        ui.add_space(12.0);
        if button(ui, &t, tr(lang, "plugins.close"), false, true).clicked() {
            cx.orders.push(Order::Plugin(Ask::Leave));
        }
    });
}

/// What it adds, changes and takes away: what the user will notice first, and under
/// it, small, what it is called.
fn changes(ui: &mut Ui, cx: &Cx<'_>, sum: &Sum) {
    let (lang, t) = (cx.lang, cx.t);
    let lines = [("plugins.adds", &sum.adds), ("plugins.sets", &sum.sets), ("plugins.takes", &sum.takes), ("plugins.unknowns", &sum.unknown)];
    if lines.iter().all(|l| l.1.is_empty()) {
        para(ui, &t, tr(lang, "plugins.nothing"));
        return;
    }
    card(ui, &t, |ui| {
        for (i, (key, what)) in lines.iter().filter(|l| !l.1.is_empty()).enumerate() {
            if i > 0 {
                divider(ui, &t);
            }
            ui.add_space(15.0);
            let first = RichText::new(tr(lang, key)).family(strong()).size(t.look.text).color(if *key == "plugins.unknowns" { t.quiet } else { t.seal_ink });
            ui.horizontal_top(|ui| {
                let wide = lines.iter().map(|(key, _)| crate::ui::widgets::text_width(ui, tr(lang, key), t.look.text, strong())).fold(44.0, f32::max) + 16.0;
                ui.allocate_ui(egui::vec2(wide, 24.0), |ui| {
                    ui.set_min_width(wide);
                    ui.add(Label::new(first).selectable(false));
                });
                ui.vertical(|ui| {
                    for (n, s) in what.iter().take(NAMED).enumerate() {
                        ui.add_space(if n > 0 { 12.0 } else { 0.0 });
                        note(ui, RichText::new(&s.what).size(t.look.text).line_height(Some(25.0)).color(t.ink));
                        if !s.name.is_empty() {
                            note(ui, RichText::new(&s.name).size(t.look.meta).color(t.dim));
                        }
                    }
                    if what.len() > NAMED {
                        ui.add_space(12.0);
                        para(ui, &t, &say(lang, "plugins.more", &[&count(lang, (what.len() - NAMED) as u64)]));
                    }
                });
            });
            ui.add_space(13.0);
        }
    });
}

/// What its programs may use, a sentence each.
fn allows(ui: &mut Ui, cx: &Cx<'_>, sum: &Sum) {
    let (lang, t) = (cx.lang, cx.t);
    if sum.allows.is_empty() {
        return;
    }
    section(ui, &t, tr(lang, "plugins.allows"));
    card(ui, &t, |ui| {
        for (i, a) in sum.allows.iter().enumerate() {
            if i > 0 {
                divider(ui, &t);
            }
            ui.add_space(14.0);
            note(ui, RichText::new(a).size(t.look.text).color(t.ink));
            ui.add_space(14.0);
        }
    });
    ui.add_space(8.0);
    para(ui, &t, tr(lang, "plugins.allows.never"));
}

/// Which name the node goes on under on Tor.
fn name(ui: &mut Ui, cx: &Cx<'_>, a: &mut Answers) {
    section(ui, &cx.t, tr(cx.lang, "plugins.name.title"));
    super::super::away::choose(ui, cx, &mut a.name);
}
