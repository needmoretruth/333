//! The backup of the home's name: shown when the name is made, and again from
//! the main screen whenever its owner wants it, with where it is kept.
//!
//! `333-nano` keeps it (`333-nano backup`), and this window asks it each time
//! the page opens. Nothing holds it after: closing the page lets go of what the
//! nano said ([`Order::Forget`]).

use super::choose;
use super::first::{ended, running};
use super::pages::{self, Page};
use super::{Cx, manual, open_state, plugins, section_explained};
use crate::catalog::{from_nano, tr};
use crate::entry::KIND;
use crate::jobs::{Job, Secret, Step};
use crate::link::Order;
use crate::ui::tokens;
use crate::ui::widgets::{self, Work, button, card, field, option, para, quiet_button, row, section};
use egui::text::LayoutJob;
use egui::{FontFamily, FontId, Id, Label, RichText, Ui};
use n333_modkit::kept::{self, Place};
use std::path::{Path, PathBuf};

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

/// After the name is made: starts the node once, says so, and shows the backup, covered,
/// and where it is kept until the user is done with it.
pub(super) fn made(ui: &mut Ui, cx: &mut Cx<'_>) {
    let Some(text) = just_made(cx) else { return };
    let (lang, t) = (cx.lang, cx.t);
    let started = started_id();
    if !open_state(ui, started) {
        ui.data_mut(|d| d.insert_temp(started, true));
        cx.orders.push(Order::Start);
    }
    super::home::stage_of(ui, cx, cx.snap.status.as_ref());
    let [title, about] = if cx.snap.offline { ["first.made.offline", "first.made.offline.about"] } else { ["first.made", "first.made.about"] };
    super::home::threshold(ui, cx, 1.0, None);
    super::first::heading(ui, cx, title, about);
    ui.add_space(6.0);
    section(ui, &t, tr(lang, "backup.title"));
    let mut chosen = None;
    card(ui, &t, |ui| {
        ui.add_space(16.0);
        para(ui, &t, tr(lang, "backup.about"));
        ui.add_space(14.0);
        // Whoever stands beside the user as they begin would have the name.
        widgets::secret(ui, &t, Id::unique("backup-made"), Some(&text), covered(lang));
        ui.add_space(14.0);
        let (words, ink) = match cx.snap.backup {
            Some(Place::Computer) => ("backup.kept.computer", t.ink),
            Some(Place::Folder) => ("backup.kept.folder", t.ink),
            Some(Place::Nowhere) | None => ("backup.kept.none", t.bad),
        };
        widgets::note(ui, RichText::new(tr(lang, words)).size(t.look.label).color(ink));
        ui.add_space(12.0);
        elsewhere(ui, cx, &text);
        ui.add_space(18.0);
    });
    ui.add_space(18.0);
    ui.allocate_ui_with_layout(egui::vec2(ui.available_width(), t.look.control), egui::Layout::right_to_left(egui::Align::Center), |ui| {
        ui.spacing_mut().item_spacing.x = 12.0;
        if button(ui, &t, tr(lang, "backup.onward"), true, true).clicked() {
            chosen = Some(true);
        }
        if quiet_button(ui, &t, tr(lang, "backup.change")).clicked() {
            chosen = Some(false);
        }
    });
    if chosen.is_some() {
        cx.orders.push(Order::Forget(KIND));
        ui.data_mut(|d| d.remove::<Result<String, String>>(elsewhere_id().with("done")));
    }
    if chosen == Some(false) {
        pages::open(ui, Page::Backup);
    }
}

fn elsewhere_id() -> Id {
    Id::unique("backup-elsewhere")
}

/// Puts `text` in a file of its own in the folder `dir`, for its owner to read; where it
/// is. A file that is there already is another one's, or this one: never written over.
fn put(dir: &Path, text: &str) -> std::io::Result<PathBuf> {
    let names = std::iter::once("333-backup.txt".to_string()).chain((2..100).map(|n| format!("333-backup-{n}.txt")));
    for at in names.map(|n| dir.join(n)) {
        match std::fs::read_to_string(&at) {
            Ok(own) if own.trim() == text => return Ok(at),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => return kept::save(&at, &format!("{text}\n")).map(|()| at),
            _ => {}
        }
    }
    Err(std::io::ErrorKind::AlreadyExists.into())
}

/// The button that saves the backup `text` in a folder the user picks too (a USB stick),
/// and under it where it went or why it did not.
fn elsewhere(ui: &mut Ui, cx: &Cx<'_>, text: &str) {
    let (lang, t, id) = (cx.lang, cx.t, elsewhere_id());
    if quiet_button(ui, &t, tr(lang, "backup.elsewhere")).clicked() {
        ui.data_mut(|d| d.remove::<Result<String, String>>(id.with("done")));
        choose::ask(ui, id, tr(lang, "backup.elsewhere"), false);
    }
    if let Some(dir) = plugins::picked(ui, id).or_else(|| plugins::written(ui, cx, id, "backup.elsewhere.hint")) {
        let done = put(Path::new(&dir), text).map(|at| at.display().to_string()).map_err(|e| e.to_string());
        ui.data_mut(|d| d.insert_temp(id.with("done"), done));
    }
    let Some(done) = ui.data(|d| d.get_temp::<Result<String, String>>(id.with("done"))) else { return };
    ui.add_space(12.0);
    match done {
        Ok(at) => widgets::stand(ui, &t, Work::Done, tr(lang, "backup.elsewhere.done"), &at, ""),
        Err(why) => widgets::stand(ui, &t, Work::Failed, tr(lang, "backup.elsewhere.failed"), &why, ""),
    };
}

/// Whether this computer keeps the backup, for the row that leads here.
pub(super) fn kept(cx: &Cx<'_>) -> (&'static str, egui::Color32) {
    let here = matches!(cx.snap.backup, Some(Place::Computer | Place::Folder));
    (tr(cx.lang, if here { "backup.here" } else { "backup.away" }), if here { cx.t.dim } else { cx.t.bad })
}

/// The user leaves the page: nothing of the backup stays in the window.
pub(super) fn close(ui: &Ui, cx: &mut Cx<'_>) {
    ui.data_mut(|d| {
        d.remove_temp::<bool>(asked());
        d.remove_temp::<String>(typed());
        d.remove::<Result<String, String>>(elsewhere_id().with("done"));
    });
    cx.orders.extend([Order::Forget(SHOW), Order::Forget(KEEP)]);
}

/// The page: the backup and where it is kept, or, where this computer does not
/// have it, a field that takes the one the user wrote down.
pub(super) fn show(ui: &mut Ui, cx: &mut Cx<'_>) {
    let (lang, t) = (cx.lang, cx.t);
    manual::under(ui, cx, "backup.title");
    let here = matches!(cx.snap.backup, Some(Place::Computer | Place::Folder));
    let text = ended(cx, SHOW).filter(|d| d.ok).and_then(|d| backup_in(&d.said));
    // Covered until it is asked for: whoever looks on would have the name.
    if here && !open_state(ui, asked()) {
        hidden(ui, cx);
        return;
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
    let mut cover = false;
    card(ui, &t, |ui| {
        code(ui, cx, &text, true);
        if here {
            ui.add_space(12.0);
            cover = quiet_button(ui, &t, tr(lang, "backup.hide")).clicked();
        }
        ui.add_space(12.0);
        elsewhere(ui, cx, &text);
        // Off this computer now, but still in front of the user.
        if !here {
            ui.add_space(12.0);
            widgets::note(ui, RichText::new(tr(lang, "backup.last")).size(t.look.label).color(t.ink));
        }
        ui.add_space(16.0);
    });
    if cover {
        close(ui, cx);
        return;
    }
    places(ui, cx, &text);
}

/// The backup covered, with the button that shows it and where it is kept.
fn hidden(ui: &mut Ui, cx: &mut Cx<'_>) {
    let (lang, t) = (cx.lang, cx.t);
    let id = Id::unique("backup-covered");
    para(ui, &t, tr(lang, "backup.about"));
    ui.add_space(16.0);
    if widgets::secret(ui, &t, id, None, covered(lang)) == Some(true) {
        ui.data_mut(|d| {
            d.insert_temp(asked(), true);
            d.remove_temp::<bool>(id);
        });
        cx.orders.push(Order::Forget(SHOW));
        cx.orders.push(job(SHOW, &["backup"], None));
    }
    ui.add_space(16.0);
    widgets::warning(ui, &t, tr(lang, "backup.look"));
    section_explained(ui, cx, /* i */ "backup.where");
    file(ui, cx);
}

fn covered(lang: crate::catalog::Lang) -> widgets::Hidden<'static> {
    widgets::Hidden { show: tr(lang, "backup.open"), hide: tr(lang, "backup.hide"), copy: (tr(lang, "copy"), tr(lang, "copied")) }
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
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;

    #[test]
    fn the_backup_is_found_in_any_language() {
        let said = "Your name: 333abc\nRun it.\n\n\nYour backup: 333backup1 qqqq wwww eeee rrrr\nWrite it down.";
        assert_eq!(backup_in(said).as_deref(), Some("333backup1 qqqq wwww eeee rrrr"));
        assert_eq!(backup_in("백업: 333backup1 qqqq wwww eeee rrrr\n적어 두세요."), Some("333backup1 qqqq wwww eeee rrrr".into()));
        assert_eq!(backup_in("no backup here"), None);
    }

    #[test]
    fn a_copy_elsewhere_writes_over_nothing() {
        let dir = std::env::temp_dir().join(format!("n333-elsewhere-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        assert_eq!(put(&dir, "a b").unwrap(), dir.join("333-backup.txt"));
        assert_eq!(put(&dir, "a b").unwrap(), dir.join("333-backup.txt"));
        assert_eq!(put(&dir, "c d").unwrap(), dir.join("333-backup-2.txt"));
        assert_eq!(std::fs::read_to_string(dir.join("333-backup.txt")).unwrap(), "a b\n");
        assert!(put(&dir.join("gone"), "a b").is_err());
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn what_the_window_types_never_shows_in_what_is_printed() {
        let o = job(KEEP, &["backup", "keep"], Some(Secret("333backup1 qqqq".into())));
        assert!(!format!("{o:?}").contains("qqqq"));
    }
}
