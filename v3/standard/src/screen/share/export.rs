//! Choosing whom the file is for and where it goes, and making it.

use super::super::Cx;
use super::super::choose::{self, Chosen};
use super::{EXPORT, GET, Here, TAKE, failed, find, job, runs, size, value, working};
use crate::catalog::{say, tr};
use crate::ui::fonts::strong;
use crate::ui::widgets::{self, button, field, note, option_beside, panel, para, section, segments};
use egui::{Id, Label, RichText, Ui};
use std::sync::LazyLock;

/// What can be handed on, by the module's words.
pub(super) const WORDS: [&str; 6] = ["same", "windows", "mac", "linux", "nano", "all"];

/// The kinds of computer the app itself is made for.
pub(super) const SYSTEMS: [&str; 5] = ["x86_64-linux", "aarch64-linux", "x86_64-windows", "aarch64-macos", "x86_64-macos"];

/// The kind of this one.
static THIS: LazyLock<String> = LazyLock::new(|| format!("{}-{}", std::env::consts::ARCH, std::env::consts::OS));

/// The kinds of computer, the places, and the button.
pub(super) fn show(ui: &mut Ui, cx: &mut Cx<'_>, here: &Here) {
    let (lang, t) = (cx.lang, cx.t);
    if runs(cx, EXPORT) {
        ui.add_space(t.look.gap_card);
        panel(ui, &t, |ui| working(ui, cx, EXPORT));
        return;
    }
    if done(ui, cx) {
        return;
    }
    section(ui, &t, tr(lang, "share.who"));
    let word = whom(ui, cx, here);
    section(ui, &t, tr(lang, "share.where"));
    let into = place(ui, cx, here);
    let zip_id = Id::unique("share-folder");
    let mut folder: bool = ui.data(|d| d.get_temp(zip_id)).unwrap_or(false);
    let mut go = false;
    ui.add_space(8.0);
    widgets::row(
        ui,
        t.look.control,
        |ui| {
            if let Some(f) = segments(ui, &t, zip_id.with("choice"), &[(false, tr(lang, "share.as.zip")), (true, tr(lang, "share.as.folder"))], folder) {
                folder = f;
            }
        },
        |ui| go = button(ui, &t, tr(lang, "share.export"), true, !into.is_empty() && !runs(cx, GET) && !runs(cx, TAKE)).clicked(),
    );
    ui.data_mut(|d| d.insert_temp(zip_id, folder));
    failed(ui, cx, EXPORT);
    if go {
        super::super::pages::to_top(ui);
        let words = ["export", word, into.as_str(), "--folder"];
        cx.orders.push(job(EXPORT, if folder { &words } else { &words[..3] }));
    }
}

/// The computer the file is for: the word picked.
fn whom(ui: &mut Ui, cx: &Cx<'_>, here: &Here) -> &'static str {
    let (lang, t) = (cx.lang, cx.t);
    let id = Id::unique("share-whom");
    let same = here.choice("same").is_some_and(|c| c.has.is_some());
    let mut picked: &'static str = ui.data(|d| d.get_temp(id)).unwrap_or("same");
    if picked == "same" && !same {
        picked = "windows";
    }
    for w in WORDS.into_iter().filter(|w| *w != "same" || same) {
        let mut about = tr(lang, &format!("share.for.{w}.about")).to_string();
        // An app for one kind of Mac does not run on every Mac: said by name.
        if w == "same" && SYSTEMS.contains(&THIS.as_str()) {
            about = format!("{} · {about}", tr(lang, &format!("share.system.{}", THIS.as_str())));
        }
        let more = match here.choice(w).and_then(|c| c.has.as_ref()) {
            Some((_, 0, _)) => String::new(),
            Some((_, all, _)) if w == "same" => say(lang, "share.about.size", &[&size(lang, *all)]),
            Some((_, all, 0)) => say(lang, "share.here", &[&size(lang, *all)]),
            Some((_, all, _)) => say(lang, "share.fetch", &[&size(lang, *all)]),
            None => tr(lang, "share.fetch.some").to_string(),
        };
        if option_beside(ui, &t, tr(lang, &format!("share.for.{w}")), &about, &more, picked == w).clicked() {
            picked = w;
        }
        ui.add_space(8.0);
    }
    ui.data_mut(|d| d.insert_temp(id, picked));
    picked
}

/// The folder picked to save in; empty while none is.
fn place(ui: &mut Ui, cx: &Cx<'_>, here: &Here) -> String {
    let (lang, t) = (cx.lang, cx.t);
    let picked_id = Id::unique("share-place");
    let mut picked: Option<String> = ui.data(|d| d.get_temp(picked_id)).unwrap_or_default();
    // Nothing picked yet, or the drive was pulled out: the downloads folder.
    let places = here.shown();
    if picked.as_ref().is_none_or(|p| !p.is_empty() && !places.iter().any(|h| h.path == *p)) {
        picked = places.first().map(|p| p.path.clone());
    }
    for p in places {
        let name = match p.kind.as_str() {
            "drive" => p.path.trim_end_matches(['/', '\\']).rsplit(['/', '\\']).next().unwrap_or(&p.path).to_string(),
            k => tr(lang, &format!("share.place.{k}")).to_string(),
        };
        let free = p.free.map(|f| say(lang, "share.free", &[&size(lang, f)])).unwrap_or_default();
        let beside = if p.kind == "drive" { format!("{} {free}", tr(lang, "share.place.drive")) } else { free };
        if option_beside(ui, &t, &name, "", beside.trim(), picked.as_deref() == Some(p.path.as_str())).clicked() {
            picked = Some(p.path.clone());
        }
        ui.add_space(8.0);
    }
    let path = another(ui, cx, &mut picked);
    ui.add_space(8.0);
    let into = if picked.as_deref() == Some("") { path.trim().to_string() } else { picked.clone().unwrap_or_default() };
    ui.data_mut(|d| d.insert_temp(picked_id, picked));
    into
}

/// The place that is none of those listed (`picked` empty): a folder chosen in
/// the system's window, or written where there is none. Returns its path.
fn another(ui: &mut Ui, cx: &Cx<'_>, picked: &mut Option<String>) -> String {
    let (lang, t) = (cx.lang, cx.t);
    let ask_id = Id::unique("share-export-ask");
    let mut path: String = ui.data(|d| d.get_temp(Id::unique("share-path"))).unwrap_or_default();
    let mut by_hand: bool = ui.data(|d| d.get_temp(ask_id.with("by-hand"))).unwrap_or(false);
    match choose::answer(ui, ask_id) {
        Some(Chosen::Path(p)) => (path, *picked) = (p, Some(String::new())),
        Some(Chosen::NoWindow) => (by_hand, *picked) = (true, Some(String::new())),
        Some(Chosen::Nothing) | None => {}
    }
    let other = picked.as_deref() == Some("");
    let about = if by_hand { "" } else { path.trim() };
    // Pressed again it asks again: another folder may be meant.
    if option_beside(ui, &t, tr(lang, "share.other"), about, tr(lang, "share.other.about"), other).clicked() {
        if by_hand || !path.trim().is_empty() {
            *picked = Some(String::new());
        }
        if !by_hand && (other || path.trim().is_empty()) {
            choose::ask(ui, ask_id, tr(lang, "share.other.about"), false);
        }
    }
    if other && by_hand {
        ui.add_space(8.0);
        field(ui, &t, &mut path, tr(lang, "share.path"), ui.available_width(), 1);
    }
    ui.data_mut(|d| {
        d.insert_temp(Id::unique("share-path"), path.clone());
        d.insert_temp(ask_id.with("by-hand"), by_hand);
    });
    path
}

/// What the last export made, until another is wanted; `true` while it shows.
fn done(ui: &mut Ui, cx: &Cx<'_>) -> bool {
    let (lang, t) = (cx.lang, cx.t);
    let Some(j) = find(cx, EXPORT).filter(|j| j.ok).cloned() else { return false };
    let id = Id::unique("share-export-seen");
    if ui.data(|d| d.get_temp::<u64>(id)).unwrap_or(0) == j.run {
        return false;
    }
    let gave = value(&j.said, "gave");
    let path = gave.or_else(|| value(&j.said, "there")).unwrap_or_default().to_string();
    let bytes = value(&j.said, "size").and_then(|n| n.parse().ok()).unwrap_or(0);
    ui.add_space(t.look.gap_card);
    panel(ui, &t, |ui| {
        note(ui, RichText::new(tr(lang, if gave.is_some() { "share.done" } else { "share.there" })).family(strong()).size(t.look.section).color(t.ink));
        ui.add_space(8.0);
        let at = std::path::Path::new(&path);
        let part = |p: Option<&std::ffi::OsStr>| p.unwrap_or_default().to_string_lossy().into_owned();
        ui.add(Label::new(RichText::new(part(at.file_name())).size(t.look.text).color(t.ink)).wrap());
        ui.add_space(2.0);
        para(ui, &t, &format!("{} · {}", size(lang, bytes), part(at.parent().map(std::path::Path::as_os_str))));
        ui.add_space(12.0);
        para(ui, &t, tr(lang, if path.ends_with(".zip") { "share.done.zip" } else { "share.done.folder" }));
        if let Some(v) = value(&j.said, "older") {
            ui.add_space(8.0);
            para(ui, &t, &say(lang, "share.older", &[v]));
        }
        if value(&j.said, "proof") == Some("open") {
            ui.add_space(8.0);
            para(ui, &t, tr(lang, "share.open.proof"));
        }
        ui.add_space(16.0);
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing.x = 12.0;
            if let Some(folder) = at.parent().filter(|_| choose::can_show())
                && button(ui, &t, tr(lang, "share.reveal"), false, true).clicked()
            {
                choose::show(folder);
            }
            if button(ui, &t, tr(lang, "share.again"), false, true).clicked() {
                ui.data_mut(|d| d.insert_temp(id, j.run));
                super::super::pages::to_top(ui);
            }
        });
    });
    true
}
