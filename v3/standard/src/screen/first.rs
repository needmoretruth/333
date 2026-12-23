//! The first run: a home with no identity gets one from the window, so nobody
//! needs a terminal. The user picks how the node connects (directly, through the
//! Tor module the app carries, or through a VPN alone: [`super::way`]), each with
//! what other nodes then see and none picked beforehand, and one button enters the
//! network through the built-in genesis; or an invitation joins it
//! ([`crate::entry`]). The user may also pick a name with more 3s, which takes longer
//! ([`super::name`]). Tor where it is blocked opens the warning first, and its
//! buttons enter. Then the node starts
//! (`333-nano start`, as the program's own words say, so it runs after
//! restarts), and the backup shows ([`super::backup`]). A user whose node folder
//! was lost types the backup instead, or picks a name whose backup this computer
//! still has, and `333-nano restore` runs the same identity again
//! (spec/stable.md 4.3); the step stays while it looks for it.

use super::way::{self, Asked};
use super::{Cx, backup, name};
use crate::catalog::tr;
use crate::entry::{Entry, KIND, Pick, RESTORE};
use crate::jobs::{Done, Secret};
use crate::link::{Node, Order};
use crate::ui::fonts::strong;
use crate::ui::tokens;
use crate::ui::widgets::{self, button, field, para, row, section};
use egui::{Id, Label, RichText, Ui};

/// The job of kind `kind` of this run, once it has ended.
pub(super) fn ended<'a>(cx: &'a Cx<'_>, kind: &str) -> Option<&'a Done> {
    cx.snap.jobs.iter().find(|j| j.kind == kind && !j.running)
}

/// Whether a job of kind `kind` runs.
pub(super) fn running(cx: &Cx<'_>, kind: &str) -> bool {
    cx.snap.jobs.iter().any(|j| j.kind == kind && j.running)
}

/// Whether the first-run step shows instead of the node's state: the home has
/// no identity and nothing runs, or a restore looks for the identity (through
/// a node of its own, which runs meanwhile).
#[must_use]
pub(super) fn wanted(cx: &Cx<'_>) -> bool {
    !cx.snap.has_identity && cx.snap.node == Node::Stopped || running(cx, RESTORE)
}

/// The step itself: what it does, the way to connect, the button once one is
/// picked (or the buttons of Tor's own panel), and joining by an invitation.
pub(super) fn show(ui: &mut Ui, cx: &mut Cx<'_>) {
    let (lang, t) = (cx.lang, cx.t);
    let restoring = running(cx, RESTORE);
    let running = running(cx, KIND) || restoring;
    ui.add_space(28.0);
    ui.add(Label::new(RichText::new(tr(lang, "first.title")).family(strong()).size(tokens::HERO).color(t.ink)).selectable(false));
    ui.add_space(10.0);
    ui.add(Label::new(RichText::new(tr(lang, "first.about")).size(tokens::TEXT).color(t.dim)).wrap().selectable(false));
    let asked = way::first(ui, cx);
    let threes = name::pick(ui, cx);
    ui.add_space(22.0);
    let mut entry = None;
    if running {
        if restoring || !name::searching(ui, cx) {
            button(ui, &t, tr(lang, if restoring { "first.enter" } else { "first.entering" }), true, false);
        }
    } else if let Asked::Now(pick) = &asked {
        entry = Some(Entry::by(pick.clone()));
    } else if !matches!(asked, Asked::Panel) {
        let pick = picked(&asked);
        if button(ui, &t, tr(lang, "first.enter"), true, pick.is_some()).clicked() {
            entry = pick.clone().map(Entry::by);
        }
        if way::untouched(ui) {
            ui.add_space(tokens::GAP);
            para(ui, &t, tr(lang, "first.pick"));
        }
    }
    failed(ui, cx, KIND, "first.failed");
    // The task of the moment first: making a node. Joining by an invitation and
    // restoring from a backup are for the few who have one, a click away; open
    // while a restore runs or has failed, so its state stays in sight.
    let other = Id::unique("first-other-open");
    let open = ui.data(|d| d.get_temp::<bool>(other)).unwrap_or(false) || restoring || ended(cx, RESTORE).is_some_and(|d| !d.ok);
    if !open {
        ui.add_space(16.0);
        if button(ui, &t, tr(lang, "first.other"), false, true).clicked() {
            ui.data_mut(|d| d.insert_temp(other, true));
            cx.orders.push(backup::list());
        }
    } else if let Some(e) = others(ui, cx, running, restoring, picked(&asked)) {
        entry = Some(e);
    }
    if let Some(e) = entry {
        cx.orders.push(Order::Enter(Entry { threes, ..e }));
    }
}

/// The way picked, when it is whole.
fn picked(asked: &Asked) -> Option<Pick> {
    if let Asked::Ready(p) | Asked::Now(p) = asked { Some(p.clone()) } else { None }
}

/// Joining by an invitation and restoring from a backup, under the first task; the
/// entry either asks for. Both wait for a way to connect, `pick`.
fn others(ui: &mut Ui, cx: &mut Cx<'_>, running: bool, restoring: bool, pick: Option<Pick>) -> Option<Entry> {
    let (lang, t) = (cx.lang, cx.t);
    let mut entry = None;
    section(ui, &t, tr(lang, "first.invite"));
    let id = Id::unique("first-invite-text");
    let mut text = ui.data(|d| d.get_temp::<String>(id)).unwrap_or_default();
    // The button follows what the field held when this frame began.
    let typed = !text.trim().is_empty();
    let join = row(
        ui,
        tokens::ROW + 8.0,
        |ui| {
            field(ui, &t, &mut text, "PIN@IP:PORT", ui.available_width(), 1);
        },
        |ui| button(ui, &t, tr(lang, "first.join"), false, !running && typed && pick.is_some()).clicked(),
    );
    if join && let Some(pick) = pick.clone() {
        entry = Some(Entry { invite: Some(text.clone()), ..Entry::by(pick) });
    }
    ui.data_mut(|d| d.insert_temp(id, text.clone()));
    para(ui, &t, tr(lang, "first.invite.about"));
    // Restoring takes the invitation too, when one is pasted above.
    let invite = Some(text.trim().to_string()).filter(|i| !i.is_empty());
    if let (Some(backup), Some(pick)) = (restore(ui, cx, running || pick.is_none(), restoring), pick) {
        entry = Some(Entry { invite, backup: Some(backup), ..Entry::by(pick) });
    }
    entry
}

/// Why the job of kind `kind` failed, under the heading `title`, if it did.
fn failed(ui: &mut Ui, cx: &Cx<'_>, kind: &str, title: &str) {
    let (lang, t) = (cx.lang, cx.t);
    if let Some(d) = ended(cx, kind).filter(|d| !d.ok) {
        ui.add_space(12.0);
        ui.add(Label::new(RichText::new(tr(lang, title)).family(strong()).size(tokens::META).color(t.bad)).selectable(false));
        ui.add(Label::new(RichText::new(crate::catalog::from_nano(lang, &d.said)).size(tokens::META).color(t.bad)).wrap());
    }
}

/// Restoring from the backup: its field and button, while it looks what it
/// does, and why it failed. Returns the backup when the button was pressed.
/// The field is emptied once the restore begins: the window keeps the backup
/// no longer than the job that types it into the nano.
fn restore(ui: &mut Ui, cx: &Cx<'_>, busy: bool, restoring: bool) -> Option<Secret> {
    let (lang, t) = (cx.lang, cx.t);
    section(ui, &t, tr(lang, "first.restore"));
    let id = Id::unique("first-restore-text");
    let mut text = ui.data(|d| d.get_temp::<String>(id)).unwrap_or_default();
    let typed = text.contains("333backup1");
    let label = tr(lang, if restoring { "first.restoring" } else { "first.restore.go" });
    let go = row(
        ui,
        tokens::ROW + 8.0,
        |ui| {
            field(ui, &t, &mut text, "333backup1 ...", ui.available_width(), 1);
        },
        |ui| button(ui, &t, label, false, !busy && typed).clicked(),
    );
    let backup = go.then(|| Secret(std::mem::take(&mut text)));
    ui.data_mut(|d| d.insert_temp(id, text));
    para(ui, &t, tr(lang, if restoring { "first.restoring.about" } else { "first.restore.about" }));
    let backup = backup.or_else(|| kept(ui, cx, busy));
    failed(ui, cx, RESTORE, "first.restore.failed");
    backup
}

/// The names whose backup this computer still has, each with a button that
/// restores it; the name goes to the nano in the backup's place.
fn kept(ui: &mut Ui, cx: &Cx<'_>, busy: bool) -> Option<Secret> {
    let (lang, t) = (cx.lang, cx.t);
    let names: Vec<&str> = ended(cx, backup::LIST).filter(|d| d.ok).map(|d| d.said.lines().filter(|l| l.starts_with("3331")).collect()).unwrap_or_default();
    let mut picked = None;
    if names.is_empty() {
        return picked;
    }
    ui.add_space(16.0);
    widgets::card(ui, &t, |ui| {
        ui.add_space(12.0);
        para(ui, &t, tr(lang, "first.restore.kept"));
        for name in names {
            let go = row(
                ui,
                tokens::ROW,
                |ui| {
                    widgets::line(ui, RichText::new(name).family(egui::FontFamily::Monospace).size(tokens::META).color(t.ink));
                },
                |ui| button(ui, &t, tr(lang, "first.restore.go"), false, !busy).clicked(),
            );
            if go {
                picked = Some(Secret(name.to_string()));
            }
        }
    });
    picked
}

/// After a restore: starts the node once.
pub(super) fn restored(ui: &Ui, cx: &mut Cx<'_>) {
    let started = Id::unique("first-restored-started");
    if ended(cx, RESTORE).is_some_and(|d| d.ok) && !ui.data(|d| d.get_temp::<bool>(started)).unwrap_or(false) {
        ui.data_mut(|d| d.insert_temp(started, true));
        cx.orders.push(Order::Start);
    }
}
