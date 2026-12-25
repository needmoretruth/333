//! What the app comes with and can do without: each with a button that takes it out or
//! puts it back. Whether one runs is switched where it is used; one that was taken out is
//! not in the window at all.

use super::super::Cx;
use super::named;
use crate::catalog::{say, tr};
use crate::link::Order;
use crate::plugins::Ask;
use crate::ui::widgets::{Item, button, card, divider, para};
use egui::Ui;
use n333_plugin::names::FEATURES;

/// The page.
pub(in crate::screen) fn show(ui: &mut Ui, cx: &mut Cx<'_>) {
    let (lang, t) = (cx.lang, cx.t);
    let plan = std::sync::Arc::clone(&cx.snap.plugins.plan);
    para(ui, &t, tr(lang, "plugins.features.about"));
    ui.add_space(t.look.gap_card);
    // One whose module the app does not carry is not there to begin with, and one that a
    // plugin puts in comes and goes with it.
    let there = |m: Option<&str>| m.is_none_or(|m| cx.snap.installed.iter().any(|(n, _)| n == m));
    let shown: Vec<_> = FEATURES.iter().filter(|f| there(f.module) && (!f.apart || plan.has(f.name))).collect();
    card(ui, &t, |ui| {
        for (i, f) in shown.into_iter().enumerate() {
            if i > 0 {
                divider(ui, &t);
            }
            let is = plan.has(f.name);
            let about = match plan.away.get(f.name).filter(|_| !is).map(|by| cx.snap.plugins.whose(by, lang.code()).filter(|_| !by.is_empty())) {
                Some(Some(who)) => say(lang, "plugins.feature.by", &[&who]),
                Some(None) => tr(lang, "plugins.feature.gone").to_string(),
                None => tr(lang, &format!("plugins.feature.{}.about", f.name)).to_string(),
            };
            let go = tr(lang, if is { "plugins.feature.out" } else { "plugins.feature.in" });
            if Item::new(named(cx, "feature", f.name)).about(&about).with(ui, &t, |ui| button(ui, &t, go, false, true).clicked()) {
                cx.orders.push(Order::Plugin(Ask::Feature(f.name.into(), !is)));
            }
        }
    });
}
