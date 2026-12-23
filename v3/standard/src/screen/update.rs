//! A newer 333 Standard. [`card`] stands at the window's foot, on every page
//! alike, while there is a version to have, one on its way, or word of the last
//! change; [`show`] is the page behind the version's row on the main screen: when
//! it last looked, looking now, whether to be told, whether to have it done by
//! itself, and the way back to the version before.

use super::pages::{self, Page};
use super::share::{progress, size};
use super::{Cx, setting};
use crate::catalog::{ago, say, tr};
use crate::jobs::{Job, Step};
use crate::link::Order;
use crate::ui::fonts::strong;
use crate::ui::tokens;
use crate::ui::widgets::{self, button, copy, divider, para, section, switch, wait_bar, wait_run};
use crate::update::{Ask, GET, LOOK, MODULE, Stage, VERSION, news};
use egui::{CornerRadius, Frame, Id, Label, Margin, Panel, RichText, Sense, Stroke, Ui};
use n333_modkit::update::Here;

/// Where a person whose 333 was handed over as files gets an installer.
const DOWNLOADS: &str = "https://the333.dev/start";

fn asks(ask: Ask) -> Order {
    Order::Update(ask)
}

/// The job that asks for a newer version.
#[must_use]
pub fn look() -> Order {
    let words = [MODULE, "--lines", "look"].iter().map(|w| (*w).to_string()).collect();
    Order::Job(Job { kind: LOOK.into(), steps: vec![Step::Nano(words)], after: Vec::new(), env: Vec::new(), input: None, held: false })
}

/// The version to offer: found, newer than this one.
fn found(cx: &Cx<'_>) -> Option<String> {
    cx.snap.update.state.newer_than(VERSION).map(|f| f.version.clone())
}

/// What the card says, if there is anything to say.
#[derive(Clone, Debug, PartialEq, Eq)]
enum Says {
    /// A change is at this stage.
    Doing(Stage),
    /// It did not work: the code and what it is about.
    Failed(String, String),
    /// What the last change came to: the catalogue key and the version.
    After(&'static str, String),
    /// This version can be had.
    New(String),
}

fn says(cx: &Cx<'_>) -> Option<Says> {
    let u = &cx.snap.update;
    let split = |line: &str| {
        let rest = line.strip_prefix("trouble ").unwrap_or(line);
        let (code, about) = rest.split_once(' ').unwrap_or((rest, ""));
        (code.to_string(), about.to_string())
    };
    match &u.stage {
        Some(Stage::Failed(line)) => {
            let (code, about) = split(line);
            return Some(Says::Failed(code, about));
        }
        Some(s) => return Some(Says::Doing(s.clone())),
        None => {}
    }
    match u.after.as_deref().and_then(|a| a.split_once(' ')) {
        Some(("new", v)) if v == VERSION => return Some(Says::After("update.done", v.into())),
        Some(("gone-back", v)) if v == VERSION => return Some(Says::After("update.gone_back", v.into())),
        Some(("trouble", _)) => {
            let (code, about) = split(u.after.as_deref().unwrap_or_default());
            return Some(Says::Failed(code, about));
        }
        _ => {}
    }
    // Making a name first is not interrupted.
    let wanted = cx.snap.has_identity && u.here.is_some();
    found(cx).filter(|v| wanted && u.later.as_ref() != Some(v)).map(Says::New)
}

/// The card's place at the window's foot, while there is something to say.
pub fn panel(ui: &mut Ui, cx: &mut Cx<'_>) {
    if says(cx).is_none() {
        return;
    }
    let (surface, edge) = (cx.t.surface, cx.t.edge);
    let round = CornerRadius { nw: tokens::RADIUS_CARD, ne: tokens::RADIUS_CARD, sw: 0, se: 0 };
    // The line runs along the top and its corners alone: the window's own edge is
    // over the others.
    let frame = Frame::new()
        .fill(surface)
        .stroke(Stroke::new(1.0, edge))
        .corner_radius(round)
        .outer_margin(Margin { left: -1, right: -1, top: 0, bottom: -1 })
        .inner_margin(Margin { left: tokens::PAGE, right: tokens::PAGE, top: 20, bottom: 20 });
    let under = ui.painter().add(egui::Shape::Noop);
    let shown = Panel::bottom("update").frame(frame).show_separator_line(false).show(ui, |ui| card(ui, cx)).response.rect;
    // The page's own ground behind the round corners.
    ui.painter().set(under, egui::Shape::rect_filled(shown, 0.0, cx.t.ground));
}

fn title(ui: &mut Ui, cx: &Cx<'_>, text: &str) {
    ui.add(Label::new(RichText::new(text).family(strong()).size(tokens::SECTION).color(cx.t.ink)).wrap().selectable(false));
}

/// What a version made better, a line each.
fn better(ui: &mut Ui, cx: &Cx<'_>, version: &str) {
    for (n, l) in news(&cx.snap.update.state, version, cx.lang).iter().enumerate() {
        ui.add_space(if n == 0 { 10.0 } else { 6.0 });
        ui.horizontal_top(|ui| {
            ui.spacing_mut().item_spacing.x = 10.0;
            let (dot, _) = ui.allocate_exact_size(egui::vec2(6.0, tokens::LABEL * 1.35), Sense::hover());
            ui.painter().circle_filled(dot.center(), 3.0, cx.t.facets[2]);
            para(ui, &cx.t, l);
        });
    }
}

/// The card: what there is to say, and the one or two things to do about it.
fn card(ui: &mut Ui, cx: &mut Cx<'_>) {
    let Some(said) = says(cx) else { return };
    let (lang, t) = (cx.lang, cx.t);
    let width = ui.available_width().min(tokens::PAGE_WIDTH);
    let side = ((ui.available_width() - width) / 2.0).max(0.0);
    ui.horizontal(|ui| {
        ui.add_space(side);
        ui.vertical(|ui| {
            ui.set_width(width);
            ui.spacing_mut().item_spacing.y = 0.0;
            match said {
                Says::Doing(stage) => doing(ui, cx, &stage),
                Says::Failed(code, about) => failed(ui, cx, &code, &about),
                Says::After(key, version) => {
                    title(ui, cx, &say(lang, key, &[&version]));
                    if key == "update.done" {
                        better(ui, cx, &version);
                    }
                    ui.add_space(18.0);
                    if widgets::choices(ui, &t, None, tr(lang, "update.close")).is_some() {
                        cx.orders.push(Order::Read);
                    }
                }
                Says::New(version) => offer(ui, cx, &version),
            }
        });
    });
}

fn offer(ui: &mut Ui, cx: &mut Cx<'_>, version: &str) {
    let (lang, t) = (cx.lang, cx.t);
    title(ui, cx, &say(lang, "update.new", &[version]));
    better(ui, cx, version);
    let (how, press) = match cx.snap.update.here {
        Some(Here::System) => ("update.system", None),
        Some(Here::Handed) => ("update.handed", Some("update.download")),
        Some(Here::Move) => ("update.move", None),
        _ => ("", Some("update.now")),
    };
    if !how.is_empty() {
        ui.add_space(8.0);
        para(ui, &t, tr(lang, how));
    }
    ui.add_space(18.0);
    match widgets::choices(ui, &t, press.map(|k| tr(lang, k)), tr(lang, if press.is_some() { "update.later" } else { "update.close" })) {
        Some(true) if press == Some("update.download") => ui.ctx().open_url(egui::OpenUrl::new_tab(DOWNLOADS)),
        Some(true) => cx.orders.push(asks(Ask::Update)),
        Some(false) => cx.orders.push(asks(Ask::Later(version.into()))),
        None => {}
    }
}

#[allow(clippy::cast_precision_loss, reason = "a share for drawing")]
fn doing(ui: &mut Ui, cx: &Cx<'_>, stage: &Stage) {
    let (lang, t) = (cx.lang, cx.t);
    let (key, at) = match stage {
        Stage::Get => ("update.getting", progress(cx, GET)),
        Stage::Install => ("update.installing", None),
        Stage::Back => ("update.going_back", None),
        Stage::Allow => ("update.allowing", None),
        _ => ("update.opening", None),
    };
    title(ui, cx, tr(lang, key));
    ui.add_space(12.0);
    match at {
        Some((done, total)) if total > 0 => {
            wait_bar(ui, &t, done as f32 / total as f32);
            ui.add_space(10.0);
            para(ui, &t, &say(lang, "update.at", &[&size(done), &size(total)]));
        }
        _ => {
            wait_run(ui, &t);
            ui.add_space(10.0);
            let asks = matches!(stage, Stage::Install | Stage::Back | Stage::Allow);
            para(ui, &t, tr(lang, if asks { "update.password" } else { "update.stays" }));
        }
    }
    ui.ctx().request_repaint_after(std::time::Duration::from_millis(100));
}

/// The key of the sentence for the trouble `code`.
fn bad(code: &str) -> String {
    let code = match code {
        // To the person reading, one thing: what came is not 333's.
        "unsigned" | "changed" | "replayed" | "older" | "no-installer" => "not-ours",
        c => c,
    };
    let key = format!("update.bad.{code}");
    if tr(crate::catalog::Lang::En, &key) == key { "update.bad.other".into() } else { key }
}

fn failed(ui: &mut Ui, cx: &mut Cx<'_>, code: &str, about: &str) {
    let (lang, t) = (cx.lang, cx.t);
    title(ui, cx, tr(lang, if code == "not-opened" { "update.bad.opened" } else { "update.bad" }));
    ui.add_space(6.0);
    para(ui, &t, &say(lang, &bad(code), &[about]));
    if code == "no-agent" {
        ui.add_space(8.0);
        ui.add(Label::new(RichText::new(about).monospace().size(tokens::META).color(t.ink)).wrap());
        ui.add_space(6.0);
        copy(ui, &t, about, (tr(lang, "update.copy"), tr(lang, "update.copied")));
    }
    ui.add_space(18.0);
    let (press, ask) = match code {
        "not-opened" => (Some("update.back.press"), Ask::Back),
        // Tried as an update nobody watched, or not possible here: nothing to press.
        "unfit" | "manager" if found(cx).is_none() => (None, Ask::Update),
        _ => (found(cx).map(|_| "update.again"), Ask::Update),
    };
    match widgets::choices(ui, &t, press.map(|k| tr(lang, k)), tr(lang, "update.close")) {
        Some(true) => {
            cx.orders.push(Order::Read);
            cx.orders.push(asks(ask));
        }
        Some(false) => cx.orders.push(Order::Read),
        None => {}
    }
}

/// Whether a look is under way.
fn looking(cx: &Cx<'_>) -> bool {
    cx.snap.jobs.iter().any(|j| j.kind == LOOK && j.running)
}

/// What is known of a newer version, in a line.
fn standing(cx: &Cx<'_>) -> String {
    let (lang, s) = (cx.lang, &cx.snap.update.state);
    if looking(cx) {
        return tr(lang, "update.looking").into();
    }
    if let Some(v) = found(cx) {
        return say(lang, "update.new", &[&v]);
    }
    if s.checked == 0 {
        return if s.trouble.is_some() { unanswered(cx) } else { tr(lang, "update.never").into() };
    }
    let since = std::time::UNIX_EPOCH.elapsed().map_or(0, |d| d.as_secs()).saturating_sub(s.checked);
    let when = if since < 60 { tr(lang, "update.checked.now").to_string() } else { say(lang, "update.checked", &[&ago(lang, since)]) };
    if s.trouble.is_some() { format!("{when}\n{}", unanswered(cx)) } else { format!("{} {when}", tr(lang, "update.newest")) }
}

/// Why the last look got no answer.
fn unanswered(cx: &Cx<'_>) -> String {
    let (code, about) = cx.snap.update.state.trouble.clone().unwrap_or_default();
    say(cx.lang, &bad(&code), &[&about])
}

/// The main screen's row that leads to the page.
pub(super) fn door(ui: &mut Ui, cx: &mut Cx<'_>) {
    if cx.snap.update.here.is_none() {
        return;
    }
    let (lang, t) = (cx.lang, cx.t);
    ui.add_space(tokens::GAP_CARD);
    let about = standing(cx);
    let name = say(lang, "update.version", &[VERSION]);
    let pressed = widgets::card(ui, &t, |ui| setting(ui, cx, &name, &about, |ui| button(ui, &t, tr(lang, "update.open"), false, true).clicked()));
    if pressed {
        pages::open(ui, Page::Update);
    }
}

/// The page.
pub(super) fn show(ui: &mut Ui, cx: &mut Cx<'_>) {
    let (lang, t) = (cx.lang, cx.t);
    ui.add(Label::new(RichText::new(say(lang, "update.version", &[VERSION])).family(strong()).size(tokens::HERO).color(t.ink)).selectable(false));
    ui.add_space(8.0);
    para(ui, &t, &standing(cx));
    ui.add_space(16.0);
    let busy = cx.snap.update.busy();
    let offered = found(cx).filter(|_| matches!(cx.snap.update.here, Some(Here::Kind(_))));
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = tokens::GAP;
        if offered.is_some() && button(ui, &t, tr(lang, "update.now"), true, !busy).clicked() {
            cx.orders.push(asks(Ask::Update));
        }
        if button(ui, &t, tr(lang, "update.look"), false, !busy && !looking(cx)).clicked() {
            cx.orders.push(look());
        }
    });
    section(ui, &t, tr(lang, "update.section"));
    let on = !cx.snap.off.iter().any(|n| n == MODULE);
    let on = cx.snap.pending.iter().find(|(n, _)| n == MODULE).map_or(on, |(_, o)| *o);
    let by_itself = matches!(cx.snap.update.here, Some(Here::Kind(_)));
    widgets::card(ui, &t, |ui| {
        let name = tr(lang, "update.tell");
        if setting(ui, cx, name, tr(lang, "update.tell.about"), |ui| switch(ui, &t, Id::unique("update-tell"), on, true, name).clicked()) {
            cx.orders.push(Order::Switch(MODULE.into(), !on));
        }
        // What needs no asking still needs the look the first switch stands for.
        if on && by_itself {
            divider(ui, &t);
            let (name, auto) = (tr(lang, "update.auto"), cx.snap.update.auto);
            if setting(ui, cx, name, tr(lang, "update.auto.about"), |ui| switch(ui, &t, Id::unique("update-auto"), auto, !busy, name).clicked()) {
                cx.orders.push(asks(Ask::Auto(!auto)));
            }
        }
        if let Some(v) = cx.snap.update.previous.clone() {
            divider(ui, &t);
            let about = say(lang, "update.back.about", &[&v]);
            if setting(ui, cx, tr(lang, "update.back"), &about, |ui| button(ui, &t, tr(lang, "update.back.press"), false, !busy).clicked()) {
                cx.orders.push(asks(Ask::Back));
            }
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::catalog::Lang;

    #[test]
    fn every_trouble_has_its_sentence() {
        for code in
            ["offline", "held", "download", "room", "manager", "unfit", "cancelled", "no-agent", "busy", "not-opened", "no-previous", "files", "not-root"]
        {
            assert_eq!(bad(code), format!("update.bad.{code}"));
        }
        for code in ["unsigned", "changed", "replayed", "older", "no-installer"] {
            assert_eq!(bad(code), "update.bad.not-ours");
        }
        assert_eq!(bad("something new"), "update.bad.other");
        for lang in Lang::ALL {
            assert_ne!(tr(lang, "update.bad.not-ours"), "update.bad.not-ours");
        }
    }
}
