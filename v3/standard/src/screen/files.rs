//! The place any file is put in: one to sign as this home's name, a signature somebody
//! sent, or a file that came from the user's other computer. The module says which it
//! is (`333-nano offline look`), so nobody has to tell them apart; the window says what
//! it is and what can be done with it, and then what came of it.

mod came;
pub(super) mod found;

use super::choose::{self, Chosen};
use super::first::{ended, running};
use super::nodes::heading;
use super::pages::{self, Page};
use super::{Cx, manual, named};
use crate::catalog::{from_nano, say, tr};
use crate::clock;
use crate::link::Order;
use crate::offline::{self, DO, LOOK, Said};
use crate::ui::fonts::strong;
use crate::ui::logo;
use crate::ui::tokens::{self, Tokens};
use crate::ui::widgets::{self, button, card, divider, note, panel, para, quiet_button, row};
use egui::text::LayoutJob;
use egui::{Color32, FontId, Id, Label, RichText, Ui, vec2};
use std::path::Path;

/// What a signature's file ends in.
const SIGNATURE: &str = "333sig";

/// What was put in last.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
struct Put {
    path: String,
    /// The file it was put in with: a signature and what it signs.
    with: Option<String>,
    /// How often the window had looked at a file before this one, and done something.
    before: (u64, u64),
}

fn put_id() -> Id {
    Id::unique("files-put")
}

fn ask_id() -> Id {
    Id::unique("files-ask")
}

/// Whether this app has what the page speaks through: before there is a name, what it
/// carries counts.
pub(super) fn there(cx: &Cx<'_>) -> bool {
    let installed = cx.snap.installed.iter().any(|(n, _)| n == offline::MODULE);
    cx.has(offline::MODULE) && (installed || !cx.snap.has_identity && cx.snap.can_offline)
}

fn runs(cx: &Cx<'_>) -> (u64, u64) {
    let of = |kind: &str| cx.snap.jobs.iter().find(|j| j.kind == kind).map_or(0, |j| j.run);
    (of(LOOK), of(DO))
}

/// Looks at what is at `path`, with a signature that lies beside it or `with`.
fn look(ui: &Ui, cx: &mut Cx<'_>, path: &str, with: Option<String>) {
    if running(cx, LOOK) || running(cx, DO) {
        return;
    }
    let beside = format!("{path}.{SIGNATURE}");
    let with = with.or_else(|| Path::new(&beside).is_file().then_some(beside));
    let words: Vec<&str> = ["look", path].into_iter().chain(with.as_deref()).collect();
    cx.orders.push(Order::Job(offline::job(LOOK, &words, None)));
    ui.data_mut(|d| d.insert_temp(put_id(), Put { path: path.into(), with: with.clone(), before: runs(cx) }));
}

/// Whether something was put in and not let go of yet.
pub(super) fn busy(ui: &Ui) -> bool {
    ui.data(|d| d.get_temp::<Put>(put_id())).is_some()
}

/// Lets go of what was put in, unless something is still done with it.
fn clear(ui: &Ui, cx: &Cx<'_>) {
    if running(cx, DO) {
        return;
    }
    ui.data_mut(|d| d.remove::<Put>(put_id()));
}

/// Files dropped anywhere on the window: looked at where they can be put in, else on
/// the page for it.
pub(super) fn dropped(ui: &Ui, cx: &mut Cx<'_>) {
    let page = pages::open_now(ui.ctx());
    // These take a drop themselves.
    if !there(cx) || matches!(page, Page::Share | Page::Plugins) && cx.snap.has_identity {
        return;
    }
    let files = choose::all_dropped(ui);
    let Some(first) = files.first() else { return };
    if !cx.snap.has_identity {
        super::first::without_internet(ui);
    } else if !(matches!(page, Page::Files | Page::Apart) || cx.snap.offline && page == Page::Main) {
        // First, as leaving a page lets go of what was put in.
        pages::go(ui, cx, if cx.snap.offline { Page::Main } else { Page::Files });
    }
    look(ui, cx, first, files.get(1).cloned());
}

/// The way to the page, a row of the name's card.
pub(super) fn door(ui: &mut Ui, cx: &Cx<'_>) {
    let (lang, t) = (cx.lang, cx.t);
    if !there(cx) || cx.snap.offline {
        return;
    }
    divider(ui, &t);
    let pressed = row(
        ui,
        t.look.row,
        |ui| named(ui, cx, /* i */ "files.title", RichText::new(tr(lang, "files.title")).size(t.look.text)),
        |ui| quiet_button(ui, &t, tr(lang, "files.open")).clicked(),
    );
    if pressed {
        pages::open(ui, Page::Files);
    }
    manual::under(ui, cx, "files.title");
}

/// The page.
pub(super) fn show(ui: &mut Ui, cx: &mut Cx<'_>) {
    heading(ui, cx, /* i */ "files.title");
    zone(ui, cx, "files.about", true);
}

/// The place files are put in, and under it what the last one is or what came of it.
/// `about` is the key of what can be put in there; `first` when that is what the page is
/// for.
pub(super) fn zone(ui: &mut Ui, cx: &mut Cx<'_>, about: &str, first: bool) {
    let (lang, t) = (cx.lang, cx.t);
    if let Some(Chosen::Path(p)) = answered(ui) {
        look(ui, cx, &p, None);
    }
    let put = ui.data(|d| d.get_temp::<Put>(put_id()));
    let Some(put) = put else {
        empty(ui, cx, about, first);
        return;
    };
    ui.add_space(8.0);
    card(ui, &t, |ui| {
        ui.add_space(18.0);
        shown(ui, cx, &put);
        ui.add_space(18.0);
        in_sight(ui, (runs(cx), put.before));
    });
    if running(cx, LOOK) || running(cx, DO) {
        return;
    }
    ui.add_space(tokens::GAP * 1.5);
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing = vec2(tokens::GAP, tokens::GAP);
        if button(ui, &t, tr(lang, "files.another"), false, true).clicked() {
            choose::ask(ui, ask_id(), tr(lang, "files.choose"), true);
        }
        if quiet_button(ui, &t, tr(lang, "files.close")).clicked() {
            clear(ui, cx);
        }
    });
    by_hand(ui, cx);
}

/// What came of the system's window for a file; without one the path is typed.
fn answered(ui: &Ui) -> Option<Chosen> {
    super::plugins::picked(ui, ask_id()).map(Chosen::Path)
}

/// Brings what is said of a file into sight once at each step, wherever on the page the
/// file was dropped.
fn in_sight(ui: &Ui, step: ((u64, u64), (u64, u64))) {
    let id = Id::unique("files-in-sight");
    if ui.data(|d| d.get_temp(id)) != Some(step) {
        ui.data_mut(|d| d.insert_temp(id, step));
        ui.scroll_to_rect(ui.min_rect().expand(24.0), None);
    }
}

/// The field for a path, where the system has no window to choose a file in.
fn by_hand(ui: &mut Ui, cx: &mut Cx<'_>) {
    if let Some(p) = super::plugins::written(ui, cx, ask_id(), "files.path") {
        look(ui, cx, &p, None);
    }
}

/// Nothing is in it: what can be put in, and how.
fn empty(ui: &mut Ui, cx: &mut Cx<'_>, about: &str, first: bool) {
    let (lang, t) = (cx.lang, cx.t);
    let held = choose::held_over(ui);
    let title = match (held, choose::takes_a_drop()) {
        (true, _) => "files.let_go",
        (_, true) => "files.drop",
        _ => "files.choose",
    };
    let shown = panel(ui, &t, |ui| {
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 12.0;
            logo::icon(ui, if held { "download" } else { "file-text" }, 24.0, if held { t.seal } else { t.dim });
            note(ui, RichText::new(tr(lang, title)).family(strong()).size(t.look.section).color(t.ink));
        });
        ui.add_space(8.0);
        para(ui, &t, tr(lang, about));
        ui.add_space(16.0);
        if button(ui, &t, tr(lang, "files.choose"), first, true).clicked() {
            choose::ask(ui, ask_id(), tr(lang, "files.choose"), true);
        }
        by_hand(ui, cx);
        ui.min_rect()
    });
    if held {
        t.look.card.line(ui.painter(), shown.expand(f32::from(t.look.card_x)), egui::Stroke::new(2.0, t.seal), egui::StrokeKind::Inside);
    }
}

/// What there is to say of what was put in: that it is looked at, what it is, that
/// something is done with it, or what came of that.
fn shown(ui: &mut Ui, cx: &mut Cx<'_>, put: &Put) {
    if running(cx, DO) {
        doing(ui, cx, DO);
        return;
    }
    let (looks, acts) = runs(cx);
    if acts > put.before.1
        && let Some(d) = ended(cx, DO).cloned()
    {
        let came = Said::read(&d.said);
        // A backup typed wrong is typed again where it was asked for.
        let asked = ended(cx, LOOK).map(|l| Said::read(&l.said)).filter(|l| l.get("backup") == Some("ask"));
        if let (false, Some(asked), Some(("nano", _))) = (d.ok, asked, came.trouble()) {
            found::show(ui, cx, put, &asked);
            ui.add_space(10.0);
            note(ui, RichText::new(trouble(cx, &came, "")).size(cx.t.look.label).color(cx.t.bad));
            return;
        }
        found::used(ui);
        came::show(ui, cx, &came, d.ok);
        return;
    }
    if looks == put.before.0 || running(cx, LOOK) {
        wait(ui, &cx.t, tr(cx.lang, "files.looking"));
        ui.ctx().request_repaint_after(std::time::Duration::from_millis(100));
        return;
    }
    if let Some(d) = ended(cx, LOOK).cloned() {
        let said = Said::read(&d.said);
        if d.ok || said.trouble().is_some() {
            found::show(ui, cx, put, &said);
        } else {
            head(ui, &cx.t, "circle-alert", cx.t.bad, tr(cx.lang, "files.not_done"));
            para(ui, &cx.t, &from_nano(cx.lang, &d.said));
        }
    }
}

fn wait(ui: &mut Ui, t: &Tokens, words: &str) {
    note(ui, RichText::new(words).size(t.look.text).color(t.ink));
    ui.add_space(14.0);
    widgets::wait_run(ui, t);
}

/// The running job `kind`: how many of its signatures are made, each a second or so.
pub(super) fn doing(ui: &mut Ui, cx: &Cx<'_>, kind: &str) {
    let (lang, t) = (cx.lang, cx.t);
    ui.ctx().request_repaint_after(std::time::Duration::from_millis(250));
    let text = std::fs::read_to_string(cx.home.join(format!("{}.out", crate::jobs::stem(kind)))).unwrap_or_default();
    match Said::read(&text).step() {
        Some((done, all)) if all > 1 => {
            note(ui, RichText::new(say(lang, "files.signing.of", &[&done.to_string(), &all.to_string()])).size(t.look.text).color(t.ink));
            ui.add_space(14.0);
            #[allow(clippy::cast_precision_loss, reason = "a share for drawing")]
            widgets::wait_bar(ui, &t, done as f32 / all as f32);
        }
        _ => wait(ui, &t, tr(lang, "files.signing")),
    }
}

/// The line that says what is so, with a mark before it.
pub(super) fn head(ui: &mut Ui, t: &Tokens, icon: &str, ink: Color32, words: &str) {
    ui.horizontal_top(|ui| {
        ui.spacing_mut().item_spacing.x = 10.0;
        ui.vertical(|ui| {
            ui.add_space(3.0);
            logo::icon(ui, icon, 22.0, ink);
        });
        ui.add(Label::new(RichText::new(words).family(strong()).size(t.look.section).color(t.ink)).wrap().selectable(false));
    });
    ui.add_space(8.0);
}

/// The same with a sentence under it.
fn said(ui: &mut Ui, t: &Tokens, (icon, ink): (&str, Color32), words: &str, under: &str) {
    head(ui, t, icon, ink, words);
    para(ui, t, under);
}

/// The last part of a path.
pub(super) fn file_name(path: &str) -> &str {
    path.rsplit(['/', '\\']).next().filter(|n| !n.is_empty()).unwrap_or(path)
}

pub(super) use came::{forget, made};

/// Whether a file can be written in `folder`: tried, as no system says it surely.
fn takes_files(folder: &Path) -> bool {
    let trial = folder.join(format!(".333-{}", std::process::id()));
    std::fs::File::create_new(&trial).is_ok_and(|_| std::fs::remove_file(&trial).is_ok())
}

/// Where what comes of the file at `path` is written: beside it, often on the stick it
/// came on, or in the folder of downloads when nothing can be written there.
fn beside(path: &str) -> String {
    let folder = Path::new(path).parent().filter(|f| takes_files(f)).map(Path::to_path_buf).or_else(super::letters::folder);
    folder.map(|f| f.display().to_string()).unwrap_or_default()
}

/// The day of `unix`, always with its year.
pub(super) fn day(cx: &Cx<'_>, unix: u64) -> String {
    clock::date(cx.lang, unix, 0)
}

/// What went wrong, in the window's words. A name in it is shown short, a file by the
/// last part of its path, a time as its day.
pub(super) fn trouble(cx: &Cx<'_>, said: &Said, raw: &str) -> String {
    let Some((word, about)) = said.trouble() else { return from_nano(cx.lang, raw) };
    let shown = match word {
        "nano" => return from_nano(cx.lang, about),
        "files" => about.to_string(),
        "clock" | "over" => day(cx, about.parse().unwrap_or_default()),
        _ if about.contains(['/', '\\']) => file_name(about).to_string(),
        _ if about.len() == 64 => super::home::short(about),
        _ => about.to_string(),
    };
    say(cx.lang, &format!("files.bad.{word}"), &[&shown])
}

/// A file that was written: its name, under it the folder, and a button that shows it.
pub(super) fn written(ui: &mut Ui, cx: &Cx<'_>, path: &str) {
    let (lang, t) = (cx.lang, cx.t);
    let folder = Path::new(path).parent().map(|f| f.display().to_string()).unwrap_or_default();
    for (words, size, ink) in [(file_name(path), t.look.label, t.ink), (folder.as_str(), t.look.meta, t.dim)] {
        let mut job = LayoutJob::simple(words.into(), FontId::monospace(size), ink, ui.available_width());
        // A path has no words to keep whole.
        job.wrap.break_anywhere = true;
        ui.add(Label::new(job));
        ui.add_space(2.0);
    }
    if let Some(folder) = Path::new(path).parent().filter(|f| choose::can_show() && f.is_dir()) {
        ui.add_space(12.0);
        if button(ui, &t, tr(lang, "nodes.copy.show"), false, true).clicked() {
            choose::show(folder);
        }
    }
}

/// A small word over what it names.
fn label(ui: &mut Ui, t: &Tokens, words: &str) {
    ui.add_space(14.0);
    widgets::line(ui, RichText::new(words).size(t.look.meta).color(t.dim));
    ui.add_space(4.0);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::catalog::Lang;

    #[test]
    fn everything_the_module_can_say_has_its_words() {
        let bad = [
            "no-name",
            "no-network",
            "no-file",
            "folder",
            "files",
            "not-agreed",
            "node-off",
            "elsewhere",
            "ended",
            "not-offline",
            "for-the-other",
            "ask-there",
            "not-here",
            "other-network",
            "other-name",
            "other",
            "newer",
            "broken",
            "forged",
            "leaked",
            "false",
            "clock",
            "over",
            "again",
            "older",
            "old-key",
            "moved",
            "bad",
            "refused",
        ];
        let keys = bad.iter().map(|w| format!("files.bad.{w}"));
        let wishes = ["bring", "prayers", "key", "move", "end"];
        let keys = keys.chain(wishes.iter().flat_map(|w| [format!("files.wish.{w}"), format!("files.wish.{w}.about"), format!("files.answered.{w}")]));
        let keys = keys.chain(["praying", "waiting", "over", "ahead", "key", "moved", "ended", "bad", "off"].iter().map(|w| format!("apart.state.{w}")));
        let keys = keys.chain(["believer", "seen", "unknown", "off", "offline", "other-network"].iter().map(|w| format!("files.known.{w}")));
        for key in keys.chain(["again", "behind"].iter().map(|w| format!("files.act.{w}"))) {
            for lang in Lang::ALL {
                assert_ne!(tr(lang, &key), key, "{key} missing");
            }
        }
        assert_eq!((file_name("/a/b c.txt"), file_name("C:\\a\\b"), file_name("b")), ("b c.txt", "b", "b"));
    }
}
