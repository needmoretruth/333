//! Going on under a new name (`333-nano move`, spec/stable.md 12.9): a fresh one, or
//! one with more 3s. The name of now signs for the next with the backup, so a copied
//! folder moves nothing, and what others know of it goes along.

use super::first::{ended, running};
use super::nodes::{failed, heading};
use super::pages::{self, Page};
use super::{Cx, manual, name, named};
use crate::catalog::tr;
use crate::grow::{ADD, Ask, MOVE, What};
use crate::jobs::Secret;
use crate::link::Order;
use crate::ui::fonts::strong;
use crate::ui::widgets::{self, ask, button, card, divider, field, note, para, quiet_button, row, section};
use egui::{FontId, Id, Label, RichText, Ui};
use n333_modkit::kept::Place;

fn typed() -> Id {
    Id::unique("moving-backup")
}

fn sure() -> Id {
    Id::unique("moving-sure")
}

/// The name it had when the move was asked for.
fn from() -> Id {
    Id::unique("moving-from")
}

/// The way to the page, a row of the name's card; while a new name is looked for it
/// says so.
pub(super) fn door(ui: &mut Ui, cx: &mut Cx<'_>) {
    let (lang, t) = (cx.lang, cx.t);
    if cx.snap.names.own.is_empty() {
        return;
    }
    divider(ui, &t);
    let going = running(cx, MOVE);
    let pressed = row(
        ui,
        t.look.row,
        |ui| {
            named(ui, cx, /* i */ "move.title", RichText::new(tr(lang, "move.title")).size(t.look.text));
            if going {
                widgets::line(ui, RichText::new(tr(lang, "move.looking")).size(t.look.meta).color(t.seal_ink));
            }
        },
        |ui| quiet_button(ui, &t, tr(lang, "move.open")).clicked(),
    );
    if pressed {
        // Where the backup is on the other computer, that one signs the move.
        pages::open(ui, if super::apart::away(ui, cx) { Page::Apart } else { Page::Move });
    }
    manual::under(ui, cx, "move.title");
}

/// The user leaves the page: a typed backup does not stay in the window.
pub(super) fn close(ui: &Ui) {
    ui.data_mut(|d| d.remove_temp::<String>(typed()));
}

/// One of the two names, under what it is.
fn one(ui: &mut Ui, cx: &Cx<'_>, key: &str, id: &str) {
    let (lang, t) = (cx.lang, cx.t);
    ui.add_space(12.0);
    row(
        ui,
        t.look.control,
        |ui| {
            ui.vertical(|ui| {
                widgets::line(ui, RichText::new(tr(lang, key)).size(t.look.meta).color(t.dim));
                ui.add_space(3.0);
                let font = FontId::monospace(t.look.text);
                ui.add(Label::new(super::me::written(&super::home::short(id), &font, t.seal_ink, t.ink)).selectable(false));
            });
        },
        |ui| widgets::copy(ui, &t, id, (tr(lang, "copy"), tr(lang, "copied"))),
    );
    ui.add_space(12.0);
}

/// The page.
pub(super) fn show(ui: &mut Ui, cx: &mut Cx<'_>) {
    let (lang, t) = (cx.lang, cx.t);
    heading(ui, cx, /* i */ "move.title");
    let Some(own) = cx.snap.names.own.first().cloned() else { return };
    let before = ui.data(|d| d.get_temp::<String>(from()));
    if let Some(old) = before.filter(|old| *old != own && ended(cx, MOVE).is_some_and(|d| d.ok)) {
        moved(ui, cx, &old, &own);
        return;
    }
    note(ui, RichText::new(tr(lang, "move.about")).size(t.look.text).line_height(Some(25.0)).color(t.dim));
    ui.add_space(t.look.gap_card);
    if running(cx, MOVE) {
        card(ui, &t, |ui| {
            ui.add_space(16.0);
            if !name::searching(ui, cx, false) {
                para(ui, &t, tr(lang, "move.going"));
                ui.add_space(12.0);
                widgets::wait_run(ui, &t);
            }
            ui.add_space(16.0);
        });
    } else {
        pick(ui, cx, own);
    }
}

/// The field of the backup, which this computer does not have.
fn backup(ui: &mut Ui, cx: &Cx<'_>, text: &mut String) {
    let t = cx.t;
    divider(ui, &t);
    ui.add_space(14.0);
    para(ui, &t, tr(cx.lang, "move.backup"));
    ui.add_space(10.0);
    field(ui, &t, text, "333backup1 ...", ui.available_width(), 1);
    ui.add_space(16.0);
}

/// The name now, the 3s of the next one, the backup when this computer does not have
/// it, and the question before it moves.
fn pick(ui: &mut Ui, cx: &mut Cx<'_>, own: String) {
    let (lang, t) = (cx.lang, cx.t);
    card(ui, &t, |ui| {
        one(ui, cx, "move.now", &own);
    });
    section(ui, &t, tr(lang, "move.next"));
    let here = matches!(cx.snap.backup, Some(Place::Computer | Place::Folder));
    let mut text = ui.data(|d| d.get_temp::<String>(typed())).unwrap_or_default();
    // One search at a time: they share this computer's threads.
    let taken = name::busy(cx) || running(cx, ADD);
    let (mut go, mut threes) = (false, 0);
    card(ui, &t, |ui| {
        ui.add_space(16.0);
        // Nobody means to lose the 3s they have.
        let has = own.bytes().take_while(|b| *b == b'3').count();
        threes = name::choose(ui, cx, Id::unique("moving-threes"), u8::try_from(has).unwrap_or(0));
        ui.add_space(18.0);
        if !here {
            backup(ui, cx, &mut text);
        }
        go = button(ui, &t, tr(lang, "move.go"), true, !taken && (here || text.contains("333backup1"))).clicked();
        if taken {
            ui.add_space(10.0);
            para(ui, &t, tr(lang, "name.busy"));
        }
        failed(ui, cx, MOVE);
        ui.add_space(16.0);
    });
    if go {
        ui.data_mut(|d| d.insert_temp(sure(), true));
    }
    ui.data_mut(|d| d.insert_temp(typed(), text.clone()));
    let backup = (!here).then_some(Secret(text));
    let mut asked = None;
    if ui.data(|d| d.get_temp::<bool>(sure())).unwrap_or(false)
        && let Some(yes) = ask(ui, &t, sure(), tr(lang, "move.ask"), tr(lang, "move.ask.body"), tr(lang, "move.ask.go"), tr(lang, "plugins.cancel"))
    {
        ui.data_mut(|d| d.remove_temp::<bool>(sure()));
        asked = yes.then_some(Ask { what: What::Move, threes, backup });
    }
    if let Some(a) = name::agreed(ui, cx, sure(), threes, asked) {
        ui.data_mut(|d| {
            d.remove_temp::<String>(typed());
            d.insert_temp(from(), own);
        });
        cx.orders.push(Order::Grow(a));
    }
}

/// The name moved: the two of them, and what happens now.
fn moved(ui: &mut Ui, cx: &mut Cx<'_>, old: &str, new: &str) {
    let (lang, t) = (cx.lang, cx.t);
    ui.add_space(8.0);
    let done = card(ui, &t, |ui| {
        ui.add_space(16.0);
        note(ui, RichText::new(tr(lang, "move.done")).family(strong()).size(t.look.section).color(t.ink));
        ui.add_space(4.0);
        para(ui, &t, tr(lang, "move.done.about"));
        ui.add_space(14.0);
        divider(ui, &t);
        one(ui, cx, "move.next", new);
        divider(ui, &t);
        one(ui, cx, "move.old", old);
        ui.add_space(4.0);
        let done = button(ui, &t, tr(lang, "backup.done"), true, true).clicked();
        ui.add_space(16.0);
        done
    });
    if done {
        ui.data_mut(|d| d.remove_temp::<String>(from()));
        cx.orders.push(Order::Forget(MOVE));
        pages::open(ui, Page::Name);
    }
}
