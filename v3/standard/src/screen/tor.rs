//! The Tor warning. Choosing Tor where the machine's time zone belongs to a
//! country that blocks Tor opens it first: under the Tor module's row when its
//! switch goes on, and under the Tor choice of the first run. 333 welcomes Tor,
//! that country may not. Three ways on: a bridge, Tor as it is, or what the
//! warning means and how the country was guessed. The switch pressed again, or
//! the direct choice, closes it.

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

/// Whether choosing Tor here shows the warning first.
#[must_use]
pub(super) fn warned(cx: &Cx<'_>) -> bool {
    place(cx).is_some()
}

/// The key of the first run's panel (a module's panel is keyed by its name).
const FIRST: &str = "first run";

/// What the user chose in a panel.
pub(super) enum Go {
    /// Tor as it is.
    On,
    /// Tor with these bridge lines.
    Bridges(Vec<String>),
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
    match drawn(ui, cx, name, "tor.bridge.save") {
        Some(Go::On) => cx.orders.push(Order::Switch(name.to_string(), true)),
        Some(Go::Bridges(lines)) => cx.orders.push(Order::Bridges(name.to_string(), lines)),
        None => {}
    }
}

/// The first run's panel under its Tor choice, open while Tor is chosen in a
/// listed country; what the user chose, when they did.
pub(super) fn first(ui: &mut Ui, cx: &Cx<'_>) -> Option<Go> {
    place(cx)?;
    if ui.data(|d| d.get_temp::<Option<Panel>>(panel_id(FIRST))).flatten().is_none() {
        ui.data_mut(|d| d.insert_temp(panel_id(FIRST), Some(Panel::Warning)));
    }
    drawn(ui, cx, FIRST, "first.bridge.save")
}

/// Closes the first run's panel (the direct choice was picked).
pub(super) fn close_first(ui: &Ui) {
    ui.data_mut(|d| d.insert_temp(panel_id(FIRST), None::<Panel>));
}

/// Draws the panel `key` while it is open, with `save` (a catalogue key) on the
/// bridge page's button; what the user chose, which closes it.
fn drawn(ui: &mut Ui, cx: &Cx<'_>, key: &str, save: &str) -> Option<Go> {
    let shown = ui.data(|d| d.get_temp::<Option<Panel>>(panel_id(key))).flatten()?;
    let l = place(cx)?;
    let t = cx.t;
    let next = crate::ui::widgets::banner(ui, &t, |ui| match shown {
        Panel::Warning | Panel::More => warning(ui, cx, l, shown == Panel::More),
        Panel::Bridge => bridge(ui, cx, key, l, save),
    });
    let (next, go) = match next {
        Step::Stay => (Some(shown), None),
        Step::To(p) => (Some(p), None),
        Step::On => (None, Some(Go::On)),
        Step::Bridges(lines) => (None, Some(Go::Bridges(lines))),
    };
    ui.data_mut(|d| d.insert_temp(panel_id(key), next));
    ui.add_space(tokens::GAP);
    go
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
    // The banner's title is the strong text colour; the icon carries the tone.
    widgets::note(ui, RichText::new(tr(lang, "tor.warn.title")).family(crate::ui::fonts::strong()).size(tokens::TEXT).color(t.ink));
    ui.add_space(4.0);
    para(ui, &t, &say(lang, "tor.warn.body", &[country]));
    // What it means opens under the words, as a link: a third button beside the
    // two choices fell alone onto a line of its own.
    if !more {
        ui.add_space(6.0);
        if ui
            .add(egui::Label::new(RichText::new(tr(lang, "tor.warn.more")).size(tokens::META).color(t.seal_ink).underline()).sense(egui::Sense::click()))
            .on_hover_cursor(egui::CursorIcon::PointingHand)
            .clicked()
        {
            return Step::To(Panel::More);
        }
    }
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
                ui.hyperlink_to(RichText::new(tr(lang, key)).size(tokens::META).color(t.seal_ink).underline(), url).on_hover_text(url);
            }
        });
        ui.add_space(tokens::GAP);
        ui.add(egui::Label::new(RichText::new(say(lang, "tor.more.mail", &[MAIL])).size(tokens::META).color(t.dim)).wrap().selectable(true));
    }
    ui.add_space(tokens::GAP * 1.5);
    let mut step = Step::Stay;
    // The choices under the words at the row's end, the main one last, as the
    // shared banner stacks them in a narrow place.
    ui.allocate_ui_with_layout(egui::vec2(ui.available_width(), tokens::CONTROL), egui::Layout::right_to_left(egui::Align::Center), |ui| {
        ui.spacing_mut().item_spacing = egui::vec2(tokens::GAP, tokens::GAP);
        if button(ui, &t, tr(lang, "tor.warn.bridge"), true, true).clicked() {
            step = Step::To(Panel::Bridge);
        }
        if button(ui, &t, tr(lang, "tor.warn.anyway"), false, true).clicked() {
            step = Step::On;
        }
    });
    step
}

/// Bridge lines to paste, then `save` (Save and turn on, Save and enter).
fn bridge(ui: &mut Ui, cx: &Cx<'_>, name: &str, l: &Listed, save: &str) -> Step {
    let (lang, t) = (cx.lang, cx.t);
    let mut text: String = ui.data(|d| d.get_temp(text_id(name))).unwrap_or_default();
    widgets::line(ui, RichText::new(tr(lang, "tor.bridge.title")).size(tokens::TEXT).color(t.ink).strong());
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
        if button(ui, &t, tr(lang, save), true, !lines.is_empty()).clicked() {
            step = Step::Bridges(lines.clone());
        }
        if button(ui, &t, tr(lang, "tor.warn.back"), false, true).clicked() {
            step = Step::To(Panel::Warning);
        }
    });
    step
}
