//! The numbers a file is compared by, and what this computer keeps to hand on.

use super::super::Cx;
use super::{EXPORT, FORGET, GET, Here, NUMBERS, TAKE, failed, find, job, runs, size, working};
use crate::catalog::{say, tr};
use crate::ui::fonts::strong;
use crate::ui::widgets::{button, choice, danger_button, note, panel, para, picker, quiet_button, section};
use egui::{FontId, Id, Label, RichText, Ui};

/// The files a person may have been given: their catalogue key, and how the
/// name the module says for them ends.
pub(super) const SYSTEMS: [(&str, &str); 8] = [
    ("share.number.windows", "-setup.exe"),
    ("share.number.mac", "-macos-aarch64.dmg"),
    ("share.number.mac_intel", "-macos-x86_64.dmg"),
    ("share.number.ubuntu", "_amd64.deb"),
    ("share.number.fedora", ".rpm"),
    ("share.number.arch", ".pkg.tar.zst"),
    ("share.number.nano", "-x86_64-linux"),
    ("share.number.nano_arm", "-aarch64-linux"),
];

/// The number of an installer in lines of sixteen, in fours.
fn in_lines(hex: &str) -> String {
    let fours: Vec<&str> = (0..hex.len()).step_by(4).filter_map(|i| hex.get(i..(i + 4).min(hex.len()))).collect();
    fours.chunks(4).map(|l| l.join(" ")).collect::<Vec<_>>().join("\n")
}

/// The numbers this 333 knows, for somebody to compare theirs with.
pub(super) fn numbers(ui: &mut Ui, cx: &mut Cx<'_>, here: &Here) {
    let (lang, t) = (cx.lang, cx.t);
    let Some((version, ..)) = here.choice("all").and_then(|c| c.has.clone()) else { return };
    // Asked again when another release is the newest known.
    let id = Id::unique("share-numbers-of");
    let of: String = ui.data(|d| d.get_temp(id)).unwrap_or_default();
    if of != version && !runs(cx, NUMBERS) {
        ui.data_mut(|d| d.insert_temp(id, version.clone()));
        cx.orders.push(job(NUMBERS, &["numbers"]));
    }
    let said = find(cx, NUMBERS).map(|j| j.said.clone()).unwrap_or_default();
    let all: Vec<(&str, &str)> = said.lines().filter_map(|l| l.strip_prefix("number ")?.split_once(' ')).collect();
    let has = |end: &str| all.iter().find(|(name, _)| name.ends_with(end)).copied();
    if all.is_empty() {
        return;
    }
    section(ui, &t, tr(lang, "share.number"));
    para(ui, &t, tr(lang, "share.number.about"));
    ui.add_space(12.0);
    let (pick_id, open_id) = (Id::unique("share-system"), Id::unique("share-system-open"));
    let mut pick: usize = ui.data(|d| d.get_temp(pick_id)).unwrap_or(0);
    let mut open: bool = ui.data(|d| d.get_temp(open_id)).unwrap_or(false);
    let (key, end) = SYSTEMS.get(pick).copied().unwrap_or(("", ""));
    if picker(ui, &t, tr(lang, key), ui.available_width(), open).clicked() {
        open = !open;
    }
    if open {
        ui.add_space(4.0);
        for (i, (key, end)) in SYSTEMS.iter().enumerate() {
            if has(end).is_some() && choice(ui, &t, tr(lang, key), "", i == pick).clicked() {
                (pick, open) = (i, false);
            }
        }
    }
    ui.data_mut(|d| {
        d.insert_temp(pick_id, pick);
        d.insert_temp(open_id, open);
    });
    if let Some((name, hex)) = has(end) {
        // As the command START-HERE gives there writes it.
        let hex = if end.ends_with(".exe") { hex.to_ascii_uppercase() } else { hex.to_string() };
        ui.add_space(12.0);
        panel(ui, &t, |ui| {
            ui.add(Label::new(RichText::new(in_lines(&hex)).font(FontId::monospace(18.0)).line_height(Some(28.0)).color(t.ink)));
            ui.add_space(8.0);
            note(ui, RichText::new(format!("333 {version}, {name}")).size(t.look.meta).color(t.dim));
        });
    }
}

/// What is kept: all of it for later, and deleting it.
pub(super) fn show(ui: &mut Ui, cx: &mut Cx<'_>, here: &Here) {
    let (lang, t) = (cx.lang, cx.t);
    section(ui, &t, tr(lang, "share.kept"));
    if runs(cx, GET) {
        panel(ui, &t, |ui| working(ui, cx, GET));
        return;
    }
    let all = here.choice("all").and_then(|c| c.has.as_ref());
    let whole = all.is_some_and(|(_, _, lack)| *lack == 0);
    let text = match &here.copy {
        Some(v) => say(lang, "share.kept.all", &[v, &size(lang, here.keeps)]),
        None if here.keeps > 0 => say(lang, "share.kept.some", &[&size(lang, here.keeps)]),
        None => tr(lang, "share.kept.none").to_string(),
    };
    para(ui, &t, &text);
    let busy = [EXPORT, TAKE, FORGET].iter().any(|k| runs(cx, k));
    if !whole {
        ui.add_space(10.0);
        let text = all.map_or_else(|| tr(lang, "share.get").to_string(), |(_, bytes, _)| say(lang, "share.get.size", &[&size(lang, *bytes)]));
        if button(ui, &t, &text, false, !busy).clicked() {
            cx.orders.push(job(GET, &["get"]));
        }
    }
    failed(ui, cx, GET);
    if here.keeps > 0 {
        delete(ui, cx, here.keeps, busy);
    }
    ui.add_space(8.0);
}

/// Deleting what is kept: asked first, with what goes and what stays.
fn delete(ui: &mut Ui, cx: &mut Cx<'_>, bytes: u64, busy: bool) {
    let (lang, t) = (cx.lang, cx.t);
    let id = Id::unique("share-delete");
    let mut asking: bool = ui.data(|d| d.get_temp(id)).unwrap_or(false);
    ui.add_space(8.0);
    if asking {
        panel(ui, &t, |ui| {
            note(ui, RichText::new(say(lang, "share.forget.sure", &[&size(lang, bytes)])).family(strong()).size(t.look.section).color(t.ink));
            ui.add_space(6.0);
            para(ui, &t, tr(lang, "share.forget.about"));
            ui.add_space(16.0);
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing = egui::vec2(12.0, 10.0);
                if danger_button(ui, &t, tr(lang, "share.forget"), !busy).clicked() {
                    cx.orders.push(job(FORGET, &["forget"]));
                    asking = false;
                }
                if button(ui, &t, tr(lang, "share.forget.no"), false, true).clicked() {
                    asking = false;
                }
            });
        });
    } else {
        asking = quiet_button(ui, &t, tr(lang, "share.forget")).clicked();
    }
    ui.data_mut(|d| d.insert_temp(id, asking));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_number_stands_in_four_lines() {
        assert_eq!(in_lines(&"0123456789abcdef".repeat(4)), ["0123 4567 89ab cdef"; 4].join("\n"));
    }
}
