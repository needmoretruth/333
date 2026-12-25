//! What takes things away, from the least to the most: each row leads to where it is
//! asked once more.

use super::super::Cx;
use super::super::pages::{self, Page};
use super::{Group, place, seek};
use crate::catalog::tr;
use crate::ui::widgets::{Item, card, divider};
use egui::Ui;

pub(super) fn show(ui: &mut Ui, cx: &Cx<'_>) {
    let (lang, t) = (cx.lang, cx.t);
    let mut to: Option<(Group, &'static str)> = None;
    ui.add_space(12.0);
    place(ui, &t, "settings.reset", |ui| {
        card(ui, &t, |ui| {
            if Item::new(tr(lang, "settings.clear")).icon("folder").about(tr(lang, "settings.clear.about")).open(ui, &t) {
                to = Some((Group::Space, "machine.spare"));
            }
            if cx.has("update") && cx.snap.update.previous.is_some() {
                divider(ui, &t);
                if Item::new(tr(lang, "update.back")).icon("undo-2").about(tr(lang, "settings.back.about")).open(ui, &t) {
                    to = Some((Group::Updates, "update.back"));
                }
            }
            divider(ui, &t);
            if Item::new(tr(lang, "plugins.title")).icon("layout-grid").about(tr(lang, "settings.plugins.about")).open(ui, &t) {
                pages::open(ui, Page::Plugins);
            }
            divider(ui, &t);
            if Item::new(tr(lang, "tools.retire")).icon("trash-2").bad().about(tr(lang, "settings.retire.about")).open(ui, &t) {
                to = Some((Group::Name, "tools.retire"));
            }
        });
    });
    if let Some((group, key)) = to {
        seek(ui, group, key);
    }
}
