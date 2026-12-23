//! 333 somebody handed over: dropped on the window or chosen, checked by the
//! module, and what came of it.

use super::super::Cx;
use super::super::choose::{self, Chosen};
use super::{EXPORT, GET, Here, TAKE, find, job, refuses, runs, trouble, value, working};
use crate::catalog::{say, tr};
use crate::jobs::Done;
use crate::ui::fonts::strong;
use crate::ui::tokens;
use crate::ui::widgets::{button, edge_button, field, note, panel, para, section};
use egui::{Id, Label, RichText, Ui};

/// Checks what lies at `path` and keeps what is genuine.
fn take(cx: &mut Cx<'_>, path: &str) {
    if ![TAKE, GET, EXPORT].iter().any(|k| runs(cx, k)) {
        cx.orders.push(job(TAKE, &["take", path]));
    }
}

/// Whether the file at `path` of version `v` has something not kept here yet,
/// as its name says: one part of 333 that is here already is not offered again.
fn brings(here: &Here, v: &str, path: &str) -> bool {
    let name = path.rsplit(['/', '\\']).next().unwrap_or_default().trim_end_matches(".zip");
    let Some(rest) = name.strip_prefix("333-").and_then(|n| n.strip_prefix(v)?.strip_prefix('-')) else { return true };
    here.choice(rest).and_then(|c| c.has.as_ref()).is_none_or(|(of, _, lack)| of != v || *lack > 0)
}

/// A newer 333 than any known here, on a drive that is plugged in: its version
/// and path.
fn lying(cx: &Cx<'_>, here: &Here) -> Option<(String, String)> {
    let known = here.choice("all").and_then(|c| c.has.as_ref()).map(|(v, _, lack)| (v.clone(), *lack == 0));
    // What this window just wrote there is nobody else's.
    let ours = find(cx, EXPORT).and_then(|j| value(&j.said, "gave").or_else(|| value(&j.said, "there"))).unwrap_or_default();
    here.found
        .iter()
        .filter(|(v, p)| p != ours && brings(here, v, p))
        .find(|(v, _)| known.as_ref().is_none_or(|(k, whole)| n333_modkit::manifest::newer(v, k) || (!whole && v == k)))
        .cloned()
}

/// The panel things are dropped on.
pub(super) fn show(ui: &mut Ui, cx: &mut Cx<'_>, here: &Here) {
    let (lang, t) = (cx.lang, cx.t);
    if let Some(p) = choose::dropped(ui) {
        take(cx, &p);
    }
    let (ask_id, by_hand_id) = (Id::unique("share-take-ask"), Id::unique("share-take-by-hand"));
    let mut by_hand: bool = ui.data(|d| d.get_temp(by_hand_id)).unwrap_or(false);
    match choose::answer(ui, ask_id) {
        Some(Chosen::Path(p)) => take(cx, &p),
        Some(Chosen::NoWindow) => by_hand = true,
        Some(Chosen::Nothing) | None => {}
    }
    section(ui, &t, tr(lang, "share.given"));
    let found = lying(cx, here);
    let shown = panel(ui, &t, |ui| {
        if runs(cx, TAKE) {
            working(ui, cx, TAKE);
            return ui.min_rect();
        }
        if let Some(j) = find(cx, TAKE).cloned() {
            came(ui, cx, &j);
            ui.add_space(20.0);
        }
        if let Some((v, path)) = &found {
            on_a_drive(ui, cx, v, path);
        }
        let about = match (choose::held_over(ui), choose::takes_a_drop()) {
            (true, _) => "share.given.drop",
            (_, true) => "share.given.about",
            _ => "share.given.choose",
        };
        note(ui, RichText::new(tr(lang, about)).size(tokens::TEXT).color(t.ink));
        ui.add_space(4.0);
        para(ui, &t, tr(lang, "share.take.about"));
        ui.add_space(16.0);
        pick(ui, cx, ask_id);
        if by_hand {
            ui.add_space(14.0);
            typed(ui, cx);
        } else {
            ui.add_space(6.0);
            by_hand = edge_button(ui, &t, tr(lang, "share.by_hand")).clicked();
        }
        ui.min_rect()
    });
    if choose::held_over(ui) {
        let round = egui::CornerRadius::same(tokens::RADIUS_CARD);
        ui.painter().rect_stroke(shown.expand(f32::from(tokens::CARD_X)), round, egui::Stroke::new(2.0, t.seal), egui::StrokeKind::Inside);
    }
    ui.data_mut(|d| d.insert_temp(by_hand_id, by_hand));
}

/// A copy found on a drive, and the button that takes it.
fn on_a_drive(ui: &mut Ui, cx: &mut Cx<'_>, version: &str, path: &str) {
    let (lang, t) = (cx.lang, cx.t);
    note(ui, RichText::new(say(lang, "share.found", &[version])).size(tokens::TEXT).color(t.ink));
    ui.add_space(4.0);
    para(ui, &t, path);
    ui.add_space(12.0);
    if button(ui, &t, tr(lang, "share.take"), false, true).clicked() {
        take(cx, path);
    }
    ui.add_space(20.0);
}

/// The buttons that open the system's window for a file or a folder.
fn pick(ui: &mut Ui, cx: &Cx<'_>, ask_id: Id) {
    let (lang, t) = (cx.lang, cx.t);
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing = egui::vec2(12.0, 10.0);
        if button(ui, &t, tr(lang, "share.choose.file"), false, true).clicked() {
            choose::ask(ui, ask_id, tr(lang, "share.choose.file"), true);
        }
        if button(ui, &t, tr(lang, "share.choose"), false, true).clicked() {
            choose::ask(ui, ask_id, tr(lang, "share.choose"), false);
        }
    });
}

/// What the last one handed over turned out to be.
fn came(ui: &mut Ui, cx: &Cx<'_>, j: &Done) {
    let (lang, t) = (cx.lang, cx.t);
    let head = |ui: &mut Ui, text: &str, colour| {
        ui.add(Label::new(RichText::new(text).family(strong()).size(tokens::SECTION).color(colour)).wrap());
    };
    if !j.ok {
        if refuses(&j.said) {
            head(ui, tr(lang, "share.stop"), t.bad);
            ui.add_space(6.0);
            para(ui, &t, tr(lang, "share.stop.now"));
            ui.add_space(6.0);
        }
        // Not checked is not wrong.
        let open = value(&j.said, "trouble").is_some_and(|r| r.starts_with("unproven") || r.starts_with("no-list"));
        ui.add(Label::new(RichText::new(trouble(cx, &j.said, false)).size(tokens::LABEL).color(if open { t.ink } else { t.bad })).wrap());
        return;
    }
    let version = |key: &str| value(&j.said, key).map(|v| v.split(' ').next().unwrap_or_default().to_string());
    let lines = |key: &str| j.said.lines().filter_map(|l| l.strip_prefix(key)?.strip_prefix(' ')).collect::<Vec<_>>().join(", ");
    if let Some(v) = version("took") {
        head(ui, &say(lang, "share.took", &[&v]), t.ink);
        ui.add_space(6.0);
        para(ui, &t, tr(lang, "share.took.about"));
    } else if let Some(v) = version("newer") {
        head(ui, &say(lang, "share.took.had", &[&v]), t.ink);
    }
    for key in ["changed", "planted", "unproven", "unlisted"] {
        let what = lines(key);
        if !what.is_empty() {
            ui.add_space(8.0);
            let colour = if key.starts_with("un") { t.dim } else { t.bad };
            ui.add(Label::new(RichText::new(say(lang, &format!("share.took.{key}"), &[&what])).size(tokens::LABEL).color(colour)).wrap());
        }
    }
    if let Some(n) = version("own") {
        ui.add_space(8.0);
        para(ui, &t, &say(lang, "share.took.own", &[&n]));
    }
}

/// A field for the path of what somebody gave, and the button that takes it.
fn typed(ui: &mut Ui, cx: &mut Cx<'_>) {
    let (lang, t) = (cx.lang, cx.t);
    let id = Id::unique("share-take-path");
    let mut path: String = ui.data(|d| d.get_temp(id)).unwrap_or_default();
    field(ui, &t, &mut path, tr(lang, "share.path.given"), ui.available_width(), 1);
    ui.add_space(8.0);
    if button(ui, &t, tr(lang, "share.take"), false, !path.trim().is_empty()).clicked() {
        take(cx, path.trim());
        path = String::new();
    }
    ui.data_mut(|d| d.insert_temp(id, path));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_part_that_is_here_already_is_not_offered_again() {
        let h = Here::read("choice linux 0.333.2 9 0\nchoice mac 0.333.2 9 9\nchoice all 0.333.2 90 80\n");
        assert!(!brings(&h, "0.333.2", "/media/u/K/333-0.333.2-linux.zip"));
        for (v, name) in [("0.333.2", "333-0.333.2-mac.zip"), ("0.333.2", "333-0.333.2.zip"), ("0.333.3", "333-0.333.3-linux.zip"), ("0.333.2", "gift.zip")] {
            assert!(brings(&h, v, &format!("E:\\{name}")), "{name}");
        }
    }
}
