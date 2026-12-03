//! The Tor warning. Switching a Tor module on where the machine's time zone
//! belongs to a country that blocks Tor opens it under the module's row first:
//! 333 welcomes Tor, that country may not. Three ways on: a bridge, Tor as it is,
//! or what the warning means and how the country was guessed. The switch
//! pressed again closes it.

use super::Cx;
use crate::catalog::{say, tr};
use crate::country::{self, Listed, MAIL, OONI_SOURCE, READ, TOR_SOURCE};
use crate::link::Order;
use crate::ui::tokens;
use crate::ui::widgets::{self, button, field, para};
use egui::{Id, RichText, Ui};

/// What the panel under a Tor module's row shows.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Panel {
    Warning,
    More,
    Bridge,
}

fn panel_id(name: &str) -> Id {
    Id::unique(("tor-panel", name))
}

fn text_id(name: &str) -> Id {
    Id::unique(("tor-bridges", name))
}

/// Whether module `name` carries the node's connections through Tor.
#[must_use]
pub(super) fn is_tor(name: &str) -> bool {
    n333_modkit::TRANSPORTS.contains(&name)
}

/// The listed country the machine appears to be in.
fn place(cx: &Cx<'_>) -> Option<&'static Listed> {
    cx.guess.and_then(|g| g.code).and_then(country::listed)
}

/// What switching `name` on does: the warning first where the country is
/// listed (`true`), otherwise nothing here and the switch goes on.
pub(super) fn holds(ui: &Ui, cx: &Cx<'_>, name: &str) -> bool {
    if !is_tor(name) || place(cx).is_none() {
        return false;
    }
    // The switch pressed again while the warning is open closes it.
    if ui.data(|d| d.get_temp::<Option<Panel>>(panel_id(name))).flatten().is_some() {
        ui.data_mut(|d| d.insert_temp(panel_id(name), None::<Panel>));
        return true;
    }
    let lines: Vec<String> = bridges_set(cx, name);
    ui.data_mut(|d| {
        d.insert_temp(panel_id(name), Some(Panel::Warning));
        d.insert_temp(text_id(name), lines.join("\n"));
    });
    true
}

/// The bridge lines the module has now.
fn bridges_set(cx: &Cx<'_>, name: &str) -> Vec<String> {
    let key = format!("mod.{name}.bridge");
    cx.snap.settings.modules.iter().filter(|(k, _)| *k == key).map(|(_, v)| v.clone()).collect()
}

/// The panel under module `name`'s row, while it is open.
pub(super) fn panel(ui: &mut Ui, cx: &mut Cx<'_>, name: &str) {
    let Some(shown) = ui.data(|d| d.get_temp::<Option<Panel>>(panel_id(name))).flatten() else {
        return;
    };
    let Some(l) = place(cx) else {
        return;
    };
    let t = cx.t;
    let frame = egui::Frame::new().stroke(egui::Stroke::new(1.0, t.warn)).corner_radius(tokens::RADIUS_CONTROL).inner_margin(12);
    let next = frame
        .show(ui, |ui| match shown {
            Panel::Warning | Panel::More => warning(ui, cx, l, shown == Panel::More),
            Panel::Bridge => bridge(ui, cx, name, l),
        })
        .inner;
    let next = match next {
        Step::Stay => Some(shown),
        Step::To(p) => Some(p),
        Step::On => {
            cx.orders.push(Order::Switch(name.to_string(), true));
            None
        }
        Step::Bridges(lines) => {
            cx.orders.push(Order::Bridges(name.to_string(), lines));
            None
        }
    };
    ui.data_mut(|d| d.insert_temp(panel_id(name), next));
    ui.add_space(tokens::GAP);
}

enum Step {
    Stay,
    To(Panel),
    On,
    Bridges(Vec<String>),
}

/// The warning, and under it what it means when `more`.
fn warning(ui: &mut Ui, cx: &Cx<'_>, l: &Listed, more: bool) -> Step {
    let (lang, t) = (cx.lang, cx.t);
    let country = tr(lang, &format!("country.{}", l.code));
    widgets::line(ui, RichText::new(tr(lang, "tor.warn.title")).size(tokens::TEXT).color(t.warn).strong());
    ui.add_space(4.0);
    para(ui, &t, &say(lang, "tor.warn.body", &[country]));
    if more {
        let zone = cx.guess.map_or("", |g| g.zone.as_str());
        let lines = [
            tr(lang, "tor.more.what").to_string(),
            say(lang, "tor.more.where", &[country]),
            say(lang, "tor.more.how", &[zone]),
            say(lang, "tor.more.bridges", &[&l.bridges.join(", ")]),
            say(lang, "tor.more.list", &[READ]),
        ];
        for text in lines {
            ui.add_space(tokens::GAP);
            // Selectable, so the address and the sources can be copied.
            ui.add(egui::Label::new(RichText::new(text).size(tokens::META).color(t.dim)).wrap().selectable(true));
        }
        ui.add_space(tokens::GAP);
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing.x = tokens::GAP * 2.0;
            for (key, url) in [("tor.link.tor", TOR_SOURCE), ("tor.link.ooni", OONI_SOURCE)] {
                ui.hyperlink_to(RichText::new(tr(lang, key)).size(tokens::META).color(t.link).underline(), url).on_hover_text(url);
            }
        });
        ui.add_space(tokens::GAP);
        ui.add(egui::Label::new(RichText::new(say(lang, "tor.more.mail", &[MAIL])).size(tokens::META).color(t.dim)).wrap().selectable(true));
    }
    ui.add_space(tokens::GAP);
    let mut step = Step::Stay;
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing = egui::vec2(tokens::GAP, tokens::GAP);
        if button(ui, &t, tr(lang, "tor.warn.bridge"), true, true).clicked() {
            step = Step::To(Panel::Bridge);
        }
        if button(ui, &t, tr(lang, "tor.warn.anyway"), false, true).clicked() {
            step = Step::On;
        }
        if !more && button(ui, &t, tr(lang, "tor.warn.more"), false, true).clicked() {
            step = Step::To(Panel::More);
        }
    });
    step
}

/// Bridge lines to paste, then Save and turn on.
fn bridge(ui: &mut Ui, cx: &Cx<'_>, name: &str, l: &Listed) -> Step {
    let (lang, t) = (cx.lang, cx.t);
    let mut text: String = ui.data(|d| d.get_temp(text_id(name))).unwrap_or_default();
    widgets::line(ui, RichText::new(tr(lang, "tor.bridge.title")).size(tokens::TEXT).color(t.ink_strong).strong());
    ui.add_space(4.0);
    para(ui, &t, &say(lang, "tor.bridge.about", &[&l.bridges.join(", ")]));
    ui.add_space(tokens::GAP);
    field(ui, &t, &mut text, tr(lang, "tor.bridge.hint"), ui.available_width(), 4);
    ui.data_mut(|d| d.insert_temp(text_id(name), text.clone()));
    let lines: Vec<String> = text.lines().map(str::trim).filter(|s| !s.is_empty()).map(str::to_string).collect();
    ui.add_space(tokens::GAP);
    let mut step = Step::Stay;
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing = egui::vec2(tokens::GAP, tokens::GAP);
        if button(ui, &t, tr(lang, "tor.bridge.save"), true, !lines.is_empty()).clicked() {
            step = Step::Bridges(lines.clone());
        }
        if button(ui, &t, tr(lang, "tor.warn.back"), false, true).clicked() {
            step = Step::To(Panel::Warning);
        }
    });
    step
}
