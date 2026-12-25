//! Setting back and taking away: the three, each with a page that says what goes and what
//! stays before it asks, and under them the ways to take only a part away.

use super::super::pages::{self, Page};
use super::super::{Cx, reset};
use super::{Group, place, seek};
use crate::catalog::tr;
use crate::reset::Which;
use crate::ui::widgets::{Item, card, divider, section};
use egui::Ui;

pub(super) fn show(ui: &mut Ui, cx: &Cx<'_>) {
    let (lang, t) = (cx.lang, cx.t);
    ui.add_space(12.0);
    place(ui, &t, "settings.reset", |ui| {
        card(ui, &t, |ui| {
            for (i, (which, icon)) in [(Which::Settings, "undo-2"), (Which::All, "trash-2"), (Which::App, "log-out")].into_iter().enumerate() {
                if i > 0 {
                    divider(ui, &t);
                }
                let key = reset::key(which);
                let about = tr(lang, &format!("{key}.about")).to_string();
                let item = Item::new(tr(lang, key)).icon(icon).about(&about);
                let item = if which == Which::Settings { item } else { item.bad() };
                if place(ui, &t, key, |ui| item.open(ui, &t)) {
                    pages::open(ui, Page::Reset(which));
                }
            }
        });
    });
    section(ui, &t, tr(lang, "reset.part"));
    card(ui, &t, |ui| {
        if Item::new(tr(lang, "settings.clear")).icon("folder").about(tr(lang, "settings.clear.about")).open(ui, &t) {
            seek(ui, Group::Space, "machine.spare");
        }
        divider(ui, &t);
        if Item::new(tr(lang, "plugins.title")).icon("layout-grid").about(tr(lang, "settings.plugins.about")).open(ui, &t) {
            pages::open(ui, Page::Plugins);
        }
        if cx.has("update") && cx.snap.update.previous.is_some() {
            divider(ui, &t);
            if Item::new(tr(lang, "update.back")).icon("undo-2").about(tr(lang, "settings.back.about")).open(ui, &t) {
                seek(ui, Group::Updates, "update.back");
            }
        }
        divider(ui, &t);
        if Item::new(tr(lang, "tools.retire")).icon("x").bad().about(tr(lang, "settings.retire.about")).open(ui, &t) {
            seek(ui, Group::Name, "tools.retire");
        }
    });
}
