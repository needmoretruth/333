//! Two rows of the modules card beyond the switches: the archive's mode (half
//! or full) under its row while it is on, and at the card's end in expert mode adding a module,
//! by name from a module source (its address and key) or from a signed file.

use super::{Cx, explained};
use crate::catalog::tr;
use crate::jobs::{Job, Step};
use crate::link::Order;
use crate::modules::ARCHIVE_MODES;
use crate::ui::tokens;
use crate::ui::widgets::{button, field, segments};
use egui::{Id, RichText, Ui};

/// The archive's mode row, while the archive is carried.
pub(super) fn archive_mode(ui: &mut Ui, cx: &mut Cx<'_>) {
    let (lang, t) = (cx.lang, cx.t);
    let now = cx.snap.settings.modules.iter().find(|(k, _)| k == "mod.archive.mode").map_or("", |(_, v)| v.as_str());
    let current = ARCHIVE_MODES.iter().position(|(m, _)| *m == now).unwrap_or(usize::MAX);
    let items: Vec<(usize, &str)> = ARCHIVE_MODES.iter().enumerate().map(|(i, (_, key))| (i, tr(lang, key))).collect();
    let picked = explained(ui, cx, /* i */ "mod.archive.mode", tr(lang, "mod.archive.mode"), tr(lang, "mod.archive.mode.about"), |ui| {
        segments(ui, &t, Id::unique("archive-mode"), &items, current)
    });
    if let Some((mode, _)) = picked.and_then(|i| ARCHIVE_MODES.get(i)) {
        cx.orders.push(Order::Set("archive".into(), "mode".into(), vec![(*mode).to_string()]));
    }
}

/// The steps that add module `what` (a name, or a path to a signed file),
/// after adding the source `url` with `key` when given.
fn install_job(what: &str, url: &str, key: &str) -> Job {
    let nano = |w: &[&str]| Step::Nano(w.iter().map(|s| (*s).to_string()).collect());
    let mut steps = Vec::new();
    if !url.is_empty() {
        steps.push(nano(&["module", "source", "add", url, key]));
    }
    // The nano takes anything with a path separator as a file, else a name.
    steps.push(nano(&["module", "add", what]));
    Job { kind: "install".into(), steps, after: Vec::new(), env: Vec::new(), input: None, held: false }
}

/// The last row of the modules card in expert mode: adding a module by hand.
pub(super) fn install(ui: &mut Ui, cx: &mut Cx<'_>) {
    let (lang, t) = (cx.lang, cx.t);
    let open_id = Id::unique("install-open");
    let mut open: bool = ui.data(|d| d.get_temp(open_id)).unwrap_or(false);
    let pressed = explained(ui, cx, /* i */ "mod.install", tr(lang, "mod.install"), tr(lang, "mod.install.about"), |ui| {
        button(ui, &t, tr(lang, if open { "mod.install.close" } else { "mod.install.open" }), false, true).clicked()
    });
    if pressed {
        open = !open;
    }
    ui.data_mut(|d| d.insert_temp(open_id, open));
    let job = cx.snap.jobs.iter().find(|j| j.kind == "install").cloned();
    if open {
        let ids = [Id::unique("install-what"), Id::unique("install-url"), Id::unique("install-key")];
        let mut texts: Vec<String> = ids.iter().map(|id| ui.data(|d| d.get_temp(*id)).unwrap_or_default()).collect();
        let width = ui.available_width();
        for (text, hint) in texts.iter_mut().zip(["mod.install.what", "mod.install.url", "mod.install.key"]) {
            field(ui, &t, text, tr(lang, hint), width, 1);
            ui.add_space(4.0);
        }
        let [what, url, key] = [0, 1, 2].map(|i| texts.get(i).map_or("", |s| s.trim()).to_string());
        let busy = job.as_ref().is_some_and(|j| j.running);
        let ready = !what.is_empty() && url.is_empty() == key.is_empty();
        ui.add_space(4.0);
        let go = button(ui, &t, tr(lang, "mod.install.go"), true, ready && !busy);
        if pressed {
            // The fields open below the fold: bring all of them into view.
            go.scroll_to_me(Some(egui::Align::BOTTOM));
        }
        if go.clicked() {
            cx.orders.push(Order::Job(install_job(&what, &url, &key)));
        }
        for (id, text) in ids.into_iter().zip(texts) {
            ui.data_mut(|d| d.insert_temp(id, text));
        }
    }
    if let Some(j) = job.filter(|_| open) {
        let text =
            if j.running { tr(lang, "mod.install.working").to_string() } else { crate::catalog::from_nano(lang, j.said.lines().last().unwrap_or_default()) };
        let colour = if j.running {
            t.quiet
        } else if j.ok {
            t.seal_ink
        } else {
            t.quiet
        };
        ui.add_space(tokens::GAP);
        ui.add(egui::Label::new(RichText::new(text).size(tokens::META).color(colour)).wrap().selectable(true));
    }
    if open {
        ui.add_space(tokens::GAP + 4.0);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn words(j: &Job) -> Vec<String> {
        j.steps.iter().map(|Step::Nano(w)| w.join(" ")).collect()
    }

    #[test]
    fn a_module_comes_by_name_from_a_source_or_from_a_file() {
        assert_eq!(
            words(&install_job("weather", "https://m.example/333", "333key:1:ab")),
            ["module source add https://m.example/333 333key:1:ab", "module add weather"]
        );
        assert_eq!(words(&install_job("/opt/333-mod-x", "", "")), ["module add /opt/333-mod-x"]);
    }
}
