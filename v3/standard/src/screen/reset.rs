//! Setting back and taking away ([`crate::reset`]), behind the last row of the
//! settings: which of the three, and then for that one what goes and what stays by
//! their real names, places and sizes, before a window asks once more. Backups go
//! only after a second one.

use super::pages::{self, Page};
use super::{Cx, setting};
use crate::catalog::{Lang, bytes, say, tr};
use crate::link::Order;
use crate::reset::{Ask, Change, Facts, Name, Over, Which};
use crate::ui::fonts::strong;
use crate::ui::tokens;
use crate::ui::widgets::{self, banner, button, card, danger_button, divider, edge_button, note, option, para, quiet_button, section, wait_run};
use egui::{FontFamily, FontId, Id, Label, RichText, Ui, text::LayoutJob};
use n333_modkit::kept::Place;
use n333_modkit::{Way, os};
use std::path::Path;

/// What the page holds between frames.
#[derive(Clone, Copy, Default)]
struct Picked {
    /// The one that is open.
    which: Option<Which>,
    /// With an uninstall, the home too.
    data: bool,
    /// The backups too.
    backups: bool,
    /// The question that is up: the first or the second.
    asking: u8,
    /// How often the settings had been set back when the page was opened.
    settled: u32,
}

fn id() -> Id {
    Id::unique("reset")
}

fn picked(ui: &Ui) -> Picked {
    ui.data(|d| d.get_temp(id())).unwrap_or_default()
}

fn pick(ui: &Ui, p: Picked) {
    ui.data_mut(|d| d.insert_temp(id(), p));
}

/// The row of the settings that leads here.
pub(super) fn door(ui: &mut Ui, cx: &mut Cx<'_>) {
    let (lang, t) = (cx.lang, cx.t);
    ui.add_space(t.look.gap_card);
    let press = |ui: &mut Ui| button(ui, &t, tr(lang, "reset.open"), false, true).clicked();
    if card(ui, &t, |ui| setting(ui, cx, tr(lang, "reset.title"), tr(lang, "reset.about"), press)) {
        pick(ui, Picked::default());
        cx.orders.push(Order::Reset(Ask::Look));
        pages::open(ui, Page::Reset);
    }
}

/// Back from one of the three to all of them; whether one was open.
pub(super) fn close(ui: &Ui) -> bool {
    let open = picked(ui).which.is_some();
    pick(ui, Picked::default());
    if open {
        pages::to_top(ui);
    }
    open
}

/// The key of the name of `which`; with `.about`, what it does.
const fn key(which: Which) -> &'static str {
    match which {
        Which::Settings => "reset.settings",
        Which::All => "reset.all",
        Which::App => "reset.app",
    }
}

fn title(ui: &mut Ui, cx: &Cx<'_>, words: &str) {
    note(ui, RichText::new(words).family(strong()).size(cx.t.look.hero).color(cx.t.ink));
    ui.add_space(8.0);
}

pub(super) fn show(ui: &mut Ui, cx: &mut Cx<'_>) {
    let (lang, t) = (cx.lang, cx.t);
    let p = picked(ui);
    let Some(which) = p.which else {
        title(ui, cx, tr(lang, "reset.title"));
        ui.add_space(8.0);
        card(ui, &t, |ui| {
            for (i, which) in [Which::Settings, Which::All, Which::App].into_iter().enumerate() {
                if i > 0 {
                    divider(ui, &t);
                }
                let about = format!("{}.about", key(which));
                if setting(ui, cx, tr(lang, key(which)), tr(lang, &about), |ui| button(ui, &t, tr(lang, "reset.see"), false, true).clicked()) {
                    pick(ui, Picked { which: Some(which), settled: cx.snap.reset.settled, ..Picked::default() });
                    pages::to_top(ui);
                }
            }
        });
        return;
    };
    title(ui, cx, tr(lang, key(which)));
    para(ui, &t, tr(lang, &format!("{}.about", key(which))));
    failed(ui, cx, which);
    let facts = cx.snap.reset.facts.clone();
    let Some(f) = facts.filter(|_| cx.snap.reset.doing.is_none()) else {
        ui.add_space(24.0);
        wait_run(ui, &t);
        return;
    };
    if let Some(why) = &f.stuck {
        ui.add_space(16.0);
        widgets::warning(ui, &t, &say(lang, "reset.bad.look", &[why]));
        return;
    }
    match which {
        Which::Settings => settings(ui, cx, &f, p),
        Which::All => all(ui, cx, &f, p),
        Which::App => app(ui, cx, &f, p),
    }
}

/// A path whole, broken where the line is full.
fn path(ui: &mut Ui, cx: &Cx<'_>, p: &Path) {
    let mut job = LayoutJob::simple(p.display().to_string(), FontId::monospace(cx.t.look.meta), cx.t.dim, ui.available_width());
    job.wrap.break_anywhere = true;
    ui.add(Label::new(job));
}

/// A line of a card: its name, what stands at its right, and what is under it.
fn fact(ui: &mut Ui, cx: &Cx<'_>, name: &str, right: &str, under: impl FnOnce(&mut Ui)) {
    let t = cx.t;
    ui.add_space(14.0);
    ui.horizontal_top(|ui| {
        let size = ui.painter().layout_no_wrap(right.into(), FontId::proportional(t.look.text), t.ink).size().x;
        let wide = ui.available_width();
        ui.scope(|ui| {
            ui.set_max_width((wide - size - 14.0).max(wide * 0.4));
            ui.set_min_width((wide - size - 14.0).max(wide * 0.4));
            note(ui, RichText::new(name).size(t.look.text).color(t.ink));
        });
        ui.add(Label::new(RichText::new(right).size(t.look.text).color(t.ink)).selectable(false));
    });
    ui.add_space(3.0);
    under(ui);
    ui.add_space(14.0);
}

// ---- the settings ----

/// The window's name of a setting of the node, where it has one.
fn named(cx: &Cx<'_>, key: &str) -> String {
    let own = match key {
        "kill-switch" => "kill",
        "seed" => "set.seeds",
        "pin" => "set.direct",
        "mainline" => "set.mainline_nodes",
        "mainline-dht" => "set.mainline",
        "default-sources" => "set.defaults",
        "listen" => "set.listen",
        "watch" => "set.watch",
        "neighbours" => "set.neighbours",
        "history" => "set.history",
        "nearby" => "set.nearby",
        "meet" => "set.meet",
        "contacts" => "set.contacts",
        "encrypt" => "set.encrypt",
        "push" => "set.push",
        "relay" => "set.relay",
        "lookups" => "set.lookups",
        "serve" => "set.serve",
        _ => "",
    };
    if !own.is_empty() {
        return tr(cx.lang, own).into();
    }
    let Some((module, of)) = key.strip_prefix("mod.").and_then(|k| k.split_once('.')) else { return key.into() };
    let own = if (module, of) == ("update", "auto") { "update.auto".into() } else { format!("tools.set.{module}.{of}") };
    let word = tr(cx.lang, &own);
    format!("{}: {}", super::modules::called(cx, module), if word == own { of } else { word })
}

/// A value of `key` as the window says it: a module without one has its own.
fn value(lang: Lang, key: &str, v: &str) -> String {
    match v {
        "" => tr(lang, if key.starts_with("mod.") { "reset.default" } else { "reset.none" }).into(),
        "on" | "true" | "yes" => tr(lang, "reset.on").into(),
        "off" | "false" | "no" => tr(lang, "reset.off").into(),
        v => v.replace('\n', ", "),
    }
}

fn settings(ui: &mut Ui, cx: &mut Cx<'_>, f: &Facts, p: Picked) {
    let (lang, t) = (cx.lang, cx.t);
    let done = cx.snap.reset.settled > p.settled;
    if done {
        ui.add_space(16.0);
        note(ui, RichText::new(tr(lang, "reset.settings.done")).family(strong()).size(t.look.text).color(t.ink));
    } else {
        section(ui, &t, tr(lang, "reset.goes_back"));
        card(ui, &t, |ui| {
            for [key, now, first] in &f.changes as &[Change] {
                fact(ui, cx, &named(cx, key), "", |ui| {
                    para(ui, &t, &say(lang, "reset.change", &[&value(lang, key, now), &value(lang, key, first)]));
                });
                divider(ui, &t);
            }
            fact(ui, cx, tr(lang, "reset.look"), "", |ui| para(ui, &t, tr(lang, "reset.look.about")));
        });
    }
    section(ui, &t, tr(lang, "reset.stays"));
    let way = match cx.snap.way.as_ref().map(|w| &w.way) {
        Some(Way::Tor(_) | Way::Held(Some(_))) => "way.tor",
        Some(Way::Vpn) => "way.vpn",
        _ => "way.direct",
    };
    let open = card(ui, &t, |ui| {
        fact(ui, cx, tr(lang, "reset.settings.stays"), "", |_| ());
        divider(ui, &t);
        let about = say(lang, "reset.way.about", &[tr(lang, way)]);
        setting(ui, cx, tr(lang, "reset.way"), &about, |ui| quiet_button(ui, &t, tr(lang, "reset.way.open")).clicked())
    });
    if open {
        pages::open(ui, Page::Way);
    }
    ui.add_space(24.0);
    if done {
        return;
    }
    let words = ["reset.settings.sure", "reset.settings.sure.about", "reset.settings.go"].map(|k| tr(lang, k).to_string());
    press(ui, cx, p, "reset.settings", &words, Ask::Settings);
}

// ---- the data ----

fn all(ui: &mut Ui, cx: &mut Cx<'_>, f: &Facts, p: Picked) {
    let (lang, t) = (cx.lang, cx.t);
    section(ui, &t, tr(lang, "reset.goes"));
    card(ui, &t, |ui| folder(ui, cx, f));
    let p = data(ui, cx, f, p);
    let words = ["reset.all.sure", lost(f, p, true), "reset.all.go"].map(|k| tr(lang, k).to_string());
    press(ui, cx, p, "reset.all", &words, Ask::All { backups: p.backups });
}

/// The key of what a person loses with the data, `all` of it or with the app: a name
/// that nothing on this computer brings back, one whose backup stays, or none.
fn lost(f: &Facts, p: Picked, all: bool) -> &'static str {
    let gone = p.backups || f.names.iter().any(|n| n.place == Place::Nowhere);
    match (f.names.is_empty(), gone, all) {
        (true, _, true) => "reset.all.sure.none",
        (true, _, false) => "reset.app.sure.none",
        (_, true, true) => "reset.all.sure.lost",
        (_, true, false) => "reset.app.sure.lost",
        (_, false, true) => "reset.all.sure.kept",
        (_, false, false) => "reset.app.sure.kept",
    }
}

fn folder(ui: &mut Ui, cx: &Cx<'_>, f: &Facts) {
    let Some((size, at)) = &f.folder else { return };
    fact(ui, cx, tr(cx.lang, "reset.folder"), &bytes(cx.lang, *size), |ui| {
        para(ui, &cx.t, tr(cx.lang, "reset.folder.about"));
        ui.add_space(4.0);
        path(ui, cx, at);
    });
}

/// Whose names go, what becomes of their backups, what others see and what stays.
fn data(ui: &mut Ui, cx: &mut Cx<'_>, f: &Facts, mut p: Picked) -> Picked {
    let (lang, t) = (cx.lang, cx.t);
    if !f.names.is_empty() {
        section(ui, &t, tr(lang, "reset.names"));
        card(ui, &t, |ui| {
            for (i, n) in f.names.iter().enumerate() {
                if i > 0 {
                    divider(ui, &t);
                }
                name(ui, cx, n);
            }
        });
        if f.names.iter().any(|n| n.place == Place::Nowhere) {
            ui.add_space(tokens::GAP);
            let see = banner(ui, &t, |ui| {
                ui.vertical(|ui| {
                    note(ui, RichText::new(tr(lang, "reset.unbacked")).size(t.look.text).color(t.ink));
                    ui.add_space(8.0);
                    edge_button(ui, &t, tr(lang, "reset.unbacked.see")).clicked()
                })
                .inner
            });
            if see {
                pages::open(ui, Page::Backup);
            }
        }
    }
    if f.backed() {
        section(ui, &t, tr(lang, "reset.backups"));
        for (with, key) in [(false, "reset.backups.keep"), (true, "reset.backups.go")] {
            if option(ui, &t, tr(lang, key), tr(lang, &format!("{key}.about")), p.backups == with).clicked() {
                p.backups = with;
                pick(ui, p);
            }
            ui.add_space(tokens::GAP);
        }
    }
    if !f.names.is_empty() {
        others(ui, cx);
    }
    stays(ui, cx, f, "reset.left");
    ui.add_space(24.0);
    p
}

/// What other believers see, and the way to end the name for them.
fn others(ui: &mut Ui, cx: &mut Cx<'_>) {
    let (lang, t) = (cx.lang, cx.t);
    section(ui, &t, tr(lang, "reset.others"));
    let end = card(ui, &t, |ui| {
        fact(ui, cx, tr(lang, "reset.others.about"), "", |_| ());
        if !cx.has("expert") {
            return false;
        }
        divider(ui, &t);
        setting(ui, cx, tr(lang, "tools.retire"), tr(lang, "reset.retire"), |ui| quiet_button(ui, &t, tr(lang, "reset.see")).clicked())
    });
    if end {
        *cx.expert = true;
        pages::open(ui, Page::Tools);
    }
}

/// The files that are not 333's.
fn stays(ui: &mut Ui, cx: &Cx<'_>, f: &Facts, words: &str) {
    /// More than these are a count.
    const SHOWN: usize = 8;
    let (lang, t) = (cx.lang, cx.t);
    if f.left.is_empty() {
        return;
    }
    section(ui, &t, tr(lang, words));
    card(ui, &t, |ui| {
        ui.add_space(14.0);
        para(ui, &t, tr(lang, "reset.left.about"));
        for p in f.left.iter().take(SHOWN) {
            ui.add_space(6.0);
            path(ui, cx, p);
        }
        if let Some(more) = f.left.len().checked_sub(SHOWN).filter(|n| *n > 0) {
            ui.add_space(6.0);
            para(ui, &t, &say(lang, "reset.left.more", &[&more.to_string()]));
        }
        ui.add_space(14.0);
    });
}

fn name(ui: &mut Ui, cx: &Cx<'_>, n: &Name) {
    let t = cx.t;
    ui.add_space(14.0);
    note(ui, RichText::new(super::home::short(&n.id)).family(FontFamily::Monospace).size(t.look.text).color(t.ink)).on_hover_text(&n.id);
    ui.add_space(4.0);
    let (key, ink) = match n.place {
        Place::Computer => ("reset.name.computer", t.dim),
        Place::Folder => ("reset.name.folder", t.dim),
        Place::Nowhere => ("reset.name.none", t.bad),
    };
    note(ui, RichText::new(tr(cx.lang, key)).size(t.look.label).color(ink));
    if let Some(file) = &n.file {
        ui.add_space(4.0);
        path(ui, cx, file);
    }
    ui.add_space(14.0);
}

// ---- the app ----

fn app(ui: &mut Ui, cx: &mut Cx<'_>, f: &Facts, mut p: Picked) {
    let (lang, t) = (cx.lang, cx.t);
    section(ui, &t, tr(lang, "reset.goes"));
    card(ui, &t, |ui| {
        let (kind, at) = f.app.clone().unwrap_or_default();
        let how = match kind.as_str() {
            "windows" => "reset.app.windows",
            "mac" => "reset.app.mac",
            "folder" | "alone" => "reset.app.folder",
            "else" | "" => "reset.app.else",
            _ => "reset.app.package",
        };
        fact(ui, cx, tr(lang, "reset.app.name"), "", |ui| {
            para(ui, &t, tr(lang, how));
            if !at.is_empty() {
                ui.add_space(4.0);
                path(ui, cx, Path::new(&at));
            }
        });
        if !f.nodes.is_empty() {
            divider(ui, &t);
            fact(ui, cx, tr(lang, "reset.nodes"), "", |ui| {
                para(ui, &t, tr(lang, "reset.nodes.about"));
                for n in &f.nodes {
                    ui.add_space(4.0);
                    path(ui, cx, n);
                }
            });
        }
    });
    hand(ui, cx, f, "reset.hand");
    let Some((size, at)) = &f.folder else {
        ui.add_space(24.0);
        return sure(ui, cx, f, p);
    };
    section(ui, &t, tr(lang, "reset.data"));
    let about = say(lang, "reset.data.go.about", &[&bytes(lang, *size)]);
    for (with, key, about) in [(false, "reset.data.keep", tr(lang, "reset.data.keep.about")), (true, "reset.data.go", about.as_str())] {
        if option(ui, &t, tr(lang, key), about, p.data == with).clicked() {
            (p.data, p.backups) = (with, false);
            pick(ui, p);
        }
        ui.add_space(tokens::GAP);
    }
    path(ui, cx, at);
    if p.data {
        p = data(ui, cx, f, p);
    } else {
        ui.add_space(24.0);
    }
    sure(ui, cx, f, p);
}

fn sure(ui: &mut Ui, cx: &mut Cx<'_>, f: &Facts, p: Picked) {
    let lang = cx.lang;
    let body = if p.data { lost(f, p, false) } else { "reset.app.sure.about" };
    let words = ["reset.app.sure", body, "reset.app.go"].map(|k| tr(lang, k).to_string());
    press(ui, cx, p, "reset.app", &words, Ask::App { data: p.data, backups: p.backups });
}

/// What the user does by hand, with what to type to be copied.
fn hand(ui: &mut Ui, cx: &Cx<'_>, f: &Facts, head: &str) {
    let (lang, t) = (cx.lang, cx.t);
    let Some((how, what)) = &f.hand else { return };
    section(ui, &t, tr(lang, head));
    card(ui, &t, |ui| {
        ui.add_space(14.0);
        para(ui, &t, tr(lang, &format!("reset.hand.{how}")));
        if !what.is_empty() {
            code(ui, cx, what);
        }
        ui.add_space(14.0);
    });
}

fn code(ui: &mut Ui, cx: &Cx<'_>, what: &str) {
    let (lang, t) = (cx.lang, cx.t);
    ui.add_space(8.0);
    ui.add(Label::new(RichText::new(what).monospace().size(t.look.meta).color(t.ink)).wrap());
    ui.add_space(8.0);
    // Its word stands under the text, not a button's width in.
    widgets::copy_by(ui, what, (tr(lang, "copy"), tr(lang, "copied")), |ui, text| edge_button(ui, &t, text));
}

// ---- asking, and what came of it ----

/// The button at the foot, and the windows it opens before `ask` is done.
fn press(ui: &mut Ui, cx: &mut Cx<'_>, mut p: Picked, key: &str, words: &[String; 3], ask: Ask) {
    let (lang, t) = (cx.lang, cx.t);
    // Something that runs now writes into the home, or has the package manager.
    let busy = ask != Ask::Settings && cx.snap.jobs.iter().any(|j| j.running) || cx.snap.update.stage.is_some();
    let [head, body, go] = words;
    if danger_button(ui, &t, go, !busy).clicked() && !busy {
        p.asking = 1;
        pick(ui, p);
    }
    if busy {
        ui.add_space(8.0);
        para(ui, &t, tr(lang, "reset.busy"));
    }
    ui.add_space(24.0);
    let keep = tr(lang, "kill.ask.keep");
    let answer = match p.asking {
        1 => widgets::ask(ui, &t, id().with(key), head, body, go, keep),
        2 => {
            let [head, body, go] = ["reset.backups.sure", "reset.backups.sure.about", "reset.backups.sure.go"].map(|k| tr(lang, k));
            widgets::ask(ui, &t, id().with("backups"), head, body, go, keep)
        }
        _ => return,
    };
    let Some(yes) = answer else { return };
    p.asking = if yes && p.backups && p.asking == 1 { 2 } else { 0 };
    pick(ui, p);
    if yes && p.asking == 0 {
        cx.orders.push(Order::Reset(ask));
    }
}

/// What does it in a terminal: the folder is named where it is not the one 333-nano
/// takes by itself.
fn typed(home: &Path, user: Option<&Path>, words: &[&str]) -> String {
    let own = user.is_some_and(|u| u.join(".333-nano") == home);
    let at = if own { String::new() } else { format!(" --home '{}'", home.display().to_string().replace('\'', "'\\''")) };
    format!("333-nano{at} {}", words.join(" "))
}

/// What went wrong with `which` last.
fn failed(ui: &mut Ui, cx: &Cx<'_>, which: Which) {
    let (lang, t) = (cx.lang, cx.t);
    let Some((_, code_, about)) = cx.snap.reset.failed.as_ref().filter(|f| f.0 == which) else { return };
    let key = format!("reset.bad.{code_}");
    let known = tr(Lang::En, &key) != key;
    let words = say(lang, if known { &key } else { "reset.bad.other" }, &[about]);
    ui.add_space(16.0);
    banner(ui, &t, |ui| {
        ui.vertical(|ui| {
            note(ui, RichText::new(words).size(t.look.text).color(t.ink));
            if code_ == "no-agent" {
                let p = picked(ui);
                let ask = Ask::App { data: p.data, backups: p.backups };
                code(ui, cx, &typed(cx.home, os::user_home().as_deref(), &ask.words()));
            }
        });
    });
}

/// The whole window while the home or the app goes, and after: where the page stood.
pub fn alone(ui: &mut Ui, cx: &mut Cx<'_>) {
    let whole = ui.available_width();
    let width = whole.min(cx.t.look.page_width);
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 0.0;
        ui.add_space((whole - width) / 2.0);
        ui.vertical(|ui| {
            ui.set_width(width);
            ui.spacing_mut().item_spacing = egui::vec2(tokens::GAP, 0.0);
            ui.add_space(if whole > width { 108.0 } else { 40.0 });
            gone(ui, cx);
        });
    });
}

fn gone(ui: &mut Ui, cx: &mut Cx<'_>) {
    let (lang, t) = (cx.lang, cx.t);
    let Some(over) = cx.snap.reset.over.clone() else {
        let app = cx.snap.reset.doing == Some(Which::App);
        title(ui, cx, tr(lang, if app { "reset.app.doing" } else { "reset.all.doing" }));
        ui.add_space(12.0);
        wait_run(ui, &t);
        ui.add_space(12.0);
        if app && cx.snap.reset.facts.as_ref().and_then(|f| f.app.as_ref()).is_some_and(|a| matches!(a.0.as_str(), "rpm" | "deb" | "arch")) {
            para(ui, &t, tr(lang, "update.password"));
        }
        return;
    };
    let Over::Gone(f) = over else { return };
    title(ui, cx, tr(lang, if f.hand.is_some() { "reset.app.stopped" } else { "reset.app.done" }));
    hand(ui, cx, &f, "reset.hand.last");
    if let Some(why) = &f.stuck {
        ui.add_space(16.0);
        widgets::warning(ui, &t, &say(lang, "reset.bad.stuck", &[why]));
    }
    let kept = [(f.folder.as_ref().map(|d| &d.1), "reset.data.kept"), (f.backups.as_ref(), "reset.backups.kept")];
    if kept.iter().any(|k| k.0.is_some()) {
        section(ui, &t, tr(lang, "reset.still"));
        card(ui, &t, |ui| {
            for (i, (at, key)) in kept.iter().filter_map(|(p, k)| Some(((*p)?, *k))).enumerate() {
                if i > 0 {
                    divider(ui, &t);
                }
                fact(ui, cx, tr(lang, key), "", |ui| {
                    para(ui, &t, tr(lang, &format!("{key}.about")));
                    ui.add_space(4.0);
                    path(ui, cx, at);
                });
            }
        });
    }
    stays(ui, cx, &f, "reset.left");
    ui.add_space(24.0);
    if button(ui, &t, tr(lang, "update.close"), true, true).clicked() {
        ui.send_viewport_cmd(egui::ViewportCommand::Close);
    }
    ui.add_space(24.0);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_command_names_the_folder_only_where_333_nano_would_take_another() {
        let user = Some(Path::new("/home/sun"));
        let all = Ask::App { data: true, backups: true }.words();
        assert_eq!(typed(Path::new("/home/sun/.333-nano"), user, &all), "333-nano uninstall data backups yes");
        assert_eq!(typed(Path::new("/srv/sun's node"), user, &["uninstall", "yes"]), "333-nano --home '/srv/sun'\\''s node' uninstall yes");
    }
}
