//! What a file that was put in is, and what can be done with it.

use super::super::{Cx, me};
use super::{Put, day, file_name, head, label, look, said, trouble};
use crate::catalog::{say, tr};
use crate::jobs::Secret;
use crate::link::Order;
use crate::offline::{self, DO, Said};
use crate::ui::widgets::{self, ask, button, field, note, para, segments};
use egui::{Id, RichText, Ui};

/// How long a file of prayers can be made for here, in days, with its key.
const SPANS: [(u32, &str); 4] = [(92, "apart.span.3m"), (183, "apart.span.6m"), (366, "apart.span.1y"), (1096, "apart.span.3y")];

/// What was found, with the way on from it.
pub(super) fn show(ui: &mut Ui, cx: &mut Cx<'_>, put: &Put, s: &Said) {
    match s.get("kind") {
        Some("signature") => signature(ui, cx, put, s),
        Some("request") => request(ui, cx, put, s),
        Some(kind @ ("prayers" | "answer")) => prayers(ui, cx, put, s, kind == "answer"),
        Some(_) => plain(ui, cx, put),
        None => {
            head(ui, &cx.t, "circle-alert", cx.t.bad, tr(cx.lang, "files.not_done"));
            para(ui, &cx.t, &trouble(cx, s, ""));
        }
    }
}

/// Any other file: it can be signed.
fn plain(ui: &mut Ui, cx: &mut Cx<'_>, put: &Put) {
    let (lang, t) = (cx.lang, cx.t);
    said(ui, &t, ("file-text", t.dim), file_name(&put.path), tr(lang, "files.plain"));
    ui.add_space(14.0);
    if !cx.snap.has_identity {
        para(ui, &t, tr(lang, "files.plain.no_name"));
    } else if button(ui, &t, tr(lang, "files.sign"), true, true).clicked() {
        cx.orders.push(Order::Job(offline::job(DO, &["sign", &put.path, &super::beside(&put.path)], None)));
    }
}

/// What a signature says of the file beside it.
fn signature(ui: &mut Ui, cx: &mut Cx<'_>, put: &Put, s: &Said) {
    let (lang, t) = (cx.lang, cx.t);
    let called = s.get("called").unwrap_or_default();
    let path = s.get("path").map_or(called, file_name);
    if let Some((word, _)) = s.trouble() {
        head(ui, &t, "circle-x", t.bad, tr(lang, if word == "forged" { "files.forged" } else { "files.not_done" }));
        para(ui, &t, &trouble(cx, s, ""));
        return;
    }
    match s.get("file") {
        Some("same") => said(ui, &t, ("circle-check", t.dot_good), tr(lang, "files.same"), path),
        Some("changed") => said(ui, &t, ("circle-x", t.bad), tr(lang, "files.changed"), &say(lang, "files.changed.about", &[path])),
        _ => {
            said(ui, &t, ("file", t.dim), tr(lang, "files.signature"), &say(lang, "files.signature.about", &[called]));
            pair(ui, cx, put);
        }
    }
    signer(ui, cx, s);
}

/// The file a signature is of is not beside it: chosen by hand.
fn pair(ui: &mut Ui, cx: &mut Cx<'_>, put: &Put) {
    let id = Id::unique("files-pair");
    if let Some(file) = super::super::plugins::picked(ui, id).or_else(|| super::super::plugins::written(ui, cx, id, "files.path")) {
        look(ui, cx, &put.path, Some(file));
    }
    ui.add_space(12.0);
    if button(ui, &cx.t, tr(cx.lang, "files.pair"), true, true).clicked() {
        super::choose::ask(ui, id, tr(cx.lang, "files.pair"), true);
    }
    ui.add_space(4.0);
}

/// Who signed, when by their clock, and what this computer knows of the name.
fn signer(ui: &mut Ui, cx: &Cx<'_>, s: &Said) {
    let (lang, t) = (cx.lang, cx.t);
    let name = s.get("name").unwrap_or_default();
    let mine = cx.snap.names.own.iter().any(|n| n == name);
    let known_as = cx.letters.view().called(name).map(str::to_string);
    label(ui, &t, tr(lang, if mine { "files.signer.me" } else { "files.signer" }));
    if let Some(word) = &known_as {
        note(ui, RichText::new(word).size(t.look.section).color(t.ink));
        ui.add_space(2.0);
    }
    me::whole(ui, cx, name);
    ui.add_space(4.0);
    widgets::row(ui, t.look.control_sm, |_| (), |ui| widgets::copy(ui, &t, name, (tr(lang, "copy"), tr(lang, "copied"))));
    let mut lines = Vec::new();
    if let Some(made) = s.number("made") {
        lines.push(say(lang, "files.made", &[&day(cx, made)]));
    }
    lines.push(match (s.get("moved"), s.get("key")) {
        (Some(new), _) => say(lang, "files.key.moved", &[&super::super::home::short(new)]),
        (_, Some("ended")) => tr(lang, "files.key.ended").into(),
        (_, Some("changed")) => tr(lang, "files.key.changed").into(),
        _ => tr(lang, &format!("files.known.{}", s.get("known").unwrap_or("unknown"))).into(),
    });
    if !mine && known_as.is_none() {
        lines.push(tr(lang, "files.signer.ask").into());
    }
    for l in lines {
        para(ui, &t, &l);
        ui.add_space(4.0);
    }
}

/// Prayers made on the other computer, alone or in the answer to a request.
fn prayers(ui: &mut Ui, cx: &mut Cx<'_>, put: &Put, s: &Said, answer: bool) {
    let (lang, t) = (cx.lang, cx.t);
    let title = if answer { format!("files.answered.{}", s.get("wish").unwrap_or("prayers")) } else { "files.prayers".into() };
    head(ui, &t, if answer { "badge-check" } else { "calendar" }, t.seal, tr(lang, &title));
    for k in s.kits() {
        note(ui, RichText::new(say(lang, "files.prayers.until", &[&super::super::home::short(&k.name), &day(cx, k.until)])).size(t.look.text).color(t.ink));
        ui.add_space(4.0);
    }
    ui.add_space(6.0);
    if s.trouble().is_some() {
        note(ui, RichText::new(trouble(cx, s, "")).size(t.look.text).color(t.bad));
        return;
    }
    let about = match (answer, s.get("wish")) {
        (true, Some("end")) => "files.answer.end.about",
        (true, _) => "files.answer.about",
        _ => "files.prayers.about",
    };
    para(ui, &t, tr(lang, about));
    ui.add_space(14.0);
    if button(ui, &t, tr(lang, if answer { "files.answer.go" } else { "files.prayers.go" }), true, true).clicked() {
        cx.orders.push(Order::Job(offline::job(DO, &["open", &put.path], Some(Secret(String::new())))));
    }
}

/// How long the prayers in a file go on; `start` until the user picks.
pub(in crate::screen) fn span(ui: &mut Ui, cx: &Cx<'_>, start: u32) -> u32 {
    let id = Id::unique("offline-span");
    let near = SPANS.iter().map(|s| s.0).min_by_key(|d| d.abs_diff(start)).unwrap_or(start);
    let now = ui.data(|d| d.get_temp::<u32>(id)).unwrap_or(near);
    let items: Vec<(u32, &str)> = SPANS.iter().map(|(d, key)| (*d, tr(cx.lang, key))).collect();
    let Some(new) = segments(ui, &cx.t, id.with("segments"), &items, now) else { return now };
    ui.data_mut(|d| d.insert_temp(id, new));
    new
}

/// The day by this computer's clock: prayers made by a wrong one go out on wrong days.
pub(in crate::screen) fn today(ui: &mut Ui, cx: &Cx<'_>) {
    let (lang, t) = (cx.lang, cx.t);
    label(ui, &t, tr(lang, "apart.today_is"));
    note(ui, RichText::new(day(cx, cx.now())).size(t.look.section).color(t.ink));
    ui.add_space(4.0);
    para(ui, &t, tr(lang, "apart.today_is.about"));
}

fn typed() -> Id {
    Id::unique("files-backup")
}

fn sure() -> Id {
    Id::unique("files-sure")
}

/// What the other computer asks to have signed.
fn request(ui: &mut Ui, cx: &mut Cx<'_>, put: &Put, s: &Said) {
    let (lang, t) = (cx.lang, cx.t);
    let wish = s.get("wish").unwrap_or("newer");
    if let Some((word, _)) = s.trouble() {
        let grave = matches!(word, "leaked" | "false" | "forged");
        head(ui, &t, if grave { "triangle-alert" } else { "circle-alert" }, t.bad, tr(lang, if grave { "files.refused" } else { "files.not_done" }));
        note(ui, RichText::new(trouble(cx, s, "")).size(t.look.text).color(if grave { t.bad } else { t.ink }));
        return;
    }
    said(ui, &t, ("pencil", t.seal), tr(lang, &format!("files.wish.{wish}")), tr(lang, &format!("files.wish.{wish}.about")));
    if let Some(act @ ("again" | "behind")) = s.get("act") {
        ui.add_space(6.0);
        note(ui, RichText::new(tr(lang, &format!("files.act.{act}"))).size(t.look.text).color(t.ink));
    }
    label(ui, &t, tr(lang, "files.request.name"));
    me::whole(ui, cx, s.get("name").unwrap_or_default());
    let days = if wish == "end" {
        None
    } else {
        label(ui, &t, tr(lang, "apart.span"));
        let start = s.number("days").and_then(|d| u32::try_from(d).ok()).unwrap_or(366);
        Some(span(ui, cx, start))
    };
    if days.is_some() {
        today(ui, cx);
    }
    if s.get("clock").is_some() {
        ui.add_space(8.0);
        widgets::warning(ui, &t, &say(lang, "files.request.clock", &[&day(cx, s.number("made").unwrap_or_default())]));
    }
    ui.add_space(16.0);
    sign(ui, cx, put, s, days);
}

/// The backup, where this computer does not have it, and the button that signs. An end
/// is asked once more.
fn sign(ui: &mut Ui, cx: &mut Cx<'_>, put: &Put, s: &Said, days: Option<u32>) {
    let (lang, t) = (cx.lang, cx.t);
    let asks = s.get("backup") == Some("ask");
    let mut text = ui.data(|d| d.get_temp::<String>(typed())).unwrap_or_default();
    if asks {
        para(ui, &t, tr(lang, "files.request.backup"));
        ui.add_space(10.0);
        field(ui, &t, &mut text, "333backup1 ...", ui.available_width(), 1);
        ui.add_space(14.0);
        ui.data_mut(|d| d.insert_temp(typed(), text.clone()));
    }
    let end = s.get("wish") == Some("end") && s.get("act") == Some("sign");
    let words = tr(lang, "files.request.go");
    let ready = !asks || text.contains("333backup1");
    let mut go = if end { widgets::danger_button(ui, &t, words, ready).clicked() } else { button(ui, &t, words, true, ready).clicked() };
    if end && go {
        ui.data_mut(|d| d.insert_temp(sure(), true));
        go = false;
    }
    if ui.data(|d| d.get_temp::<bool>(sure())).unwrap_or(false)
        && let Some(yes) =
            ask(ui, &t, sure(), tr(lang, "files.end.ask"), tr(lang, "files.wish.end.about"), tr(lang, "files.end.go"), tr(lang, "plugins.cancel"))
    {
        ui.data_mut(|d| d.remove_temp::<bool>(sure()));
        go = yes;
    }
    if go {
        let days = days.unwrap_or(366).to_string();
        cx.orders.push(Order::Job(offline::job(
            DO,
            &["open", "--days", &days, &put.path, &super::beside(&put.path)],
            Some(Secret(if asks { text } else { String::new() })),
        )));
    }
}

/// It was signed with: a backup typed wrong stays, for the word that was wrong.
pub(super) fn used(ui: &Ui) {
    ui.data_mut(|d| d.remove::<String>(typed()));
}

/// The user leaves: what was put in is let go of, a typed backup first of all.
pub(in crate::screen) fn close(ui: &Ui, cx: &Cx<'_>) {
    super::clear(ui, cx);
    ui.data_mut(|d| d.remove::<String>(typed()));
}
