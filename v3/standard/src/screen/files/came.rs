//! What came of signing a file or taking one in.

use super::super::Cx;
use super::super::first::{ended, running};
use super::super::pages::{self, Page};
use super::{day, file_name, head, said, trouble, written};
use crate::catalog::{from_nano, say, tr};
use crate::jobs::{Job, Step};
use crate::link::Order;
use crate::offline::{ASK, FORGET, Said};
use crate::ui::widgets::{self, ask, button, note, para};
use egui::{Id, RichText, Ui};
use n333_modkit::kept::Place;

pub(super) fn show(ui: &mut Ui, cx: &mut Cx<'_>, s: &Said, ok: bool) {
    let (lang, t) = (cx.lang, cx.t);
    if !ok {
        head(ui, &t, "circle-alert", t.bad, tr(lang, "files.not_done"));
        note(ui, RichText::new(trouble(cx, s, "")).size(t.look.text).color(t.ink));
    } else if let Some(path) = s.get("signed") {
        let of = file_name(path).trim_end_matches(".333sig");
        said(ui, &t, ("badge-check", t.seal), &say(lang, "files.signed", &[of]), tr(lang, "files.signed.about"));
        ui.add_space(12.0);
        written(ui, cx, path);
    } else if s.get("answer").is_some() || s.get("prayers").is_some_and(|p| !p.contains(' ')) {
        made(ui, cx, s);
    } else {
        took(ui, cx, s);
    }
}

/// A file for the other computer.
pub(in crate::screen) fn made(ui: &mut Ui, cx: &Cx<'_>, s: &Said) {
    let (lang, t) = (cx.lang, cx.t);
    let (title, path) = s.get("answer").map_or(("apart.made", s.get("prayers")), |p| ("files.answer.made", Some(p)));
    said(ui, &t, ("circle-check", t.dot_good), tr(lang, title), tr(lang, "apart.made.about"));
    ui.add_space(12.0);
    written(ui, cx, path.unwrap_or_default());
    if let Some(until) = s.number("until") {
        ui.add_space(14.0);
        note(ui, RichText::new(say(lang, "apart.made.until", &[&day(cx, until)])).size(t.look.text).color(t.ink));
        ui.add_space(4.0);
        para(ui, &t, tr(lang, "apart.made.copies"));
    }
}

/// Prayers and answers this computer took in.
fn took(ui: &mut Ui, cx: &mut Cx<'_>, s: &Said) {
    let (lang, t) = (cx.lang, cx.t);
    if s.get("answered").is_some() && ended(cx, ASK).is_some() {
        // The request this answers is done with.
        cx.orders.push(Order::Forget(ASK));
    }
    let title = s.get("answered").map_or_else(|| "files.took".to_string(), |w| format!("files.answered.{w}.done"));
    head(ui, &t, "circle-check", t.dot_good, tr(lang, &title));
    for k in s.kits() {
        para(ui, &t, &say(lang, "files.took.until", &[&super::super::home::short(&k.name), &day(cx, k.until)]));
        ui.add_space(4.0);
    }
    if s.get("answered") == Some("end") {
        para(ui, &t, tr(lang, "files.answered.end.about"));
    }
    if s.get("module") == Some("missing") {
        note(ui, RichText::new(tr(lang, "files.took.no_module")).size(t.look.text).color(t.bad));
    }
    ui.add_space(12.0);
    if s.get("node") == Some("off") && cx.snap.node == crate::link::Node::Stopped {
        para(ui, &t, tr(lang, "files.took.off"));
        ui.add_space(10.0);
        if button(ui, &t, tr(lang, "home.on"), true, true).clicked() {
            cx.orders.push(Order::Start);
        }
    } else if button(ui, &t, tr(lang, "files.took.see"), false, true).clicked() {
        pages::go(ui, cx, Page::Nodes);
    }
    let kept = matches!(cx.snap.backup, Some(Place::Computer | Place::Folder)) || ended(cx, FORGET).is_some_and(|d| d.ok);
    if s.get("own") == Some("went") && kept {
        ui.add_space(18.0);
        widgets::divider(ui, &t);
        ui.add_space(16.0);
        forget(ui, cx);
    }
}

fn sure() -> Id {
    Id::unique("files-forget")
}

/// The other computer signed with the backup, so it has it: the one here can go.
pub(in crate::screen) fn forget(ui: &mut Ui, cx: &mut Cx<'_>) {
    let (lang, t) = (cx.lang, cx.t);
    if !matches!(cx.snap.backup, Some(Place::Computer | Place::Folder)) {
        if ended(cx, FORGET).is_some_and(|d| d.ok) {
            said(ui, &t, ("circle-check", t.dot_good), tr(lang, "apart.forgot"), tr(lang, "apart.forgot.about"));
        }
        return;
    }
    said(ui, &t, ("key-round", t.seal), tr(lang, "apart.forget"), tr(lang, "apart.forget.about"));
    ui.add_space(12.0);
    if button(ui, &t, tr(lang, "apart.forget.go"), true, !running(cx, FORGET)).clicked() {
        ui.data_mut(|d| d.insert_temp(sure(), true));
    }
    if let Some(d) = ended(cx, FORGET).filter(|d| !d.ok) {
        ui.add_space(8.0);
        note(ui, RichText::new(from_nano(lang, &d.said)).size(t.look.meta).color(t.bad));
    }
    if ui.data(|d| d.get_temp::<bool>(sure())).unwrap_or(false)
        && let Some(yes) =
            ask(ui, &t, sure(), tr(lang, "apart.forget.ask"), tr(lang, "apart.forget.ask.about"), tr(lang, "apart.forget.yes"), tr(lang, "plugins.cancel"))
    {
        ui.data_mut(|d| d.remove_temp::<bool>(sure()));
        if yes {
            let step = Step::Nano(["backup", "keep", "none"].map(String::from).to_vec());
            cx.orders.push(Order::Job(Job { kind: FORGET.into(), steps: vec![step], after: Vec::new(), env: Vec::new(), input: None, held: false }));
        }
    }
}
