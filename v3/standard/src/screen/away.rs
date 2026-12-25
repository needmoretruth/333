//! The names put away on this computer ([`crate::away`]): the way back to the name and
//! the connection from before a plugin, the names under one's own with a button each,
//! and which name to go on under on Tor.

use super::home::short;
use super::{Cx, open_state};
use crate::away::{Away, Back, Went};
use crate::catalog::{count, say, tr};
use crate::clock;
use crate::link::{Order, away::Ask};
use crate::plugins::{Doing, Name};
use crate::ui::fonts::strong;
use crate::ui::tokens;
use crate::ui::widgets::{self, ask, button, choices, divider, note, option, panel, para, quiet_button};
use egui::{FontFamily, Id, Label, RichText, Ui};
use n333_modkit::Way;
use n333_plugin::names::CONNECTION;

/// Whether the node is not off Tor, nor on its way there or from there.
fn on_tor(cx: &Cx<'_>) -> bool {
    matches!(cx.snap.way.as_ref().map(|w| &w.way), Some(Way::Tor(_) | Way::Held(_)))
}

/// Once the plugin that took the node to Tor is off or gone: that Tor stays, and the
/// one button back to the name and the connection from before.
pub(super) fn back(ui: &mut Ui, cx: &mut Cx<'_>) -> Option<egui::Pos2> {
    let names = cx.snap.names.clone();
    let way = names.back()?;
    if matches!(cx.snap.plugins.doing, Some(Doing::Name)) || !on_tor(cx) || cx.snap.plugins.plan.wants.iter().any(|w| w.name == CONNECTION && w.value == "tor")
    {
        return None;
    }
    let (lang, t) = (cx.lang, cx.t);
    let (body, go) = match way {
        Back::Same => (tr(lang, "names.back.same").to_string(), "names.back.same.go"),
        Back::To(a) => (say(lang, "names.back.to", &[&a.ids.first().map(|i| short(i)).unwrap_or_default()]), "names.back.to.go"),
    };
    ui.add_space(t.look.gap_card);
    let top = ui.cursor().min;
    let pressed = panel(ui, &t, |ui| {
        ui.add(Label::new(RichText::new(tr(lang, "names.back.title")).family(strong()).size(t.look.section).color(t.ink)).wrap().selectable(false));
        ui.add_space(8.0);
        note(ui, RichText::new(body).size(t.look.text).line_height(Some(25.0)).color(t.ink));
        ui.add_space(16.0);
        choices(ui, &t, Some(tr(lang, go)), tr(lang, "names.back.stay"))
    });
    if let Some(yes) = pressed {
        cx.orders.push(Order::Name(if yes { Ask::Back } else { Ask::Stay }));
    }
    Some(top)
}

/// Before the node of a name that others saw only on Tor connects directly: the name
/// that did so already is one press away. Whether that was pressed, when there is one.
pub(super) fn before_direct(ui: &mut Ui, cx: &mut Cx<'_>) -> Option<bool> {
    let a = cx.snap.names.away.iter().find(|a| a.went == Went::Direct).filter(|_| on_tor(cx)).cloned()?;
    let (lang, t) = (cx.lang, cx.t);
    para(ui, &t, &say(lang, "names.direct", &[&a.ids.first().map(|i| short(i)).unwrap_or_default()]));
    ui.add_space(12.0);
    let pressed = button(ui, &t, tr(lang, "names.direct.go"), true, true).clicked();
    if pressed {
        cx.orders.push(Order::Name(Ask::Take(a.dir)));
    }
    ui.add_space(tokens::GAP);
    Some(pressed)
}

/// The names put away, the last rows of the name's card.
pub(super) fn rows(ui: &mut Ui, cx: &mut Cx<'_>) {
    let names = cx.snap.names.clone();
    if names.away.is_empty() {
        return;
    }
    let (lang, t, open) = (cx.lang, cx.t, Id::unique("names-away"));
    let is = open_state(ui, open);
    divider(ui, &t);
    let title = say(lang, "names.away", &[&count(lang, names.away.len() as u64)]);
    let toggled = widgets::row(
        ui,
        t.look.row,
        |ui| drop(widgets::line(ui, RichText::new(title).size(t.look.text).color(t.ink))),
        |ui| quiet_button(ui, &t, tr(lang, if is { "names.away.hide" } else { "names.away.see" })).clicked(),
    );
    if toggled {
        ui.data_mut(|d| d.insert_temp(open, !is));
    }
    if is {
        for a in &names.away {
            one(ui, cx, a);
        }
        ui.add_space(10.0);
    }
}

fn one(ui: &mut Ui, cx: &mut Cx<'_>, a: &Away) {
    let (lang, t, sure) = (cx.lang, cx.t, Id::unique(("name-take", &a.dir)));
    let id = a.ids.first().cloned().unwrap_or_default();
    let went = tr(
        lang,
        match a.went {
            Went::Direct => "names.went.direct",
            Went::Tor => "names.went.tor",
            Went::Vpn => "names.went.vpn",
        },
    );
    let about = say(lang, "names.away.about", &[went, &count(lang, a.prayers as u64), &clock::date(lang, a.since, n333_run_std::unix_now())]);
    ui.add_space(8.0);
    let idle = cx.snap.plugins.doing.is_none();
    let press = tr(lang, "names.take");
    let words = |ui: &mut Ui| {
        note(ui, RichText::new(short(&id)).family(FontFamily::Monospace).size(t.look.label).color(t.ink));
        ui.add_space(3.0);
        para(ui, &t, &about);
    };
    if super::plugins::beside(ui, words, widgets::button_width(ui, &t, press), |ui| button(ui, &t, press, false, idle).clicked()) {
        ui.data_mut(|d| d.insert_temp(sure, true));
    }
    ui.add_space(8.0);
    if ui.data(|d| d.get_temp(sure)).unwrap_or(false) {
        let to = match a.went {
            Went::Tor if on_tor(cx) => "names.take.stays",
            Went::Tor => "names.take.tor",
            Went::Direct if !on_tor(cx) => "names.take.stays",
            Went::Direct => "names.take.direct",
            Went::Vpn => "names.take.vpn",
        };
        let title = tr(lang, "names.take.title");
        if let Some(yes) = ask(ui, &t, sure, title, tr(lang, to), press, tr(lang, "plugins.cancel")) {
            ui.data_mut(|d| d.insert_temp(sure, false));
            if yes {
                cx.orders.push(Order::Name(Ask::Take(a.dir.clone())));
            }
        }
    }
}

/// The name to go on under on Tor until its user chooses: the one that was there
/// before, or a new one, since the one of now was seen with this address.
pub(super) fn start(cx: &Cx<'_>) -> Name {
    cx.snap.names.on_tor().map_or(Name::New, |a| Name::Kept(a.dir.clone()))
}

/// Asks which name to go on under on Tor.
pub(super) fn choose(ui: &mut Ui, cx: &Cx<'_>, name: &mut Name) {
    let (lang, t) = (cx.lang, cx.t);
    para(ui, &t, tr(lang, "plugins.name.why"));
    ui.add_space(12.0);
    let mut all: Vec<(Name, &str, String)> = Vec::new();
    let before = cx.snap.names.on_tor();
    if let Some(a) = before {
        let id = a.ids.first().map(|i| short(i)).unwrap_or_default();
        all.push((Name::Kept(a.dir.clone()), "plugins.name.before", say(lang, "plugins.name.before.about", &[&id])));
    }
    let new = if before.is_some() { "plugins.name.another" } else { "plugins.name.new" };
    all.push((Name::New, new, tr(lang, "plugins.name.new.about").to_string()));
    all.push((Name::Keep, "plugins.name.keep", tr(lang, "plugins.name.keep.about").to_string()));
    for (i, (what, key, about)) in all.into_iter().enumerate() {
        ui.add_space(if i > 0 { 8.0 } else { 0.0 });
        if option(ui, &t, tr(lang, key), &about, *name == what).clicked() {
            *name = what;
        }
    }
}
