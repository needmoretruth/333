//! This node's name: its backup, going on under a new one, signing files, keeping its keys
//! on a computer without the internet, new keys, the names put away, and ending it.

use super::super::pages::{self, Page};
use super::super::{Cx, apart, away, backup, files, me, moving, plugins, tools, with_mark};
use super::place;
use crate::catalog::tr;
use crate::ui::tokens;
use crate::ui::widgets::{Item, card, divider, section};
use egui::Ui;
use n333_modkit::kept::Place;

pub(super) fn show(ui: &mut Ui, cx: &mut Cx<'_>) {
    let (lang, t) = (cx.lang, cx.t);
    ui.add_space(12.0);
    place(ui, &t, "names.own", |ui| me::card(ui, cx));
    plugins::name_trouble(ui, cx);
    // Where the keys are on the other computer, that one signs what is done to the name.
    let there = apart::away(ui, cx);
    ui.add_space(tokens::GAP * 2.0);
    card(ui, &t, |ui| {
        // Where the backup is on the other computer only, there is none to show here.
        if cx.snap.has_identity && (!there || matches!(cx.snap.backup, Some(Place::Computer | Place::Folder))) {
            let kept = backup::kept(cx);
            let item = Item::new(tr(lang, "backup.title")).icon("key-round").about(tr(lang, "backup.row")).value(kept.0).tone(kept.1);
            row(ui, cx, "backup.title", item, Page::Backup);
            divider(ui, &t);
        }
        if !cx.snap.names.own.is_empty() {
            let going = if moving::going(cx) { tr(lang, "move.looking") } else { "" };
            let item = Item::new(tr(lang, "move.title")).icon("forward").about(tr(lang, "move.row")).value(going).tone(t.seal_ink);
            row(ui, cx, "move.title", item, if there { Page::Apart } else { Page::Move });
            divider(ui, &t);
        }
        if place(ui, &t, "files.title", |ui| files::door(ui, cx)) {
            divider(ui, &t);
        }
        if place(ui, &t, "apart.title", |ui| apart::door(ui, cx)) {
            divider(ui, &t);
        }
        signed(ui, cx, "tools.rotate", "refresh-cw", there);
        away::rows(ui, cx);
    });
    // What cannot be undone stands apart from the rest.
    section(ui, &t, tr(lang, "settings.end"));
    card(ui, &t, |ui| signed(ui, cx, "tools.retire", "trash-2", there));
}

/// A row that leads to `page`.
fn row(ui: &mut Ui, cx: &Cx<'_>, key: &str, item: Item<'_>, page: Page) {
    if place(ui, &cx.t, key, |ui| with_mark(ui, cx, key, item, |item, ui| item.open(ui, &cx.t))) {
        pages::open(ui, page);
    }
}

/// The command `key`, which only the backup signs: where that is on the other computer
/// (`there`), the way to a request to it.
fn signed(ui: &mut Ui, cx: &mut Cx<'_>, key: &str, icon: &str, there: bool) {
    let t = cx.t;
    if there {
        let item = Item::new(tr(cx.lang, key)).icon(icon).about(tr(cx.lang, "apart.there"));
        row(ui, cx, key, item, Page::Apart);
    } else {
        place(ui, &t, key, |ui| tools::alone(ui, cx, key, icon));
    }
}
