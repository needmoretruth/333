//! The backup of the home's name: shown when the name is made, and again from
//! the main screen whenever its owner wants it, with where it is kept.
//!
//! `333-nano` keeps it (`333-nano backup`), and this window asks it each time
//! the page opens. Nothing holds it after: closing the page lets go of what the
//! nano said ([`Order::Forget`]).

use super::first::{ended, running};
use super::pages::{self, Page};
use super::{Cx, manual, named, open_state, section_explained};
use crate::catalog::{from_nano, tr};
use crate::entry::KIND;
use crate::jobs::{Job, Secret, Step};
use crate::link::Order;
use crate::ui::fonts::strong;
use crate::ui::tokens;
use crate::ui::widgets::{self, button, card, field, option, para, row, section};
use egui::text::LayoutJob;
use egui::{FontFamily, FontId, Id, Label, RichText, Ui};
use n333_modkit::kept::Place;

/// The job that reads the backup.
const SHOW: &str = "backup";
/// The job that keeps it, or keeps it elsewhere.
const KEEP: &str = "backup-keep";
/// The job that lists the names whose backup this computer has.
pub(super) const LIST: &str = "backup-list";

/// The backup in what the nano said: from `333backup1` to the end of its line
/// (groups of four), whatever language the rest is in.
fn backup_in(said: &str) -> Option<String> {
    let at = said.find("333backup1")?;
    let line = said.get(at..)?.lines().next()?.trim();
    Some(line.to_string()).filter(|l| l.len() > 20)
}

fn job(kind: &str, words: &[&str], input: Option<Secret>) -> Order {
    let step = Step::Nano(words.iter().map(|w| (*w).to_string()).collect());
    Order::Job(Job { kind: kind.into(), steps: vec![step], after: Vec::new(), env: Vec::new(), input, held: false })
}

/// Asks for the names whose backup this computer has.
pub(super) fn list() -> Order {
    job(LIST, &["backup", "list"], None)
}

/// Whether the node was started after its name was made.
pub(super) fn started_id() -> Id {
    Id::unique("first-started")
}

/// Whether the backup was asked for since the page opened.
fn asked() -> Id {
    Id::unique("backup-asked")
}

fn typed() -> Id {
    Id::unique("backup-typed")
}

/// The code, a button that copies it (`main`, the card's first button), and what
/// it is for.
fn code(ui: &mut Ui, cx: &Cx<'_>, code: &str, main: bool) {
    let (lang, t) = (cx.lang, cx.t);
    ui.add_space(16.0);
    ui.add(Label::new(RichText::new(code).family(FontFamily::Monospace).size(17.0).color(t.ink)).wrap());
    ui.add_space(12.0);
    widgets::copy_by(ui, code, (tr(lang, "copy"), tr(lang, "copied")), |ui, text| button(ui, &t, text, main, true));
    ui.add_space(12.0);
    para(ui, &t, tr(lang, "backup.about"));
}

/// The backup of a name made in this window, until the user is done with it.
fn just_made(cx: &Cx<'_>) -> Option<String> {
    ended(cx, KIND).filter(|d| d.ok).and_then(|d| backup_in(&d.said))
}

/// Whether the backup of a name just made is still to be seen.
pub(super) fn fresh(cx: &Cx<'_>) -> bool {
    just_made(cx).is_some()
}

/// After the name is made: starts the node once, and shows the backup and where
/// it is kept until the user is done with it.
pub(super) fn made(ui: &mut Ui, cx: &mut Cx<'_>) {
    let Some(text) = just_made(cx) else { return };
    let (lang, t) = (cx.lang, cx.t);
    let started = started_id();
    if !open_state(ui, started) {
        ui.data_mut(|d| d.insert_temp(started, true));
        cx.orders.push(Order::Start);
    }
    section(ui, &t, tr(lang, "backup.title"));
    let mut chosen = None;
    card(ui, &t, |ui| {
        code(ui, cx, &text, false);
        ui.add_space(12.0);
        let (words, ink) = match cx.snap.backup {
            Some(Place::Computer) => ("backup.kept.computer", t.ink),
            Some(Place::Folder) => ("backup.kept.folder", t.ink),
            Some(Place::Nowhere) | None => ("backup.kept.none", t.bad),
        };
        widgets::note(ui, RichText::new(tr(lang, words)).size(t.look.label).color(ink));
        ui.add_space(12.0);
        chosen = widgets::choices(ui, &t, Some(tr(lang, "backup.done")), tr(lang, "backup.change"));
        ui.add_space(16.0);
    });
    if chosen.is_some() {
        cx.orders.push(Order::Forget(KIND));
    }
    if chosen == Some(false) {
        pages::open(ui, Page::Backup);
    }
}

/// The way to the page, the last row of the name's card.
pub(super) fn door(ui: &mut Ui, cx: &Cx<'_>) {
    let (lang, t) = (cx.lang, cx.t);
    if !cx.snap.has_identity || just_made(cx).is_some() {
        return;
    }
    widgets::divider(ui, &t);
    let pressed = row(
        ui,
        t.look.row,
        |ui| {
            named(ui, cx, /* i */ "backup.title", RichText::new(tr(lang, "backup.title")).size(t.look.text));
        },
        |ui| widgets::quiet_button(ui, &t, tr(lang, "backup.open")).clicked(),
    );
    if pressed {
        pages::open(ui, Page::Backup);
    }
    manual::under(ui, cx, "backup.title");
}

/// The user leaves the page: nothing of the backup stays in the window.
pub(super) fn close(ui: &Ui, cx: &mut Cx<'_>) {
    ui.data_mut(|d| {
        d.remove_temp::<bool>(asked());
        d.remove_temp::<String>(typed());
    });
    cx.orders.extend([Order::Forget(SHOW), Order::Forget(KEEP)]);
}

/// The page: the backup and where it is kept, or, where this computer does not
/// have it, a field that takes the one the user wrote down.
pub(super) fn show(ui: &mut Ui, cx: &mut Cx<'_>) {
    let (lang, t) = (cx.lang, cx.t);
    let title = RichText::new(tr(lang, "backup.title")).family(strong()).size(t.look.hero).color(t.ink);
    // A look with larger names needs more than the window's own row.
    let tall = 30.0_f32.max(ui.fonts_mut(|f| f.row_height(&egui::FontId::new(t.look.hero, strong()))));
    row(ui, tall, |ui| named(ui, cx, "backup.title", title), |_| ());
    ui.add_space(16.0);
    manual::under(ui, cx, "backup.title");
    let here = matches!(cx.snap.backup, Some(Place::Computer | Place::Folder));
    let text = ended(cx, SHOW).filter(|d| d.ok).and_then(|d| backup_in(&d.said));
    if here && ended(cx, SHOW).is_none() && !running(cx, SHOW) && !open_state(ui, asked()) {
        ui.data_mut(|d| d.insert_temp(asked(), true));
        cx.orders.push(job(SHOW, &["backup"], None));
    }
    let Some(text) = text else {
        if here && ended(cx, SHOW).is_none() {
            card(ui, &t, |ui| {
                ui.add_space(16.0);
                para(ui, &t, tr(lang, "backup.opening"));
                ui.add_space(16.0);
            });
            return;
        }
        missing(ui, cx, here);
        return;
    };
    // Taken: a wrong one stays in the field to be corrected.
    ui.data_mut(|d| d.remove_temp::<String>(typed()));
    card(ui, &t, |ui| {
        code(ui, cx, &text, true);
        // Off this computer now, but still in front of the user.
        if !here {
            ui.add_space(12.0);
            widgets::note(ui, RichText::new(tr(lang, "backup.last")).size(t.look.label).color(t.ink));
        }
        ui.add_space(16.0);
    });
    places(ui, cx, &text);
}

/// The places to keep it, the one it is in picked.
fn places(ui: &mut Ui, cx: &mut Cx<'_>, text: &str) {
    let (lang, t) = (cx.lang, cx.t);
    section_explained(ui, cx, /* i */ "backup.where");
    file(ui, cx);
    let now = cx.snap.backup.unwrap_or(Place::Nowhere);
    let busy = running(cx, KEEP);
    for (place, name, about) in [
        (Place::Computer, "backup.computer", "backup.computer.about"),
        (Place::Folder, "backup.folder", "backup.folder.about"),
        (Place::Nowhere, "backup.nowhere", "backup.nowhere.about"),
    ] {
        if option(ui, &t, tr(lang, name), tr(lang, about), now == place).clicked() && now != place && !busy {
            // The nano has it wherever it is kept; kept nowhere, it takes it
            // from the page.
            let input = (now == Place::Nowhere).then(|| Secret(text.to_string()));
            cx.orders.push(job(KEEP, &["backup", "keep", place.word()], input));
        }
        ui.add_space(tokens::GAP);
    }
    failed(ui, cx, KEEP);
}

/// The file it is in, whole, with a button that copies where that is.
fn file(ui: &mut Ui, cx: &Cx<'_>) {
    let (lang, t) = (cx.lang, cx.t);
    let Some(at) = cx.snap.backup_file.as_ref().map(|p| p.display().to_string()) else { return };
    card(ui, &t, |ui| {
        ui.add_space(6.0);
        row(
            ui,
            t.look.control,
            |ui| {
                widgets::line(ui, RichText::new(tr(lang, "backup.file")).size(t.look.text));
            },
            |ui| widgets::copy(ui, &t, &at, (tr(lang, "copy"), tr(lang, "copied"))),
        );
        // Broken where a line is full: a path has no words to keep whole.
        let mut job = LayoutJob::simple(at.clone(), FontId::monospace(t.look.meta), t.dim, ui.available_width());
        job.wrap.break_anywhere = true;
        ui.add(Label::new(job));
        ui.add_space(16.0);
    });
    ui.add_space(tokens::GAP);
}

/// Why the job of kind `kind` failed, if it did.
fn failed(ui: &mut Ui, cx: &Cx<'_>, kind: &str) {
    if let Some(d) = ended(cx, kind).filter(|d| !d.ok) {
        ui.add_space(8.0);
        ui.add(Label::new(RichText::new(from_nano(cx.lang, &d.said)).size(cx.t.look.meta).color(cx.t.bad)).wrap());
    }
}

/// This computer does not have the backup, or (`here`) could not read it: what
/// the user wrote down goes in, checked against the name before it is kept.
fn missing(ui: &mut Ui, cx: &mut Cx<'_>, here: bool) {
    let (lang, t) = (cx.lang, cx.t);
    let busy = running(cx, KEEP);
    let mut text = ui.data(|d| d.get_temp::<String>(typed())).unwrap_or_default();
    let whole = text.contains("333backup1");
    let (mut go, mut again) = (false, false);
    card(ui, &t, |ui| {
        ui.add_space(16.0);
        if here {
            failed(ui, cx, SHOW);
            ui.add_space(12.0);
            again = button(ui, &t, tr(lang, "backup.again"), false, true).clicked();
            ui.add_space(16.0);
        }
        // Why it is not here says what to do as well.
        if !here {
            para(ui, &t, tr(lang, "backup.missing"));
            ui.add_space(12.0);
        }
        go = row(
            ui,
            t.look.control,
            |ui| {
                field(ui, &t, &mut text, "333backup1 ...", ui.available_width(), 1);
            },
            |ui| button(ui, &t, tr(lang, "backup.keep"), true, whole && !busy).clicked(),
        );
        failed(ui, cx, KEEP);
        ui.add_space(16.0);
    });
    if again || go {
        // Read again once it is kept.
        cx.orders.push(Order::Forget(SHOW));
        ui.data_mut(|d| d.remove_temp::<bool>(asked()));
    }
    if go {
        cx.orders.push(job(KEEP, &["backup", "keep"], Some(Secret(text.clone()))));
    }
    ui.data_mut(|d| d.insert_temp(typed(), text));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_backup_is_found_in_any_language() {
        let said = "Your name: 3331abc\nRun it.\n\n\nYour backup: 333backup1 qqqq wwww eeee rrrr\nWrite it down.";
        assert_eq!(backup_in(said).as_deref(), Some("333backup1 qqqq wwww eeee rrrr"));
        assert_eq!(backup_in("백업: 333backup1 qqqq wwww eeee rrrr\n적어 두세요."), Some("333backup1 qqqq wwww eeee rrrr".into()));
        assert_eq!(backup_in("no backup here"), None);
    }

    #[test]
    fn what_the_window_types_never_shows_in_what_is_printed() {
        let o = job(KEEP, &["backup", "keep"], Some(Secret("333backup1 qqqq".into())));
        assert!(!format!("{o:?}").contains("qqqq"));
    }
}
