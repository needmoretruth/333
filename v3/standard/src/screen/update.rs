//! A newer 333 Standard. [`panel`] stands at the window's foot, on every page
//! alike, while there is a version to have, one on its way, or word of the last
//! change. It takes room of its own, so it covers neither the picture nor the
//! prayer: one row in a wide window, a few short lines in a narrow one. [`show`] is
//! the page behind the version's row in the settings: when
//! it last looked, looking now, whether to be told, whether to have it done by
//! itself, and the way back to the version before.

use super::pages::{self, Page};
use super::settings::{Group, place};
use super::share::{progress, size};
use super::{Cx, backup, with_mark};
use crate::catalog::{Lang, ago, count, say, tr};
use crate::jobs::{Job, Step};
use crate::link::Order;
use crate::ui::fonts::strong;
use crate::ui::tokens::{self, Tokens};
use crate::ui::widgets::{self, Item, button, copy, divider, para, wait_bar, wait_run};
use crate::update::{Ask, GET, LOOK, LOOK_PLUGINS, MODULE, Stage, VERSION, What, news};
use egui::{Align, Color32, CornerRadius, Frame, Id, Label, Layout, Margin, Panel, Rect, RichText, Sense, Stroke, Ui, UiBuilder, WidgetText, pos2, vec2};
use n333_modkit::update::Here;

/// Where a person whose 333 was handed over as files gets an installer.
const DOWNLOADS: &str = "https://the333.dev/start";

fn asks(ask: Ask) -> Order {
    Order::Update(ask)
}

/// The job that asks for newer versions of `what`, or of all there is.
#[must_use]
pub fn look(what: Option<What>) -> Order {
    let words = [MODULE, "--lines", "look"].into_iter().chain(what.map(What::word)).map(str::to_string).collect();
    let kind = if what == Some(What::Plugins) { LOOK_PLUGINS } else { LOOK };
    Order::Job(Job { kind: kind.into(), steps: vec![Step::Nano(words)], after: Vec::new(), env: Vec::new(), input: None, held: false })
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
    /// Newer plugins can be had: the name and the version of each.
    Plugins(Vec<(String, String)>),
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
    // Making a name first, and keeping its backup, is not interrupted.
    let wanted = cx.snap.has_identity && !backup::fresh(cx) && u.here.is_some();
    let app = found(cx).filter(|v| wanted && u.later.as_ref() != Some(v)).map(Says::New);
    let ready = wanted && cx.snap.plugins.doing.is_none() && cx.snap.plugins.found.is_none();
    app.or_else(|| {
        let news = if ready { cx.snap.plugins.news() } else { Vec::new() };
        (!news.is_empty()).then(|| Says::Plugins(news.iter().map(|n| (n.name.get(cx.lang.code()).to_string(), n.version.clone())).collect()))
    })
}

/// The foot of the window, while there is something to say; `ground` is what the
/// page over it stands on.
pub fn panel(ui: &mut Ui, cx: &mut Cx<'_>, ground: Color32) {
    // The settings and the version's page say a newer version themselves, with its button.
    let page = pages::open_now(ui.ctx());
    let told = |s: &Says| match s {
        Says::New(_) => page == Page::Set(Group::Updates),
        Says::Plugins(_) => matches!(page, Page::Set(Group::Updates) | Page::Plugins | Page::Plug(_)),
        _ => false,
    };
    if !cx.has("update") || says(cx).is_none_or(|s| told(&s)) {
        return;
    }
    let side = super::side(ui.available_width());
    let (surface, edge) = (cx.t.surface, cx.t.edge);
    let round = cx.t.look.card.radius().nw;
    let round = CornerRadius { nw: round, ne: round, sw: 0, se: 0 };
    // The line runs along the top and its corners alone: the window's own edge is
    // over the others.
    let frame = Frame::new()
        .fill(surface)
        .stroke(Stroke::new(1.0, edge))
        .corner_radius(round)
        .outer_margin(Margin { left: -1, right: -1, top: 0, bottom: -1 })
        .inner_margin(Margin { left: side, right: side, top: 16, bottom: 16 });
    let under = ui.painter().add(egui::Shape::Noop);
    let shown = Panel::bottom("update").frame(frame).show_separator_line(false).show(ui, |ui| said(ui, cx)).response.rect;
    // The page's own ground behind the round corners.
    ui.painter().set(under, egui::Shape::rect_filled(shown, 0.0, ground));
}

/// From this width on the words and the buttons stand in one row.
const ROW: f32 = 640.0;

/// Below this height a narrow window says only that there is a newer version.
const LOW: f32 = 620.0;

/// `head` and the words `body` under it, and the buttons at the right: in the
/// middle of both in a wide window, else beside the head, or under all where even
/// that has no room. What was pressed, as [`widgets::choices`].
fn laid(ui: &mut Ui, t: &Tokens, head: &str, body: impl FnOnce(&mut Ui, bool), main: Option<&str>, other: &str) -> Option<bool> {
    let whole = ui.available_width();
    let need = main.map_or(0.0, |m| widgets::button_width(ui, t, m) + tokens::GAP) + widgets::button_width(ui, t, other);
    let head = WidgetText::from(RichText::new(head).family(strong()).size(t.look.section).color(t.ink));
    let long = head.clone().into_galley(ui, Some(egui::TextWrapMode::Extend), f32::INFINITY, egui::TextStyle::Body).size().x;
    let wide = whole >= ROW;
    let beside = wide || long + 16.0 + need <= whole;
    let from = ui.cursor().min;
    let title = |ui: &mut Ui| drop(ui.add(Label::new(head).wrap().selectable(false)));
    if wide {
        // Words lower than the buttons stand in the middle beside them, by the height
        // they had in the frame before.
        let id = Id::unique("update-words");
        let last = ui.data(|d| d.get_temp::<f32>(id));
        ui.add_space((t.look.control - last.unwrap_or(t.look.control)).max(0.0) / 2.0);
        let words = |ui: &mut Ui| {
            title(ui);
            body(ui, true);
        };
        let tall = ui.allocate_ui_with_layout(vec2(whole - need - 40.0, 0.0), Layout::top_down(Align::Min), words).response.rect.height();
        if last.is_none_or(|l| (l - tall).abs() > 0.5) {
            ui.data_mut(|d| d.insert_temp(id, tall));
            ui.ctx().request_repaint();
        }
    } else {
        ui.allocate_ui_with_layout(vec2(whole, if beside { t.look.control } else { 0.0 }), Layout::left_to_right(Align::Center), title);
        body(ui, false);
        if !beside {
            ui.add_space(16.0);
        }
    }
    if !beside {
        return widgets::choices(ui, t, main, other);
    }
    let end = if wide { ui.cursor().top().max(from.y + t.look.control) } else { from.y + t.look.control };
    let place = Rect::from_min_max(pos2(from.x + whole - need - 1.0, (from.y + end - t.look.control) / 2.0), pos2(from.x + whole, end));
    ui.scope_builder(UiBuilder::new().max_rect(place), |ui| widgets::choices(ui, t, main, other)).inner
}

/// What a version made better: one after the other in a wide window, a line each
/// in a narrow one.
fn better(ui: &mut Ui, cx: &Cx<'_>, version: &str, wide: bool) {
    let lines = news(&cx.snap.update.state, version, cx.lang);
    let one = |ui: &mut Ui, l: &str| {
        let words = WidgetText::from(RichText::new(l).size(cx.t.look.label).color(cx.t.dim));
        let galley = words.into_galley(ui, Some(egui::TextWrapMode::Wrap), ui.max_rect().width() - 16.0, egui::TextStyle::Body);
        let (r, at) = ui.allocate_exact_size(galley.size() + vec2(16.0, 0.0), Sense::hover());
        let first = galley.rows.first().map_or(cx.t.look.label, |r| r.height());
        cx.t.look.dot(ui.painter(), r.min + vec2(3.0, first / 2.0), 3.0, cx.t.facets[2]);
        ui.painter().galley(r.min + vec2(16.0, 0.0), galley, cx.t.dim);
        at.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Label, true, l));
    };
    // A small window has room for the prayer or for these; the version's page has them.
    if lines.is_empty() || !wide && ui.ctx().content_rect().height() < LOW && pages::open_now(ui.ctx()) != Page::Set(Group::Updates) {
        return;
    }
    ui.add_space(if wide { 8.0 } else { 2.0 });
    if wide {
        // Rows as tall as the words, not as a button.
        ui.spacing_mut().interact_size.y = 0.0;
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing = vec2(22.0, 4.0);
            lines.iter().for_each(|l| one(ui, l));
        });
    } else {
        for (n, l) in lines.iter().enumerate() {
            ui.add_space(if n == 0 { 0.0 } else { 3.0 });
            one(ui, l);
        }
    }
}

/// What there is to say, and the one or two things to do about it.
fn said(ui: &mut Ui, cx: &mut Cx<'_>) {
    let Some(said) = says(cx) else { return };
    let (lang, t) = (cx.lang, cx.t);
    ui.spacing_mut().item_spacing.y = 0.0;
    match said {
        Says::Doing(stage) => doing(ui, cx, &stage),
        Says::Failed(code, about) => failed(ui, cx, &code, &about),
        Says::After(key, version) => {
            let news = |ui: &mut Ui, wide| {
                if key == "update.done" {
                    better(ui, cx, &version, wide);
                }
            };
            if laid(ui, &t, &say(lang, key, &[&version]), news, None, tr(lang, "update.close")).is_some() {
                cx.orders.push(Order::Read);
            }
        }
        Says::New(version) => offer(ui, cx, &version),
        Says::Plugins(all) => plugins(ui, cx, &all),
    }
}

/// That there are newer plugins: which, and the way to their page.
fn plugins(ui: &mut Ui, cx: &mut Cx<'_>, all: &[(String, String)]) {
    let (lang, t) = (cx.lang, cx.t);
    let (head, body) = match all {
        [(name, version)] => (say(lang, "update.tell.one", &[name, version]), String::new()),
        _ => {
            let names: Vec<String> = all.iter().map(|(n, v)| format!("{n} {v}")).collect();
            (say(lang, "update.tell.many", &[&count(lang, all.len() as u64)]), names.join(", "))
        }
    };
    let words = |ui: &mut Ui, wide: bool| {
        if !body.is_empty() {
            ui.add_space(if wide { 6.0 } else { 2.0 });
            para(ui, &t, &body);
        }
    };
    match laid(ui, &t, &head, words, Some(tr(lang, "update.see")), tr(lang, "update.later")) {
        Some(true) => pages::open(ui, Page::Plugins),
        Some(false) => cx.orders.push(Order::Plugin(crate::plugins::Ask::Later)),
        None => {}
    }
}

fn offer(ui: &mut Ui, cx: &mut Cx<'_>, version: &str) {
    let (lang, t) = (cx.lang, cx.t);
    let (how, press) = match cx.snap.update.here {
        Some(Here::System) => ("update.system", None),
        Some(Here::Handed) => ("update.handed", Some("update.download")),
        Some(Here::Move) => ("update.move", None),
        _ => ("", Some("update.now")),
    };
    let words = |ui: &mut Ui, wide| {
        better(ui, cx, version, wide);
        if !how.is_empty() {
            ui.add_space(8.0);
            para(ui, &t, tr(lang, how));
        }
    };
    let other = tr(lang, if press.is_some() { "update.later" } else { "update.close" });
    // In few words where the buttons stand beside them in a narrow window.
    let head = if ui.available_width() < ROW { "update.new.short" } else { "update.new" };
    match laid(ui, &t, &say(lang, head, &[version]), words, press.map(|k| tr(lang, k)), other) {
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
    ui.add(Label::new(RichText::new(tr(lang, key)).family(strong()).size(t.look.section).color(t.ink)).wrap().selectable(false));
    ui.add_space(12.0);
    match at {
        Some((done, total)) if total > 0 => {
            wait_bar(ui, &t, done as f32 / total as f32);
            ui.add_space(10.0);
            para(ui, &t, &say(lang, "update.at", &[&size(lang, done), &size(lang, total)]));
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

/// [`bad`], as the node goes now.
fn spoken(cx: &Cx<'_>, code: &str) -> String {
    super::by_way(cx, &bad(code))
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
    let (press, ask) = match code {
        "not-opened" => (Some("update.back.press"), Ask::Back),
        // Tried as an update nobody watched, or not possible here: nothing to press.
        "unfit" | "manager" if found(cx).is_none() => (None, Ask::Update),
        _ => (found(cx).map(|_| "update.again"), Ask::Update),
    };
    let words = |ui: &mut Ui, wide: bool| {
        ui.add_space(if wide { 6.0 } else { 2.0 });
        para(ui, &t, &say(lang, &spoken(cx, code), &[about]));
        if code == "no-agent" {
            ui.add_space(8.0);
            ui.add(Label::new(RichText::new(about).monospace().size(t.look.meta).color(t.ink)).wrap());
            ui.add_space(6.0);
            copy(ui, &t, about, (tr(lang, "update.copy"), tr(lang, "update.copied")));
        }
    };
    let head = tr(lang, if code == "not-opened" { "update.bad.opened" } else { "update.bad" });
    match laid(ui, &t, head, words, press.map(|k| tr(lang, k)), tr(lang, "update.close")) {
        Some(true) => {
            cx.orders.push(Order::Read);
            cx.orders.push(asks(ask));
        }
        Some(false) => cx.orders.push(Order::Read),
        None => {}
    }
}

/// Whether a look for `what` is under way.
pub(super) fn looking(cx: &Cx<'_>, what: What) -> bool {
    let kind = if what == What::App { LOOK } else { LOOK_PLUGINS };
    cx.snap.jobs.iter().any(|j| j.kind == kind && j.running)
}

/// Whether any look is under way: one goes at a time.
pub(super) fn doing_it(cx: &Cx<'_>) -> bool {
    looking(cx, What::App) || looking(cx, What::Plugins)
}

/// How long a look is shown at least, in seconds: one that fails at once would change
/// nothing on the page, and the button would seem dead.
const SHOWN: f64 = 0.8;

fn asked_id(what: What) -> Id {
    Id::unique(("look-asked", what.word()))
}

/// Remembers that the user asked for a look for `what` at this moment.
pub(super) fn ask_look(ui: &Ui, cx: &mut Cx<'_>, what: What) {
    let now = ui.input(|i| i.time);
    ui.data_mut(|d| d.insert_temp(asked_id(what), now));
    cx.orders.push(look(Some(what)));
}

/// Whether the look the user asked for was only just begun.
pub(super) fn just_asked(ui: &Ui, what: What) -> bool {
    let left = ui.data(|d| d.get_temp::<f64>(asked_id(what))).map_or(0.0, |at| at + SHOWN - ui.input(|i| i.time));
    if left > 0.0 {
        ui.ctx().request_repaint_after(std::time::Duration::from_secs_f64(left));
    }
    left > 0.0
}

/// When the look at `checked` (Unix seconds) was.
pub(super) fn since(lang: Lang, checked: u64) -> String {
    let since = std::time::UNIX_EPOCH.elapsed().map_or(0, |d| d.as_secs()).saturating_sub(checked);
    if since < 60 { tr(lang, "update.checked.now").to_string() } else { say(lang, "update.checked", &[&ago(lang, since)]) }
}

/// `why` the last look failed, and when the one before it that did not was (0: none).
pub(super) fn unheard(lang: Lang, why: &str, checked: u64) -> String {
    if checked == 0 {
        return why.into();
    }
    let since = std::time::UNIX_EPOCH.elapsed().map_or(0, |d| d.as_secs()).saturating_sub(checked);
    format!("{why}\n{}", say(lang, "update.checked.last", &[&ago(lang, since)]))
}

/// What is known of a newer version, in a line.
fn standing(cx: &Cx<'_>) -> String {
    let (lang, s) = (cx.lang, &cx.snap.update.state);
    if looking(cx, What::App) {
        return tr(lang, "update.looking").into();
    }
    if let Some(v) = found(cx) {
        return say(lang, "update.new", &[&v]);
    }
    if s.checked == 0 {
        return if s.trouble.is_some() { unanswered(cx) } else { tr(lang, "update.never").into() };
    }
    if s.trouble.is_some() {
        return unheard(lang, &unanswered(cx), s.checked);
    }
    format!("{} {}", tr(lang, "update.newest"), since(lang, s.checked))
}

/// The newer version there is, or this one, for the list of the settings.
pub(super) fn now(cx: &Cx<'_>) -> String {
    let plugins = cx.snap.plugins.news().len() as u64;
    match found(cx) {
        Some(v) => say(cx.lang, "settings.newer", &[&v]),
        None if plugins > 0 => say(cx.lang, "plugins.updates.new", &[&count(cx.lang, plugins)]).trim_end_matches(['.', '。']).to_string(),
        None => VERSION.to_string(),
    }
}

/// Why the last look got no answer.
fn unanswered(cx: &Cx<'_>) -> String {
    let (code, about) = cx.snap.update.state.trouble.clone().unwrap_or_default();
    say(cx.lang, &spoken(cx, &code), &[&about])
}

/// Whether this 333 can bring the newer version itself.
fn offered(cx: &Cx<'_>) -> bool {
    found(cx).is_some() && matches!(cx.snap.update.here, Some(Here::Kind(_)))
}

/// The group of the settings: 333 itself, what it does by itself, the version before,
/// and the same for the plugins.
pub(super) fn show(ui: &mut Ui, cx: &mut Cx<'_>) {
    let (lang, t) = (cx.lang, cx.t);
    ui.add_space(12.0);
    let (busy, offered) = (cx.snap.update.busy(), offered(cx));
    let fresh = just_asked(ui, What::App);
    let about = if fresh { tr(lang, "update.looking").to_string() } else { standing(cx) };
    let name = say(lang, "update.version", &[VERSION]);
    widgets::card(ui, &t, |ui| {
        Item::new(&name).icon("refresh-cw").about(&about).with(ui, &t, |ui| {
            // From the right: what matters now stands at the end of the row.
            if offered && button(ui, &t, tr(lang, "update.now"), true, !busy).clicked() {
                cx.orders.push(asks(Ask::Update));
            }
            if button(ui, &t, tr(lang, "update.look"), false, !busy && !fresh && !doing_it(cx)).clicked() {
                ask_look(ui, cx, What::App);
            }
        });
        if let Some(version) = found(cx) {
            better(ui, cx, &version, false);
            ui.add_space(12.0);
        }
        by_itself(ui, cx, busy);
    });
    super::plugins::updates(ui, cx);
}

/// What it does by itself, and the way back to the version before.
fn by_itself(ui: &mut Ui, cx: &mut Cx<'_>, busy: bool) {
    let (lang, t) = (cx.lang, cx.t);
    let on = cx.snap.update.looks(What::App);
    divider(ui, &t);
    let every = say(lang, "update.tell.about", &[&count(lang, cx.snap.update.rule.minutes)]);
    let item = Item::new(tr(lang, "update.by_itself")).icon("bell").about(&every);
    let press = |ui: &mut Ui| with_mark(ui, cx, "update.by_itself", item, |item, ui| item.switch(ui, &t, Id::unique("update-tell"), on, true));
    if place(ui, &t, "update.by_itself", press) {
        cx.orders.push(asks(Ask::By(What::App, !on)));
    }
    // What needs no asking still needs the look the first switch stands for.
    if on && matches!(cx.snap.update.here, Some(Here::Kind(_))) {
        divider(ui, &t);
        let auto = cx.snap.update.rule.app_auto;
        let item = Item::new(tr(lang, "update.auto")).icon("download").about(tr(lang, "update.auto.about"));
        let press = |ui: &mut Ui| with_mark(ui, cx, "update.auto", item, |item, ui| item.switch(ui, &t, Id::unique("update-auto"), auto, !busy));
        if place(ui, &t, "update.auto", press) {
            cx.orders.push(asks(Ask::Auto(!auto)));
        }
    }
    if let Some(v) = cx.snap.update.previous.clone() {
        divider(ui, &t);
        let about = say(lang, "update.back.about", &[&v]);
        let item = Item::new(tr(lang, "update.back")).icon("undo-2").about(&about);
        let press = |ui: &mut Ui| button(ui, &t, tr(lang, "update.back.press"), false, !busy).clicked();
        if place(ui, &t, "update.back", |ui| with_mark(ui, cx, "update.back", item, |item, ui| item.with(ui, &t, press))) {
            cx.orders.push(asks(Ask::Back));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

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
