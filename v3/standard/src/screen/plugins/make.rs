//! The page for whoever makes a plugin: a sample to start from with a guide for an AI, a
//! folder that is worked in, and what is on now as one file.

use super::super::choose;
use super::super::{Cx, open_state, setting};
use super::{bring, doing, picked, unseen, went_wrong, written};
use crate::catalog::tr;
use crate::link::Order;
use crate::plugins::{Ask, Save};
use crate::ui::tokens;
use crate::ui::widgets::{Item, button, card, copy, divider, field, note, para, quiet_button, switch};
use egui::{Id, RichText, Ui};
use std::path::PathBuf;

/// The page.
pub(in crate::screen) fn show(ui: &mut Ui, cx: &mut Cx<'_>) {
    let (lang, t) = (cx.lang, cx.t);
    let (sample, folder, save) = (Id::unique("plugin-sample"), Id::unique("plugin-folder"), Id::unique("plugin-save"));
    let (mut to, mut from) = (picked(ui, sample), picked(ui, folder));
    para(ui, &t, tr(lang, "plugins.make.page"));
    doing(ui, cx);
    went_wrong(ui, cx);
    ui.add_space(t.look.gap_card);
    card(ui, &t, |ui| {
        if row(ui, cx, ("pencil", "plugins.make", ""), "plugins.make.go", true) {
            choose::ask(ui, sample, tr(lang, "plugins.make"), false);
        }
        to = to.take().or_else(|| written(ui, cx, sample, "share.path"));
        divider(ui, &t);
        if row(ui, cx, ("folder", "plugins.folder", ""), "share.choose", true) {
            choose::ask(ui, folder, tr(lang, "plugins.folder"), false);
        }
        from = from.take().or_else(|| written(ui, cx, folder, "share.path"));
        divider(ui, &t);
        let any = cx.snap.plugins.plan.plugins.iter().any(|p| p.entry.on) || !cx.snap.plugins.plan.own_away.is_empty() || !cx.snap.plugins.plan.kept.is_empty();
        let open = open_state(ui, save);
        let why = if any { "" } else { "plugins.save.none" };
        if row(ui, cx, ("package", "plugins.save", why), if open { "plugins.cancel" } else { "plugins.save.go" }, any || open) {
            ui.data_mut(|d| d.insert_temp(save, !open));
        }
        let form = save.with("form");
        if open {
            let top = ui.cursor().min;
            saving(ui, cx, save);
            bring(ui, form, top, "open");
        } else {
            unseen(ui, form);
        }
    });
    if let Some(p) = to {
        cx.orders.push(Order::Plugin(Ask::Sample(PathBuf::from(p))));
    }
    if let Some(p) = from {
        cx.orders.push(Order::Plugin(Ask::Make(PathBuf::from(p))));
    }
    came(ui, cx);
}

/// One way to start: its icon and its key, and in the place of what it is good for why it
/// cannot be done now (`why`); whether its button `go` was pressed.
fn row(ui: &mut Ui, cx: &Cx<'_>, (icon, key, why): (&str, &str, &str), go: &str, enabled: bool) -> bool {
    let (lang, about) = (cx.lang, if why.is_empty() { format!("{key}.about") } else { why.to_string() });
    Item::new(tr(lang, key)).icon(icon).about(tr(lang, &about)).with(ui, &cx.t, |ui| button(ui, &cx.t, tr(lang, go), false, enabled).clicked())
}

/// What the file is to be called and hold, then where it goes.
fn saving(ui: &mut Ui, cx: &mut Cx<'_>, id: Id) {
    let (lang, t) = (cx.lang, cx.t);
    let (state, place) = (id.with("words"), id.with("place"));
    let mut s: Save = ui.data(|d| d.get_temp::<Writing>(state)).map(|a| a.0).unwrap_or_default();
    ui.add_space(4.0);
    let wide = ui.available_width();
    note(ui, RichText::new(tr(lang, "plugins.save.name")).size(t.look.label).color(t.ink));
    ui.add_space(6.0);
    field(ui, &t, &mut s.name, tr(lang, "plugins.save.name.hint"), wide, 1);
    ui.add_space(12.0);
    note(ui, RichText::new(tr(lang, "plugins.save.words")).size(t.look.label).color(t.ink));
    ui.add_space(6.0);
    field(ui, &t, &mut s.about, tr(lang, "plugins.save.words.hint"), wide, 2);
    ui.add_space(4.0);
    let own = tr(lang, "plugins.save.own");
    if setting(ui, cx, own, tr(lang, "plugins.save.own.about"), |ui| switch(ui, &t, id.with("own"), s.own, true, own).clicked()) {
        s.own = !s.own;
    }
    if button(ui, &t, tr(lang, "plugins.save.where"), true, true).clicked() {
        choose::ask(ui, place, tr(lang, "plugins.save.where"), false);
    }
    ui.add_space(16.0);
    if let Some(p) = picked(ui, place).or_else(|| written(ui, cx, place, "share.path")) {
        // Without a name of its own it is called what the field shows.
        if s.name.trim().is_empty() {
            s.name = tr(lang, "plugins.save.name.hint").to_string();
        }
        cx.orders.push(Order::Plugin(Ask::Save(Save { to: PathBuf::from(p), ..s })));
        ui.data_mut(|d| {
            d.insert_temp(id, false);
            d.remove::<Writing>(state);
        });
        return;
    }
    ui.data_mut(|d| d.insert_temp(state, Writing(s)));
}

/// What is being written, between frames.
#[derive(Clone, Default)]
struct Writing(Save);

/// The file or the folder that was made, and what to do with it.
pub(super) fn came(ui: &mut Ui, cx: &mut Cx<'_>) {
    let id = Id::unique("plugins-saved");
    let Some(at) = cx.snap.plugins.saved.clone() else { return unseen(ui, id) };
    let (lang, t) = (cx.lang, cx.t);
    let made = at.is_dir();
    ui.add_space(12.0);
    let top = ui.cursor().min;
    crate::ui::widgets::panel(ui, &t, |ui| {
        note(ui, RichText::new(tr(lang, if made { "plugins.made" } else { "plugins.saved" })).size(t.look.text).color(t.ink));
        ui.add_space(4.0);
        note(ui, RichText::new(at.display().to_string()).monospace().size(t.look.meta).color(t.dim));
        ui.add_space(14.0);
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing.x = tokens::GAP;
            if made && let Ok(guide) = std::fs::read_to_string(at.join(n333_plugin::guide::FILE)) {
                copy(ui, &t, &guide, (tr(lang, "plugins.guide.copy"), tr(lang, "copied")));
            }
            if choose::can_show() && quiet_button(ui, &t, tr(lang, "plugins.show")).clicked() {
                choose::show(if made { &at } else { at.parent().unwrap_or(&at) });
            }
            if quiet_button(ui, &t, tr(lang, "plugins.close")).clicked() {
                cx.orders.push(Order::Plugin(Ask::Leave));
            }
        });
    });
    bring(ui, id, top, &at.display().to_string());
}
