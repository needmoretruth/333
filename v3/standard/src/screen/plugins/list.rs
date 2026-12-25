//! The modules of a plugin by their groups, those of a large one folded until somebody
//! wants to see them, each with its switch, and what goes with one that is off.

use super::super::{Cx, setting};
use super::{named, valued};
use crate::catalog::{Lang, count, say, tr};
use crate::ui::fonts::strong;
use crate::ui::widgets::{card, divider, line, note, row, switch, tag};
use egui::{Id, RichText, Sense, Ui, WidgetInfo};
use n333_plugin::manifest::{Allow, Kind, Module};
use n333_plugin::names::{self, Values};
use n333_plugin::store::{Off, Unit, is_native};
use std::collections::BTreeSet;

/// What a module is called: its name, or what it is where it has none.
pub(super) fn title(cx: &Cx<'_>, m: &Module) -> String {
    let own = m.name.get(cx.lang.code());
    if own.is_empty() { named(cx, "kind", m.what.word()).to_string() } else { own.to_string() }
}

/// What a module does, in its own words or by what it holds.
fn about(cx: &Cx<'_>, m: &Module) -> String {
    let own = m.about.get(cx.lang.code());
    if !own.is_empty() {
        return own.to_string();
    }
    match &m.what {
        Kind::Settings(set) => set.iter().map(|(k, v)| does(cx, k, v)).collect::<Vec<_>>().join(" "),
        Kind::Remove(f) | Kind::Keep(f) => f.iter().map(|f| named(cx, "feature", f)).collect::<Vec<_>>().join(", "),
        _ => String::new(),
    }
}

/// What a setting with this value is to its user, as a sentence.
pub(super) fn does(cx: &Cx<'_>, name: &str, value: &str) -> String {
    does_as(cx, name, value, &valued(cx, name, value))
}

/// The same, the value called `shown`.
fn does_as(cx: &Cx<'_>, name: &str, value: &str, shown: &str) -> String {
    match names::setting(name).map(|s| s.values) {
        Some(Values::Number(..) | Values::Words([])) => say(cx.lang, &format!("plugins.does.{name}"), &[shown]),
        _ => named(cx, "does", &format!("{name}.{value}")).to_string(),
    }
}

/// One thing a plugin does: what its user will notice, and what it is called.
#[derive(Clone, Default, PartialEq, Eq)]
pub(super) struct Said {
    pub what: String,
    pub name: String,
    /// The group its module is listed under.
    group: String,
}

/// How many things are told of one by one before those of a group are told of as one.
pub(super) const NAMED: usize = 12;

/// What the modules that are on come to: what they add, change and take away.
#[derive(Default)]
pub(super) struct Sum {
    pub adds: Vec<Said>,
    pub sets: Vec<Said>,
    pub takes: Vec<Said>,
    pub allows: BTreeSet<String>,
    pub unknown: Vec<Said>,
}

impl Sum {
    pub(super) fn of(cx: &Cx<'_>, units: &[Unit]) -> Self {
        let mut s = Self::default();
        for u in units {
            if matches!(u.off, Some(Off::Unknown)) {
                s.unknown.push(Said { what: title(cx, &u.module), ..Said::default() });
            }
            if u.off.is_some() {
                continue;
            }
            let name = title(cx, &u.module);
            let own = u.module.about.get(cx.lang.code()).to_string();
            let put = |to: &mut Vec<Said>, what: String, name: String| {
                if !to.iter().any(|s| s.what == what) {
                    to.push(Said { what, name, group: u.module.group.get(cx.lang.code()).into() });
                }
            };
            match &u.module.what {
                Kind::Settings(set) => set.iter().for_each(|(k, v)| {
                    let shown = called(units, k, v).unwrap_or_else(|| valued(cx, k, v));
                    put(&mut s.sets, does_as(cx, k, v, &shown), format!("{}: {shown}", named(cx, "setting", k)));
                }),
                Kind::Remove(f) => f.iter().for_each(|f| put(&mut s.takes, named(cx, "feature", f).to_string(), String::new())),
                Kind::Look(_) => put(&mut s.sets, named(cx, "does", "look").to_string(), own),
                Kind::Words { name: called, language, .. } => {
                    let known = Lang::ALL.iter().any(|l| l.code() == language);
                    let what = if known {
                        named(cx, "does", "words").to_string()
                    } else {
                        say(cx.lang, "plugins.adds.language", &[if called.is_empty() { language } else { called }])
                    };
                    put(if known { &mut s.sets } else { &mut s.adds }, what, String::new());
                }
                Kind::Program(p) => {
                    // One that only draws a page is told of by that page.
                    let beside = |o: &Unit| o.path.strip_suffix(&o.module.id) == u.path.strip_suffix(&u.module.id);
                    if !units.iter().any(|o| beside(o) && matches!(&o.module.what, Kind::Screen { program: Some(by), .. } if *by == u.module.id)) {
                        put(&mut s.adds, name, own);
                    }
                    if is_native(p) {
                        continue;
                    }
                    s.allows.extend(p.allow.iter().map(|a| allowed(cx, a)));
                    if p.folder > 0 {
                        s.allows.insert(say(cx.lang, "plugins.allow.folder", &[&count(cx.lang, u64::from(p.folder))]));
                    }
                }
                Kind::Screen { .. } | Kind::Manual(_) => put(&mut s.adds, name, own),
                Kind::Keep(_) | Kind::Plugin { .. } | Kind::Unknown(_) => {}
            }
        }
        grouped(cx, &mut s.adds);
        s
    }
}

/// What the plugin itself calls the language `value`, which the app does not have yet.
fn called(units: &[Unit], setting: &str, value: &str) -> Option<String> {
    let name = |u: &Unit| match &u.module.what {
        Kind::Words { name, language, .. } if language == value && !name.is_empty() => Some(name.clone()),
        _ => None,
    };
    units.iter().filter(|_| setting == "language").find_map(name)
}

/// Tells of the things of one group as one where there are too many to read.
fn grouped(cx: &Cx<'_>, all: &mut Vec<Said>) {
    if all.len() <= NAMED {
        return;
    }
    let mut out: Vec<Said> = Vec::new();
    for s in all.iter() {
        let of = all.iter().filter(|o| !s.group.is_empty() && o.group == s.group).count();
        if of < 3 {
            out.push(s.clone());
        } else if !out.iter().any(|o| o.group == s.group) {
            let name = say(cx.lang, "plugins.group.of", &[&count(cx.lang, of as u64)]);
            out.push(Said { what: s.group.clone(), name, group: s.group.clone() });
        }
    }
    *all = out;
}

/// What a program may use, as a sentence.
fn allowed(cx: &Cx<'_>, a: &Allow) -> String {
    let (key, about) = match a {
        Allow::Facts => ("facts", String::new()),
        Allow::Site(h) => ("site", h.clone()),
        Allow::AnySite => ("any", String::new()),
        Allow::Near(at) => ("near", at.clone()),
        Allow::Settings => ("settings", String::new()),
        Allow::Notice => ("notice", String::new()),
        Allow::Messages => ("messages", String::new()),
        Allow::Circuits => ("circuits", String::new()),
        Allow::Unknown(w) => ("unknown", w.clone()),
    };
    say(cx.lang, &format!("plugins.allow.{key}"), &[&about])
}

/// The modules `units` with their switches; the one switched and to what.
pub(super) fn show(ui: &mut Ui, cx: &Cx<'_>, salt: &str, units: &[Unit]) -> Option<(String, bool)> {
    let mut out = None;
    let mut groups: Vec<(String, Vec<&Unit>)> = Vec::new();
    for u in units {
        let own = u.module.group.get(cx.lang.code());
        // A plugin inside this one is a group of its own, with its switch first.
        let holder = u.path.split('/').next().and_then(|top| units.iter().find(|x| x.path == top && matches!(x.module.what, Kind::Plugin { .. })));
        let name = if let Some(h) = holder {
            title(cx, &h.module)
        } else if own.is_empty() {
            named(cx, "kind", u.module.what.word()).to_string()
        } else {
            own.to_string()
        };
        match groups.iter_mut().find(|g| g.0 == name) {
            Some(g) => g.1.push(u),
            None => groups.push((name, vec![u])),
        }
    }
    let t = cx.t;
    let alone = groups.len() == 1;
    card(ui, &t, |ui| {
        for (i, (name, held)) in groups.iter().enumerate() {
            if i > 0 {
                divider(ui, &t);
            }
            let id = Id::unique(("plugin-group", salt, name));
            if !(alone || group(ui, cx, (id, units.len() <= NAMED), name, held)) {
                continue;
            }
            for (n, u) in held.iter().enumerate() {
                if n > 0 || !alone {
                    divider(ui, &t);
                }
                if let Some(to) = one(ui, cx, salt, units, u) {
                    out = Some((u.path.clone(), to));
                }
            }
        }
    });
    out
}

/// The line that folds a group: its name, and how many of it are on. The groups of a
/// plugin of a `few` modules are open until somebody folds them.
fn group(ui: &mut Ui, cx: &Cx<'_>, (id, few): (Id, bool), name: &str, held: &[&Unit]) -> bool {
    let (lang, t) = (cx.lang, cx.t);
    let open = ui.data(|d| d.get_temp(id)).unwrap_or(few);
    let on = held.iter().filter(|u| u.off.is_none()).count();
    let from = ui.cursor().min;
    let wide = ui.available_width();
    row(
        ui,
        t.look.row,
        |ui| drop(line(ui, RichText::new(name).family(strong()).size(t.look.text).color(t.ink))),
        |ui| {
            let (rect, _) = ui.allocate_exact_size(egui::vec2(16.0, 16.0), Sense::hover());
            chevron(ui, rect, open, t.faint);
            let words = match on {
                0 => tr(lang, "plugins.of.none").to_string(),
                n if n == held.len() => tr(lang, "plugins.of.all").to_string(),
                n => say(lang, "plugins.of", &[&count(lang, n as u64), &count(lang, held.len() as u64)]),
            };
            line(ui, RichText::new(words).size(t.look.meta).color(t.dim));
        },
    );
    let rect = egui::Rect::from_min_max(from, egui::pos2(from.x + wide, ui.cursor().top()));
    let r = ui.interact(rect, id, Sense::click()).on_hover_cursor(egui::CursorIcon::PointingHand);
    r.widget_info(|| WidgetInfo::selected(egui::Role::Button, true, open, name));
    if r.has_focus() {
        t.look.small.line(ui.painter(), rect, egui::Stroke::new(2.0, t.ring), egui::StrokeKind::Inside);
    }
    if r.clicked() {
        ui.data_mut(|d| d.insert_temp(id, !open));
        ui.ctx().request_repaint();
    }
    open
}

/// A small arrow: down while what is under it shows, else to the right.
fn chevron(ui: &Ui, rect: egui::Rect, open: bool, ink: egui::Color32) {
    let c = rect.center();
    let p = if open { [(-4.5, -2.0), (0.0, 2.5), (4.5, -2.0)] } else { [(-2.0, -4.5), (2.5, 0.0), (-2.0, 4.5)] };
    ui.painter().add(egui::Shape::line(p.map(|(x, y)| c + egui::vec2(x, y)).to_vec(), egui::Stroke::new(1.6, ink)));
}

/// The row of one module; what its switch was pressed to.
fn one(ui: &mut Ui, cx: &Cx<'_>, salt: &str, all: &[Unit], u: &Unit) -> Option<bool> {
    let (lang, t) = (cx.lang, cx.t);
    let name = title(cx, &u.module);
    let known = !matches!(u.off, Some(Off::Unknown));
    let held = matches!(u.off, Some(Off::Around(_)));
    let clicked = setting(ui, cx, &name, &about(cx, &u.module), |ui| {
        let r = switch(ui, &t, Id::unique(("plugin-module", salt, &u.path)), u.chosen && known, known && !held, &name).clicked();
        if !known {
            tag(ui, &t, tr(lang, "plugins.unknown"), t.quiet);
        }
        r
    });
    // What a module needs is named as its own plugin names it.
    let near = |of: &str, id: &str| of.rsplit_once('/').map_or_else(|| id.to_string(), |(p, _)| format!("{p}/{id}"));
    let mut under = |text: String| {
        note(ui, RichText::new(text).size(t.look.meta).color(t.quiet));
        ui.add_space(10.0);
    };
    if let Some(Off::Needs(what)) = &u.off {
        let path = near(&u.path, what);
        let called = all.iter().find(|x| x.path == path).map_or_else(|| what.clone(), |x| title(cx, &x.module));
        under(say(lang, "plugins.needs", &[&called]));
    }
    // What stops with this one, said where it is switched off.
    let with: Vec<String> = all.iter().filter(|x| matches!(&x.off, Some(Off::Needs(w)) if near(&x.path, w) == u.path)).map(|x| title(cx, &x.module)).collect();
    if !with.is_empty() {
        under(say(lang, "plugins.with_it", &[&with.join(", ")]));
    }
    clicked.then_some(!u.chosen)
}
