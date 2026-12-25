//! The bar under the node's own values: how many wait to be applied, how applying them
//! goes, and what came of it. And what a value the node does not start with has wrong, in
//! words to put it right with ([`crate::link::apply`]).

use super::Cx;
use super::draft::Draft;
use crate::catalog::{Lang, count, from_nano, say, tr};
use crate::link::apply::{Applied, Fault, Refused, port};
use crate::link::{Node, Order};
use crate::ui::widgets::{self, Work, button};
use egui::{Id, Rect, Sense, Ui, UiBuilder, vec2};
use n333_run_std::Settings;

/// How long the bar says that the values were applied, in seconds.
const SAID: f64 = 8.0;

/// What is wrong with the value of `s` that `fault` names.
fn fault_words(lang: Lang, fault: Fault, s: &Settings) -> String {
    let port = port(s).unwrap_or_default().to_string();
    match fault {
        Fault::Taken => say(lang, "set.listen.taken", &[&port]),
        Fault::Low => say(lang, "set.listen.low", &[&port]),
        Fault::File => tr(lang, "set.contacts.stuck").into(),
        Fault::Elsewhere => {
            let own: Vec<String> = n333_run_std::vpn::interfaces().iter().filter_map(|i| i.v4().map(|a| a.to_string())).collect();
            let words = tr(lang, "set.listen.elsewhere");
            if own.is_empty() { words.into() } else { format!("{words} {}", say(lang, "set.listen.own", &[&own.join(", ")])) }
        }
    }
}

/// Why the node is off whose last words are `why`: what is wrong with which value, when it
/// is one of its own values, else what it said.
#[must_use]
pub(super) fn why_off(lang: Lang, why: &str, s: &Settings) -> String {
    match Fault::of(why, s) {
        Some(f) => format!("{}: {}", tr(lang, "set.listen"), fault_words(lang, f, s)),
        None => from_nano(lang, why),
    }
}

/// The values that were not applied, while the fields still hold them.
fn refused<'a>(cx: &'a Cx<'_>) -> Option<&'a Refused> {
    let Applied::Refused(r) = &cx.snap.applied else { return None };
    (Draft::of(&r.tried.0, &r.tried.1) == *cx.draft).then_some(&**r)
}

/// What the node found wrong with the listen address or the address file that stands in the
/// fields now: with one that was tried, or the one it does not start with.
pub(super) fn fault(cx: &Cx<'_>, d: &Draft, file: bool) -> Option<String> {
    let holds = |s: &Settings| {
        if file { s.contacts.as_deref().unwrap_or_default() == d.contacts.trim() } else { s.listen.as_deref().unwrap_or_default() == d.listen.trim() }
    };
    let of = |s: &Settings, f: Option<Fault>| f.filter(|f| (*f == Fault::File) == file && holds(s)).map(|f| fault_words(cx.lang, f, s));
    if cx.snap.applied.going() {
        return None;
    }
    let tried = if let Applied::Refused(r) = &cx.snap.applied { of(&r.tried.0, r.fault) } else { None };
    tried.or_else(|| {
        let Node::Failed(why) = &cx.snap.node else { return None };
        of(&cx.snap.settings, Fault::of(why, &cx.snap.settings))
    })
}

/// How many values differ from what is saved.
fn unsaved(d: &Draft, saved: &Draft) -> usize {
    [
        d.watch != saved.watch,
        d.neighbours != saved.neighbours,
        d.history != saved.history,
        d.listen != saved.listen,
        d.nearby != saved.nearby,
        d.seeds != saved.seeds,
        d.mainline_dht != saved.mainline_dht,
        d.mainline != saved.mainline,
        d.meets != saved.meets,
        d.default_sources != saved.default_sources,
        d.contacts != saved.contacts,
        d.direct != saved.direct,
        d.encrypt != saved.encrypt,
        d.only != saved.only,
        d.serve != saved.serve,
        d.push != saved.push,
        d.relay != saved.relay,
        d.lookups != saved.lookups,
    ]
    .into_iter()
    .filter(|c| *c)
    .count()
}

/// The value that stands in the way of applying them, where one is known to: it does not
/// read, or the node did not start with it.
fn at_fault(cx: &Cx<'_>) -> Option<&'static str> {
    let of = |f: Fault| if f == Fault::File { "set.contacts" } else { "set.listen" };
    cx.draft.wrong().first().map(|w| w.key()).or_else(|| refused(cx)?.fault.map(of))
}

/// Goes to the value the node did not start with, once for every time it was tried: it may
/// stand under the bar that speaks of it.
fn bring(ui: &Ui, cx: &Cx<'_>) {
    let id = Id::unique("apply-brought");
    let there = refused(cx).is_some_and(|r| r.fault.is_some());
    let before = ui.data_mut(|d| std::mem::replace(d.get_temp_mut_or_default::<bool>(id), there));
    if there
        && !before
        && let Some(key) = at_fault(cx)
    {
        super::settings::point(ui, key);
    }
}

/// What the bar says, with `n` values that are not applied: how it goes, the words, and
/// those that lead to the value at fault.
fn words(ui: &Ui, cx: &Cx<'_>, n: usize) -> (Option<Work>, String, &'static str) {
    let lang = cx.lang;
    let said = |key: &str| tr(lang, key).to_string();
    match &cx.snap.applied {
        Applied::Going => return (Some(Work::Running), said("set.applying"), ""),
        Applied::Back => return (Some(Work::Running), said("set.putting_back"), ""),
        _ => {}
    }
    if let Some(r) = refused(cx) {
        let first = said(if r.runs { "set.refused" } else { "set.refused.off" });
        if r.fault.is_some() {
            return (Some(Work::Failed), first, tr(lang, "set.refused.see"));
        }
        return (Some(Work::Failed), format!("{first} {}", say(lang, "set.refused.why", &[&from_nano(lang, &r.why)])), "");
    }
    if n > 0 {
        let all_read = cx.draft.wrong().is_empty();
        return if all_read {
            (None, say(lang, "set.unsaved", &[&count(lang, n as u64)]), "")
        } else {
            (Some(Work::Failed), String::new(), tr(lang, "set.wrong"))
        };
    }
    if let Node::Failed(why) = &cx.snap.node {
        return (Some(Work::Failed), format!("{} {}", tr(lang, "set.node_off"), why_off(lang, why, &cx.snap.settings)), "");
    }
    if let Applied::Done(at) = &cx.snap.applied {
        let left = SAID - at.elapsed().as_secs_f64();
        if left > 0.0 {
            ui.ctx().request_repaint_after(std::time::Duration::from_secs_f64(left));
            return (Some(Work::Done), said("set.applied"), "");
        }
    }
    (None, said("set.none"), "")
}

/// The bar: what waits or goes on, and the buttons that apply the values or take them back.
pub(super) fn foot(ui: &mut Ui, cx: &mut Cx<'_>) {
    let (lang, t) = (cx.lang, cx.t);
    let saved = Draft::of(&cx.snap.settings, &cx.snap.contacts);
    let going = cx.snap.applied.going();
    let n = if going { 0 } else { unsaved(cx.draft, &saved) };
    let ready = cx.draft.to_settings(&cx.snap.settings, cx.home).filter(|_| n > 0);
    bring(ui, cx);
    let (how, words, see) = words(ui, cx, n);
    let (mut undo, mut apply, mut seen) = (false, false, false);
    let (whole, _) = ui.allocate_exact_size(vec2(ui.available_width(), t.look.control), Sense::hover());
    let place = Rect::from_x_y_ranges(super::settings::under(ui), whole.y_range());
    let mut ui = ui.new_child(UiBuilder::new().max_rect(place));
    widgets::row(
        &mut ui,
        t.look.control,
        |ui| match how {
            Some(how) => seen = widgets::stand_line(ui, &t, how, &words, see),
            None => drop(widgets::note(ui, egui::RichText::new(&words).size(t.look.label).color(if n > 0 { t.ink } else { t.faint }))),
        },
        |ui| {
            apply = n > 0 && button(ui, &t, tr(lang, "set.apply"), true, ready.is_some()).clicked();
            undo = n > 0 && button(ui, &t, tr(lang, "set.undo"), false, true).clicked();
        },
    );
    if seen && let Some(key) = at_fault(cx) {
        super::settings::point(&ui, key);
    }
    if undo {
        *cx.draft = saved;
    }
    if apply && let Some((s, contacts)) = ready {
        cx.orders.push(Order::Apply(Box::new(s), contacts));
    }
}
