//! This node's name: its backup, going on under a new one, new keys, the names put
//! away, and ending it.

use super::super::pages::{self, Page};
use super::super::{Cx, away, backup, me, plugins, tools, with_mark};
use super::place;
use crate::catalog::tr;
use crate::ui::tokens;
use crate::ui::widgets::{Item, card, divider, section};
use egui::Ui;

pub(super) fn show(ui: &mut Ui, cx: &mut Cx<'_>) {
    let (lang, t) = (cx.lang, cx.t);
    ui.add_space(12.0);
    place(ui, &t, "names.own", |ui| me::card(ui, cx));
    plugins::name_trouble(ui, cx);
    let mut to = None;
    ui.add_space(tokens::GAP * 2.0);
    card(ui, &t, |ui| {
        if cx.snap.has_identity {
            place(ui, &t, "backup.title", |ui| {
                let kept = backup::kept(cx);
                let item = Item::new(tr(lang, "backup.title")).icon("key-round").about(tr(lang, "backup.row")).value(kept.0).tone(kept.1);
                if with_mark(ui, cx, "backup.title", item, |item, ui| item.open(ui, &t)) {
                    to = Some(Page::Backup);
                }
            });
            divider(ui, &t);
        }
        if !cx.snap.names.own.is_empty() {
            place(ui, &t, "move.title", |ui| {
                let going = if super::super::moving::going(cx) { tr(lang, "move.looking") } else { "" };
                let item = Item::new(tr(lang, "move.title")).icon("forward").about(tr(lang, "move.row")).value(going).tone(t.seal_ink);
                if with_mark(ui, cx, "move.title", item, |item, ui| item.open(ui, &t)) {
                    to = Some(Page::Move);
                }
            });
            divider(ui, &t);
        }
        place(ui, &t, "tools.rotate", |ui| tools::alone(ui, cx, "tools.rotate", "refresh-cw"));
        away::rows(ui, cx);
    });
    if let Some(page) = to {
        pages::open(ui, page);
    }
    // What cannot be undone stands apart from the rest.
    section(ui, &t, tr(lang, "settings.end"));
    card(ui, &t, |ui| place(ui, &t, "tools.retire", |ui| tools::alone(ui, cx, "tools.retire", "trash-2")));
}
