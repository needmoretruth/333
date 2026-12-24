//! Tor's bridges, and the Tor warning. Choosing Tor where the machine's time zone
//! belongs to a country that blocks Tor opens the warning first: under the Tor
//! choice ([`super::way`]), and under the row of the module that runs the system's
//! Tor. 333 welcomes Tor, that country may not. Three ways on: a bridge, Tor as it
//! is, or what the warning means and how the country was guessed. Elsewhere a
//! link under the choice opens the page for bridges.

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

/// What the user chose in a panel.
enum Go {
    /// Tor as it is.
    On,
    /// Tor with these bridge lines.
    Bridges(Vec<String>),
}

/// What shows under a Tor choice.
pub(super) enum Under {
    /// No panel: the button under the choices goes on.
    Closed,
    /// A panel with buttons of its own.
    Open,
    /// Tor chosen in that panel, with these bridge lines (none: as it is).
    Go(Vec<String>),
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

/// What shows under the Tor choice `key`: in a listed country the warning, else a
/// link that opens the page for bridges, with the lines a module has already.
pub(super) fn under(ui: &mut Ui, cx: &Cx<'_>, key: &str, save: &str) -> Under {
    let open = |ui: &Ui| ui.data(|d| d.get_temp::<Option<Panel>>(panel_id(key))).flatten().is_some();
    if !open(ui) {
        let fresh = if place(cx).is_some() {
            Some(Panel::Warning)
        } else {
            widgets::quiet_button(ui, &cx.t, tr(cx.lang, "tor.bridge.open")).clicked().then_some(Panel::Bridge)
        };
        let Some(p) = fresh else { return Under::Closed };
        let lines = n333_modkit::TRANSPORTS.iter().map(|n| bridges_set(cx, n)).find(|l| !l.is_empty()).unwrap_or_default();
        ui.data_mut(|d| {
            d.insert_temp(panel_id(key), Some(p));
            d.insert_temp(text_id(key), lines.join("\n"));
        });
    }
    match drawn(ui, cx, key, save) {
        Some(Go::On) => Under::Go(Vec::new()),
        Some(Go::Bridges(lines)) => Under::Go(lines),
        None if open(ui) => Under::Open,
        None => Under::Closed,
    }
}

/// Closes the panel under the choice `key`.
pub(super) fn close(ui: &Ui, key: &str) {
    ui.data_mut(|d| d.insert_temp(panel_id(key), None::<Panel>));
}

/// Draws the panel `key` while it is open, with `save` (a catalogue key) on the
/// bridge page's button; what the user chose, which closes it.
fn drawn(ui: &mut Ui, cx: &Cx<'_>, key: &str, save: &str) -> Option<Go> {
    let shown = ui.data(|d| d.get_temp::<Option<Panel>>(panel_id(key))).flatten()?;
    let t = cx.t;
    let next = match place(cx) {
        Some(l) => widgets::banner(ui, &t, |ui| match shown {
            Panel::Warning | Panel::More => warning(ui, cx, l, shown == Panel::More),
            Panel::Bridge => bridge(ui, cx, key, Some(l), save),
        }),
        None => bridge(ui, cx, key, None, save),
    };
    let (next, go) = match next {
        Step::Stay => (Some(shown), None),
        Step::To(p) => (Some(p).filter(|_| place(cx).is_some()), None),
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
        if widgets::word_link(ui, &t, tr(lang, "tor.warn.more")).clicked() {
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
        if widgets::word_link(ui, &t, tr(lang, "tor.more.manual")).clicked() {
            super::manual::open_key(ui.ctx(), lang, "way.tor");
        }
        ui.add_space(tokens::GAP);
        ui.add(egui::Label::new(RichText::new(say(lang, "tor.more.mail", &[MAIL])).size(tokens::META).color(t.dim)).wrap().selectable(true));
    }
    ui.add_space(tokens::GAP * 1.5);
    let mut step = Step::Stay;
    if let Some(main) = widgets::choices(ui, &t, Some(tr(lang, "tor.warn.bridge")), tr(lang, "tor.warn.anyway")) {
        step = if main { Step::To(Panel::Bridge) } else { Step::On };
    }
    step
}

/// Bridge lines to paste, then `save` (Save and turn on, Save and enter).
fn bridge(ui: &mut Ui, cx: &Cx<'_>, name: &str, l: Option<&Listed>, save: &str) -> Step {
    let (lang, t) = (cx.lang, cx.t);
    let mut text: String = ui.data(|d| d.get_temp(text_id(name))).unwrap_or_default();
    widgets::line(ui, RichText::new(tr(lang, "tor.bridge.title")).size(tokens::TEXT).color(t.ink).strong());
    ui.add_space(4.0);
    para(ui, &t, &l.map_or_else(|| tr(lang, "tor.bridge.anywhere").to_string(), |l| say(lang, "tor.bridge.about", &[&l.bridges.join(", ")])));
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
