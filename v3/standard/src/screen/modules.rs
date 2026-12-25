//! The modules card: each module the node carries, with a switch that starts or
//! stops its process, and what the node says of it; under the archive its mode,
//! under the ESP32 module the board; at the end, in expert mode, adding a module by hand.
//! A module the node does not carry is not listed: the window promises nothing
//! that is not there.

use super::{Cx, board, explained, extra, pages, tor, way};
use crate::catalog::{say, tr};
use crate::link::{Node, Order};
use crate::modules::{self, KNOWN, Known};
use crate::ui::widgets::{self, card, divider, section, switch};
use egui::{Color32, Id, RichText, Ui};

/// Whether the switch of `name` is on (a switch just pressed wins over what
/// the node last said), the state word, and its colour.
fn state(cx: &Cx<'_>, name: &str) -> (bool, String, Color32) {
    let (lang, t, snap) = (cx.lang, cx.t, cx.snap);
    let pending = snap.pending.iter().find(|(n, _)| n == name).map(|(_, on)| *on);
    let on = pending.unwrap_or_else(|| !snap.off.iter().any(|n| n == name));
    let reported = snap.status.as_ref().and_then(|s| s.module(name));
    let running = snap.node == Node::Running;
    let (word, colour) = match (on, running, reported) {
        (false, _, _) => (tr(lang, "mod.off"), t.faint),
        (true, false, _) => (tr(lang, "mod.with_node"), t.faint),
        (true, true, Some(m)) if m.state == "running" && m.ready => (tr(lang, "mod.running"), t.seal_ink),
        // Not ready and saying why (it cannot start, or will not run here):
        // not a module still on its way.
        (true, true, Some(m)) if !m.ready && !m.problems.is_empty() => (tr(lang, "mod.failed"), t.bad),
        (true, true, Some(m)) if m.state == "waiting" && m.restarts > 0 => (tr(lang, "mod.waiting"), t.quiet),
        (true, true, _) => (tr(lang, "mod.starting"), t.quiet),
    };
    (on, word.to_string(), colour)
}

/// Lines under a running module's row: what it reports as wrong, and restarts.
pub(super) fn problems(ui: &mut Ui, cx: &Cx<'_>, name: &str) {
    let (lang, t) = (cx.lang, cx.t);
    let Some(m) = cx.snap.status.as_ref().and_then(|s| s.module(name)).filter(|m| m.state != "off") else {
        return;
    };
    let mut lines: Vec<String> = m.problems.clone();
    // While it starts, what it says of its progress tells why it is not ready yet.
    // A notice another line already says in full is left out.
    if !m.ready {
        for n in &m.notices {
            let said = lines.iter().chain(&m.notices).any(|l| l != n && l.contains(n.as_str())) || lines.contains(n);
            if !said {
                lines.push(n.clone());
            }
        }
    }
    if m.restarts > 0 {
        lines.push(say(lang, "mod.restarts", &[&crate::catalog::count(lang, u64::from(m.restarts))]));
    }
    let any = !lines.is_empty();
    // Whole, wrapped: a cut problem does not tell the user why the module waits.
    for l in lines {
        // The module writes for who runs it in a terminal; here the address is set by hand.
        let l = if l.starts_with("no listen address") { tr(lang, "mod.meet.no_address").to_string() } else { crate::catalog::from_nano(lang, &l) };
        ui.add(egui::Label::new(RichText::new(l).size(t.look.meta).color(t.quiet)).wrap());
    }
    if any {
        ui.add_space(8.0);
    }
}

/// What the window calls module `name`.
pub(super) fn called(cx: &Cx<'_>, name: &str) -> String {
    if modules::of(name).is_some() { tr(cx.lang, &format!("mod.{name}")).to_string() } else { name.to_string() }
}

/// The row of module `name`: what it is, its switch and state, and what it asks.
pub(super) fn module_row(ui: &mut Ui, cx: &mut Cx<'_>, name: &str) {
    let (lang, t) = (cx.lang, &cx.t.clone());
    let name_key = format!("mod.{name}");
    let about_key = format!("mod.{name}.about");
    let known = modules::of(name).is_some();
    let (shown, about) = if known { (tr(lang, &name_key), tr(lang, &about_key)) } else { (name, "") };
    let (on, word, colour) = state(cx, name);
    let clicked = explained(ui, cx, &name_key, shown, about, |ui| {
        let r = switch(ui, t, Id::unique(("module", name)), on, true, shown);
        ui.add(egui::Label::new(RichText::new(&word).size(t.look.meta).color(colour)).selectable(false));
        r.clicked()
    });
    problems(ui, cx, name);
    // Switching off the Tor the node goes through is choosing another way, which
    // the Connection card asks; switching Tor on where it is blocked shows the
    // warning first.
    let in_use = cx.snap.way.as_ref().is_some_and(|s| s.way == n333_modkit::Way::Tor(name.to_string()));
    if clicked && on && in_use {
        way::seek(ui);
    } else if clicked && (on || !tor::holds(ui, cx, name)) {
        cx.orders.push(Order::Switch(name.to_string(), !on));
    }
    tor::panel(ui, cx, name);
    match name {
        "archive" if on => extra::archive_mode(ui, cx),
        "esp32" => board::panel(ui, cx, on),
        _ => {}
    }
}

/// The names to list: the carried modules the window has words for in its
/// order, then those the user added. Outside expert mode an expert one is listed
/// only while it is on. The board's is always listed: a board the system does not
/// find is when its row is needed most. The Tor the app carries is a way to connect, not a module to switch
/// ([`super::way`]), the one that keeps the installers has its switch on their
/// page ([`super::share`]), the one that looks for newer versions on the version's
/// ([`super::update`]). The letters', the history's and the board's are where those are set.
fn listed(cx: &Cx<'_>) -> Vec<String> {
    let carried = |n: &str| cx.snap.installed.iter().any(|(i, _)| i == n);
    let wanted = |k: &Known| *cx.expert || state(cx, k.name).0 || !k.expert;
    let there = |n: &str| n333_plugin::names::FEATURES.iter().all(|f| f.module != Some(n) || cx.has(f.name));
    let elsewhere = [crate::entry::TOR, pages::MODULE, crate::update::MODULE, "mail", "archive", "esp32"];
    let mut names: Vec<String> =
        KNOWN.iter().filter(|k| !elsewhere.contains(&k.name) && there(k.name) && carried(k.name) && wanted(k)).map(|k| k.name.to_string()).collect();
    names.extend(cx.snap.installed.iter().filter(|(n, _)| modules::of(n).is_none()).map(|(n, _)| n.clone()));
    names
}

/// The modules card.
pub(super) fn list(ui: &mut Ui, cx: &mut Cx<'_>) {
    let t = cx.t;
    let names = listed(cx);
    // They run beside a node, which a computer kept without a network has none of.
    if cx.snap.offline || names.is_empty() && !*cx.expert {
        return;
    }
    section(ui, &t, tr(cx.lang, "section.modules"));
    card(ui, &t, |ui| {
        if names.is_empty() {
            widgets::row(
                ui,
                t.look.row,
                |ui| {
                    widgets::line(ui, RichText::new(tr(cx.lang, "mod.none")).size(t.look.text).color(t.dim));
                },
                |_| (),
            );
        }
        for (i, name) in names.iter().enumerate() {
            if i > 0 {
                divider(ui, &t);
            }
            module_row(ui, cx, name);
        }
        if *cx.expert {
            divider(ui, &t);
            extra::install(ui, cx);
        }
    });
}
