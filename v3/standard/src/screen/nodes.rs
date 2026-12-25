//! The nodes of this home's name (spec/stable.md 4.2): the ones this computer runs,
//! one more here, and the file that makes one on another computer. Each is a
//! believer of its own; the one key they sign with makes them this user's.

use super::first::{ended, running};
use super::letters::{folder, free};
use super::pages::{self, Page};
use super::{Cx, choose, manual, name, named, open_state};
use crate::catalog::{Lang, bytes, count, from_nano, say, tr};
use crate::grow::{self, ADD, Ask, COPY, REMOVE, What};
use crate::link::{Node, Order};
use crate::ui::fonts::strong;
use crate::ui::tokens;
use crate::ui::widgets::{self, ask, button, card, divider, note, para, quiet_button, row, section};
use egui::{FontId, Id, Label, RichText, Ui};
use n333_modkit::Way;
use std::path::PathBuf;

/// What one more node takes on this computer, as measured with ten more of them on one program
/// (spec/stable.md 4.2): memory, disk, and what it sends and receives in a day.
const COST: [u64; 3] = [44 << 10, 40 << 10, 32 << 10];

fn threes_id() -> Id {
    Id::unique("nodes-threes")
}

fn file_id() -> Id {
    Id::unique("nodes-file")
}

fn sure_id() -> Id {
    Id::unique("nodes-remove")
}

/// The way to the page, a row of the name's card.
pub(super) fn door(ui: &mut Ui, cx: &Cx<'_>) {
    let (lang, t) = (cx.lang, cx.t);
    if cx.snap.names.own.is_empty() {
        return;
    }
    let n = cx.snap.names.own.len() + others(cx).len();
    divider(ui, &t);
    let pressed = row(
        ui,
        t.look.row,
        |ui| {
            named(ui, cx, /* i */ "nodes.title", RichText::new(tr(lang, "nodes.title")).size(t.look.text));
            ui.add_space(tokens::GAP);
            widgets::line(ui, RichText::new(say(lang, "nodes.count", &[&count(lang, n as u64)])).size(t.look.meta).color(t.dim));
        },
        |ui| quiet_button(ui, &t, tr(lang, "nodes.open")).clicked(),
    );
    if pressed {
        pages::open(ui, Page::Nodes);
    }
    manual::under(ui, cx, "nodes.title");
}

/// Why the job of kind `kind` did not do it, if it did not. A search the user ended
/// did what they asked.
pub(super) fn failed(ui: &mut Ui, cx: &Cx<'_>, kind: &str) {
    if let Some(d) = ended(cx, kind).filter(|d| !d.ok && !d.said.contains(tr(Lang::En, "nano.name.quit"))) {
        ui.add_space(8.0);
        note(ui, RichText::new(from_nano(cx.lang, &d.said)).size(cx.t.look.meta).color(cx.t.bad));
    }
}

/// The name of a page that is under another one, with its "i".
pub(super) fn heading(ui: &mut Ui, cx: &Cx<'_>, key: &str) {
    let t = cx.t;
    let title = RichText::new(tr(cx.lang, key)).family(strong()).size(t.look.hero).color(t.ink);
    let tall = widgets::tall(ui, 30.0, t.look.hero, strong());
    row(ui, tall, |ui| named(ui, cx, key, title), |_| ());
    ui.add_space(8.0);
    manual::under(ui, cx, key);
}

/// The page.
pub(super) fn show(ui: &mut Ui, cx: &mut Cx<'_>) {
    let (lang, t) = (cx.lang, cx.t);
    heading(ui, cx, /* i */ "nodes.title");
    note(ui, RichText::new(tr(lang, "nodes.about")).size(t.look.text).line_height(Some(25.0)).color(t.dim));
    section(ui, &t, tr(lang, "nodes.here"));
    here(ui, cx);
    there(ui, cx);
    // A node of the name is signed by its keys, which may be on the other computer.
    if !super::apart::away(ui, cx) {
        more(ui, cx);
        elsewhere(ui, cx);
    }
    super::apart::among_nodes(ui, cx);
    remove(ui, cx);
}

/// The nodes this computer runs, each with what it does now.
fn here(ui: &mut Ui, cx: &mut Cx<'_>) {
    let own = cx.snap.names.own.clone();
    let idle = !running(cx, ADD) && !running(cx, REMOVE) && !running(cx, grow::MOVE);
    card(ui, &cx.t, |ui| {
        for (i, id) in own.iter().enumerate() {
            if i > 0 {
                divider(ui, &cx.t);
            }
            one(ui, cx, id, i == 0, i > 0 && idle);
        }
    });
    failed(ui, cx, REMOVE);
}

/// The nodes of this name on other computers, as the network shows them. One removed
/// here is among them until the network forgets it.
fn others(cx: &Cx<'_>) -> Vec<String> {
    let removed = cx.home.join("removed-nodes");
    let names = cx.snap.status.as_ref().map(|s| s.names.clone()).unwrap_or_default();
    names.iter().filter(|n| n.mine && !n.own && !removed.join(&n.id).exists()).map(|n| n.id.clone()).collect()
}

fn there(ui: &mut Ui, cx: &Cx<'_>) {
    let ids = others(cx);
    if ids.is_empty() {
        return;
    }
    section(ui, &cx.t, tr(cx.lang, "nodes.there"));
    card(ui, &cx.t, |ui| {
        for (i, id) in ids.iter().enumerate() {
            if i > 0 {
                divider(ui, &cx.t);
            }
            one(ui, cx, id, false, false);
        }
    });
}

/// One node: its name, whether it prayed, and its button when it can be removed.
fn one(ui: &mut Ui, cx: &Cx<'_>, id: &str, first: bool, removes: bool) {
    let (lang, t) = (cx.lang, cx.t);
    let is = cx.snap.status.as_ref().and_then(|s| s.names.iter().find(|n| n.id == id));
    let state = match is {
        _ if cx.snap.node != Node::Running => "nodes.off",
        Some(n) if n.praying => "nodes.prayed",
        _ => "nodes.waits",
    };
    ui.add_space(12.0);
    row(
        ui,
        t.look.control,
        |ui| {
            ui.vertical(|ui| {
                let font = FontId::monospace(t.look.text);
                ui.add(Label::new(super::me::written(&super::home::short(id), &font, t.seal_ink, t.ink)).selectable(false));
                ui.add_space(3.0);
                let said = tr(lang, state);
                let said = if first { format!("{}. {said}", tr(lang, "names.own")) } else { said.to_string() };
                widgets::line(ui, RichText::new(said).size(t.look.meta).color(t.dim));
            });
        },
        |ui| {
            ui.spacing_mut().item_spacing.x = 0.0;
            if removes && quiet_button(ui, &t, tr(lang, "nodes.remove")).clicked() {
                ui.data_mut(|d| d.insert_temp(sure_id(), id.to_string()));
            }
            widgets::copy(ui, &t, id, (tr(lang, "copy"), tr(lang, "copied")));
        },
    );
    ui.add_space(12.0);
}

/// Asks before a node is stopped for good.
fn remove(ui: &Ui, cx: &mut Cx<'_>) {
    let Some(id) = ui.data(|d| d.get_temp::<String>(sure_id())) else { return };
    let (lang, t) = (cx.lang, cx.t);
    let body = say(lang, "nodes.remove.body", &[&super::home::short(&id)]);
    if let Some(yes) = ask(ui, &t, sure_id(), tr(lang, "nodes.remove.title"), &body, tr(lang, "nodes.remove"), tr(lang, "plugins.cancel")) {
        ui.data_mut(|d| d.remove_temp::<String>(sure_id()));
        if yes {
            cx.orders.push(Order::Job(grow::remove(&id)));
        }
    }
}

/// What one more takes, as measured.
fn cost(ui: &mut Ui, cx: &Cx<'_>) {
    let (lang, t) = (cx.lang, cx.t);
    let [memory, disk, day] = COST.map(|n| bytes(lang, n));
    note(ui, RichText::new(say(lang, "nodes.cost", &[&memory, &disk, &day])).size(t.look.text).color(t.ink));
    ui.add_space(4.0);
    para(ui, &t, tr(lang, "nodes.cost.about"));
    ui.add_space(16.0);
}

/// One more on this computer: what it takes, and a name with more 3s for who wants one.
fn more(ui: &mut Ui, cx: &mut Cx<'_>) {
    let (lang, t) = (cx.lang, cx.t);
    section(ui, &t, tr(lang, "nodes.add.title"));
    let adding = running(cx, ADD);
    // One search at a time: they share this computer's threads.
    let taken = !adding && (name::busy(cx) || running(cx, grow::MOVE));
    let mut asked = None;
    let mut threes = n333_wire::MARK_STEP;
    card(ui, &t, |ui| {
        ui.add_space(16.0);
        if adding {
            if !name::searching(ui, cx, false) {
                para(ui, &t, tr(lang, "nodes.adding"));
                ui.add_space(12.0);
                widgets::wait_run(ui, &t);
            }
            ui.add_space(16.0);
            return;
        }
        cost(ui, cx);
        if open_state(ui, threes_id()) {
            divider(ui, &t);
            ui.add_space(16.0);
            threes = name::choose(ui, cx, threes_id().with("count"), n333_wire::MARK_STEP);
            ui.add_space(16.0);
        }
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing = egui::vec2(tokens::GAP, tokens::GAP);
            if button(ui, &t, tr(lang, "nodes.add"), true, !taken).clicked() {
                asked = Some(Ask { what: What::Add, threes, backup: None });
            }
            if !open_state(ui, threes_id()) && button(ui, &t, tr(lang, "nodes.threes"), false, !taken).clicked() {
                ui.data_mut(|d| d.insert_temp(threes_id(), true));
            }
        });
        if taken {
            ui.add_space(10.0);
            para(ui, &t, tr(lang, "name.busy"));
        }
        if ended(cx, ADD).is_some_and(|d| d.ok) {
            ui.add_space(10.0);
            note(ui, RichText::new(tr(lang, "nodes.added")).size(t.look.label).color(t.ink));
        }
        failed(ui, cx, ADD);
        ui.add_space(16.0);
    });
    if let Some(a) = name::agreed(ui, cx, threes_id(), threes, asked) {
        ui.data_mut(|d| d.remove_temp::<bool>(threes_id()));
        cx.orders.push(Order::Grow(a));
    }
}

/// One more on another computer: the file that makes it there, and what to do with it.
fn elsewhere(ui: &mut Ui, cx: &mut Cx<'_>) {
    let (lang, t) = (cx.lang, cx.t);
    section(ui, &t, tr(lang, "nodes.other.title"));
    let file = ui.data(|d| d.get_temp::<PathBuf>(file_id())).filter(|_| ended(cx, COPY).is_some_and(|d| d.ok));
    card(ui, &t, |ui| {
        ui.add_space(16.0);
        for (i, key) in ["nodes.other.one", "nodes.other.two"].into_iter().enumerate() {
            ui.add_space(if i > 0 { 6.0 } else { 0.0 });
            note(ui, RichText::new(format!("{}. {}", i + 1, tr(lang, key))).size(t.look.text).line_height(Some(24.0)).color(t.ink));
        }
        // The same name seen with this address and through Tor would tie the two.
        let way = match cx.snap.way.as_ref().map(|w| &w.way) {
            Some(Way::Tor(_) | Way::Held(_)) => Some("nodes.other.tor"),
            Some(Way::Vpn) => Some("nodes.other.vpn"),
            _ => None,
        };
        if let Some(key) = way {
            ui.add_space(8.0);
            para(ui, &t, tr(lang, key));
        }
        ui.add_space(14.0);
        match file {
            Some(at) if at.exists() => written(ui, cx, &at),
            was => {
                if was.is_some() {
                    para(ui, &t, tr(lang, "nodes.copy.deleted"));
                    ui.add_space(10.0);
                }
                if button(ui, &t, tr(lang, "nodes.copy"), false, !running(cx, COPY)).clicked()
                    && let (Some(folder), Some(own)) = (folder(), cx.snap.names.own.first())
                {
                    let at = free(&folder, &format!("{}.333node", n333_wire::name_start(own)));
                    ui.data_mut(|d| d.insert_temp(file_id(), at.clone()));
                    cx.orders.push(Order::Job(grow::copy(&at.display().to_string())));
                }
                failed(ui, cx, COPY);
            }
        }
        ui.add_space(16.0);
    });
}

/// The file that was written: where it is, and a button that deletes it once used.
fn written(ui: &mut Ui, cx: &Cx<'_>, at: &std::path::Path) {
    let (lang, t) = (cx.lang, cx.t);
    note(ui, RichText::new(tr(lang, "nodes.copied")).family(strong()).size(t.look.text).color(t.ink));
    ui.add_space(4.0);
    let mut job = egui::text::LayoutJob::simple(at.display().to_string(), FontId::monospace(t.look.meta), t.dim, ui.available_width());
    // A path has no words to keep whole.
    job.wrap.break_anywhere = true;
    ui.add(Label::new(job));
    ui.add_space(12.0);
    widgets::warning(ui, &t, tr(lang, "nodes.other.care"));
    ui.add_space(14.0);
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing = egui::vec2(tokens::GAP, tokens::GAP);
        if choose::can_show()
            && let Some(folder) = at.parent()
            && button(ui, &t, tr(lang, "nodes.copy.show"), false, true).clicked()
        {
            choose::show(folder);
        }
        if widgets::danger_button(ui, &t, tr(lang, "nodes.copy.delete"), true).clicked() {
            let _ = std::fs::remove_file(at);
        }
    });
}
