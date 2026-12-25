//! What the app comes with that can be switched off, making a plugin, and saving
//! what is on now as one.

use super::super::choose;
use super::super::{Cx, open_state, setting};
use super::{bring, folded, named, picked, unseen, written};
use crate::catalog::{say, tr};
use crate::link::Order;
use crate::plugins::{Ask, Save};
use crate::ui::tokens;
use crate::ui::widgets::{button, card, copy, divider, field, note, para, quiet_button, section, switch};
use egui::{Id, RichText, Ui};
use n333_plugin::names::FEATURES;
use std::path::PathBuf;

/// The features the app comes with: one that is off is not started.
pub(super) fn features(ui: &mut Ui, cx: &mut Cx<'_>) {
    let (lang, t) = (cx.lang, cx.t);
    let plan = std::sync::Arc::clone(&cx.snap.plugins.plan);
    section(ui, &t, tr(lang, "plugins.features"));
    para(ui, &t, tr(lang, "plugins.features.about"));
    ui.add_space(6.0);
    if !folded(ui, cx, Id::unique("plugin-features"), tr(lang, "plugins.features.see"), tr(lang, "plugins.features.hide")) {
        return;
    }
    ui.add_space(8.0);
    // One whose module the app does not carry is not there to begin with.
    let there = |m: Option<&str>| m.is_none_or(|m| cx.snap.installed.iter().any(|(n, _)| n == m));
    let shown: Vec<_> = FEATURES.iter().filter(|f| there(f.module)).collect();
    card(ui, &t, |ui| {
        for (i, f) in shown.into_iter().enumerate() {
            if i > 0 {
                divider(ui, &t);
            }
            let (on, name) = (plan.has(f.name), named(cx, "feature", f.name));
            // Taken away by a plugin: said, and still its user's to have back.
            let about = match plan.away.get(f.name).filter(|by| !by.is_empty()).and_then(|by| cx.snap.plugins.whose(by, lang.code())) {
                Some(who) => say(lang, "plugins.feature.by", &[&who]),
                None => tr(lang, &format!("plugins.feature.{}.about", f.name)).to_string(),
            };
            if setting(ui, cx, name, &about, |ui| switch(ui, &t, Id::unique(("feature", f.name)), on, true, name).clicked()) {
                cx.orders.push(Order::Plugin(Ask::Feature(f.name.into(), !on)));
            }
        }
    });
}

/// Making a plugin, and saving what is on as one.
pub(super) fn make(ui: &mut Ui, cx: &mut Cx<'_>) {
    let (lang, t) = (cx.lang, cx.t);
    let (sample, folder, save) = (Id::unique("plugin-sample"), Id::unique("plugin-folder"), Id::unique("plugin-save"));
    let (mut to, mut from) = (picked(ui, sample), picked(ui, folder));
    section(ui, &t, tr(lang, "plugins.make.title"));
    card(ui, &t, |ui| {
        let press = tr(lang, "plugins.make");
        if setting(ui, cx, press, tr(lang, "plugins.make.about"), |ui| button(ui, &t, tr(lang, "plugins.make.go"), false, true).clicked()) {
            choose::ask(ui, sample, press, false);
        }
        to = to.take().or_else(|| written(ui, cx, sample, "share.path"));
        divider(ui, &t);
        if setting(ui, cx, tr(lang, "plugins.folder"), tr(lang, "plugins.folder.about"), |ui| button(ui, &t, tr(lang, "share.choose"), false, true).clicked()) {
            choose::ask(ui, folder, tr(lang, "plugins.folder"), false);
        }
        from = from.take().or_else(|| written(ui, cx, folder, "share.path"));
        divider(ui, &t);
        let any = cx.snap.plugins.plan.plugins.iter().any(|p| p.entry.on) || !cx.snap.plugins.plan.own_away.is_empty() || !cx.snap.plugins.plan.kept.is_empty();
        let open = open_state(ui, save);
        if setting(ui, cx, tr(lang, "plugins.save"), tr(lang, "plugins.save.about"), |ui| {
            let word = if open { "plugins.cancel" } else { "plugins.save.go" };
            button(ui, &t, tr(lang, word), false, any || open).clicked()
        }) {
            ui.data_mut(|d| d.insert_temp(save, !open));
        }
        if open {
            saving(ui, cx, save);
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
fn came(ui: &mut Ui, cx: &mut Cx<'_>) {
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
