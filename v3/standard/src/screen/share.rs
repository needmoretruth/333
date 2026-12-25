//! Handing 333 on: the app itself as one file, for the kind of computer the other
//! person has ([`export`]), what somebody else handed over ([`given`]), the numbers
//! a file is compared by, and what this computer keeps ([`kept`]). Everything is
//! done by the share module's own commands (`333-nano share --lines ...`); the page
//! says what they answer in the window's language.

mod export;
mod given;
mod kept;

use super::Cx;
use super::pages::MODULE;
use crate::catalog::{Lang, decimal, say, tr, unit};
use crate::jobs::{Done, Job, Step};
use crate::link::Order;
use crate::ui::fonts::strong;
use crate::ui::tokens;
use crate::ui::widgets::{card, para, wait_bar};
use egui::{Id, Label, RichText, Ui};

/// How often the page looks for a drive plugged in meanwhile, in seconds.
const LOOK_EVERY: f64 = 3.0;

/// The jobs of this page.
const LOOK: &str = "share-look";
const NEWEST: &str = "share-newest";
const GET: &str = "share.get";
const TAKE: &str = "share.take";
const EXPORT: &str = "share.export";
const FORGET: &str = "share.forget";
const NUMBERS: &str = "share-numbers";

/// `333-nano share --lines <words>` as a job of kind `kind`.
pub(super) fn job(kind: &str, words: &[&str]) -> Order {
    let words = [MODULE, "--lines"].iter().chain(words).map(|w| (*w).to_string()).collect();
    Order::Job(Job { kind: kind.into(), steps: vec![Step::Nano(words)], after: Vec::new(), env: Vec::new(), input: None, held: false })
}

/// A place a file can go.
#[derive(Clone, Debug, PartialEq, Eq)]
struct Place {
    kind: String,
    free: Option<u64>,
    path: String,
}

/// 333 for one kind of computer, as the module can hand it on.
#[derive(Clone, Debug, PartialEq, Eq)]
struct Choice {
    /// Its word in the module's commands.
    word: String,
    /// The version, its bytes, and those to download first; `None` while no list
    /// of a release is known here.
    has: Option<(String, u64, u64)>,
}

/// What the module last said is here.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
struct Here {
    choices: Vec<Choice>,
    /// The bytes kept to hand on.
    keeps: u64,
    /// The version of the whole copy kept.
    copy: Option<String>,
    places: Vec<Place>,
    /// Copies lying on a drive: version and path.
    found: Vec<(String, String)>,
}

impl Here {
    fn read(said: &str) -> Self {
        let mut h = Self::default();
        for l in said.lines() {
            match l.split_once(' ') {
                Some(("copy", rest)) => h.copy = rest.split_once(' ').map(|(v, _)| v.to_string()),
                Some(("choice", rest)) => {
                    let mut w = rest.split(' ');
                    let word = w.next().unwrap_or_default().to_string();
                    let mut number = || w.next().and_then(|n| n.parse().ok());
                    let version = rest.split(' ').nth(1).map(str::to_string);
                    let _ = number();
                    h.choices.push(Choice { word, has: version.and_then(|v| Some((v, number()?, number()?))) });
                }
                Some(("keeps", n)) => h.keeps = n.parse().unwrap_or(0),
                Some(("place", rest)) => {
                    let mut w = rest.splitn(3, ' ');
                    if let (Some(kind), Some(free), Some(path)) = (w.next(), w.next(), w.next()) {
                        h.places.push(Place { kind: kind.into(), free: free.parse().ok(), path: path.into() });
                    }
                }
                Some(("found", rest)) => h.found.extend(rest.split_once(' ').map(|(v, p)| (v.to_string(), p.to_string()))),
                _ => {}
            }
        }
        h
    }

    /// The places offered: the downloads folder (or the first there is), then
    /// the drives. Any other folder is chosen in the system's window.
    fn shown(&self) -> Vec<&Place> {
        let own = self.places.iter().find(|p| p.kind == "downloads").or_else(|| self.places.iter().find(|p| p.kind != "drive"));
        own.into_iter().chain(self.places.iter().filter(|p| p.kind == "drive")).collect()
    }

    fn choice(&self, word: &str) -> Option<&Choice> {
        self.choices.iter().find(|c| c.word == word)
    }
}

/// `n` of the unit `of`.
fn whole(lang: Lang, n: u64, of: &str) -> String {
    format!("{} {}", crate::catalog::count(lang, n), unit(lang, of))
}

/// Bytes as the window writes them.
pub(super) fn size(lang: Lang, bytes: u64) -> String {
    if bytes >= 10_000_000_000 {
        whole(lang, bytes / 1_000_000_000, "GB")
    } else if bytes >= 1_000_000_000 {
        // Rounded down: it says how much room is left.
        format!("{} {}", decimal(lang, &format!("{}.{}", bytes / 1_000_000_000, bytes / 100_000_000 % 10)), unit(lang, "GB"))
    } else {
        whole(lang, bytes.div_ceil(1_000_000), "MB")
    }
}

fn find<'a>(cx: &'a Cx<'_>, kind: &str) -> Option<&'a Done> {
    cx.snap.jobs.iter().find(|j| j.kind == kind)
}

fn runs(cx: &Cx<'_>, kind: &str) -> bool {
    find(cx, kind).is_some_and(|j| j.running)
}

/// The value of the last line of `said` that starts with `key`.
fn value<'a>(said: &'a str, key: &str) -> Option<&'a str> {
    said.lines().rev().find_map(|l| l.strip_prefix(key)?.strip_prefix(' '))
}

/// A failed job's words: the module's `trouble CODE ABOUT` in the window's
/// language, anything else as it was said.
pub(super) fn trouble(cx: &Cx<'_>, said: &str, own: bool) -> String {
    let Some(rest) = value(said, "trouble") else { return said.lines().last().unwrap_or_default().to_string() };
    let (code, about) = rest.split_once(' ').unwrap_or((rest, ""));
    // The app here, about to be exported, is not as 333 released it.
    let code = if own && code == "changed" { "own" } else { code };
    let values: Vec<String> =
        if code == "room" { about.split(' ').filter_map(|n| n.parse().ok()).map(|n| size(cx.lang, n)).collect() } else { vec![about.to_string()] };
    let values: Vec<&str> = values.iter().map(String::as_str).collect();
    say(cx.lang, &super::by_way(cx, &format!("share.bad.{code}")), &values)
}

/// What `share check` and `share give` say, in the window's words.
pub(super) fn plainly(cx: &Cx<'_>, said: &str) -> String {
    let line = |l: &str| {
        let (key, rest) = l.split_once(' ')?;
        let of = |key: &str, about: &str| Some(say(cx.lang, key, &[about]));
        match key {
            "ok" => of("share.took", rest.split(' ').next().unwrap_or_default()),
            "changed" | "planted" | "unproven" | "unlisted" => of(&format!("share.took.{key}"), rest),
            "own" => of("share.took.own", rest.split(' ').next().unwrap_or_default()),
            "gave" | "there" => Some(format!("{}\n{rest}", tr(cx.lang, if key == "gave" { "share.done" } else { "share.there" }))),
            _ => None,
        }
    };
    said.lines().filter_map(line).collect::<Vec<_>>().join("\n")
}

/// How far the running job `kind` has come: done and total bytes. The nano
/// writes its output into a file of the home while it runs ([`crate::jobs::nano`]).
pub(super) fn progress(cx: &Cx<'_>, kind: &str) -> Option<(u64, u64)> {
    let text = std::fs::read_to_string(cx.home.join(format!("{}.out", crate::jobs::stem(kind)))).ok()?;
    let (done, total) = value(&text, "at")?.split_once(' ')?;
    Some((done.parse().ok()?, total.parse().ok()?))
}

/// The running job's bar and words.
#[allow(clippy::cast_precision_loss, reason = "a share for drawing")]
fn working(ui: &mut Ui, cx: &Cx<'_>, kind: &str) {
    let (done, total) = progress(cx, kind).unwrap_or((0, 0));
    ui.add_space(4.0);
    wait_bar(ui, &cx.t, if total == 0 { 0.0 } else { done as f32 / total as f32 });
    ui.add_space(10.0);
    let text = if total == 0 {
        tr(cx.lang, "share.starting").to_string()
    } else {
        say(cx.lang, &format!("{}.at", step(cx, kind)), &[&size(cx.lang, done), &size(cx.lang, total)])
    };
    para(ui, &cx.t, &text);
    ui.ctx().request_repaint_after(std::time::Duration::from_millis(200));
}

/// What the running job `kind` is at: an export downloads first, then writes.
fn step(cx: &Cx<'_>, kind: &str) -> &'static str {
    let text = std::fs::read_to_string(cx.home.join(format!("{}.out", crate::jobs::stem(kind)))).unwrap_or_default();
    match kind {
        TAKE => TAKE,
        EXPORT if value(&text, "phase") != Some("get") => EXPORT,
        _ => GET,
    }
}

/// Whether `said` is about files nobody should open.
fn refuses(said: &str) -> bool {
    value(said, "trouble").is_some_and(|r| ["unsigned", "changed"].contains(&r.split(' ').next().unwrap_or_default()))
}

/// The words of a job that failed, if `kind`'s last run did.
fn failed(ui: &mut Ui, cx: &Cx<'_>, kind: &str) {
    if let Some(j) = find(cx, kind).filter(|j| !j.running && !j.ok) {
        ui.add_space(10.0);
        ui.add(Label::new(RichText::new(trouble(cx, &j.said, kind == EXPORT)).size(cx.t.look.label).color(cx.t.bad)).wrap());
    }
}

/// Asks the module what is here, now and then, and once which 333 is the newest.
fn look(ui: &Ui, cx: &mut Cx<'_>) -> Option<Here> {
    let id = Id::unique("share-here");
    let mut here: Option<Here> = ui.data(|d| d.get_temp(id)).unwrap_or_default();
    if let Some(j) = find(cx, LOOK).filter(|j| !j.running && j.ok) {
        here = Some(Here::read(&j.said));
        ui.data_mut(|d| d.insert_temp(id, here.clone()));
    }
    // The module itself asks the internet at most once a day, and nothing by itself for a
    // user who switched that off.
    if find(cx, NEWEST).is_none() && cx.snap.update.looks(crate::update::What::App) {
        cx.orders.push(job(NEWEST, &["look"]));
    }
    let now = ui.input(|i| i.time);
    let last: f64 = ui.data(|d| d.get_temp(id.with("at"))).unwrap_or(f64::MIN);
    if now - last >= LOOK_EVERY && ![LOOK, GET, TAKE, EXPORT, FORGET].iter().any(|k| runs(cx, k)) {
        ui.data_mut(|d| d.insert_temp(id.with("at"), now));
        cx.orders.push(job(LOOK, &[]));
    }
    here
}

/// The page.
pub(super) fn show(ui: &mut Ui, cx: &mut Cx<'_>) {
    let (lang, t) = (cx.lang, cx.t);
    ui.add(Label::new(RichText::new(tr(lang, "share.title")).family(strong()).size(t.look.hero).color(t.ink)).selectable(false));
    ui.add_space(8.0);
    para(ui, &t, tr(lang, "share.lede"));
    let Some(here) = look(ui, cx) else {
        failed(ui, cx, LOOK);
        return;
    };
    export::show(ui, cx, &here);
    given::show(ui, cx, &here);
    kept::show(ui, cx, &here);
    // The module fetches by itself while it is on: its switch belongs with the
    // files it fetches, not among what the node does.
    ui.add_space(tokens::GAP);
    card(ui, &t, |ui| super::modules::module_row(ui, cx, MODULE));
    kept::numbers(ui, cx, &here);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::catalog::Lang;

    #[test]
    fn what_the_module_says_reads() {
        let h = Here::read(
            "copy 0.333.0 270000000 9\nchoice same 0.333.2 9 0 x86_64-linux\nchoice windows 0.333.2 20 20\nchoice mac\nkeeps 7\nplace drive 5 /run/media/u/MY USB\nplace desktop 6 /home/u/D\nplace downloads - /home/u/Down loads\nfound 0.333.1 /run/media/u/MY USB/333-0.333.1\n",
        );
        assert_eq!((h.copy.as_deref(), h.keeps), (Some("0.333.0"), 7));
        assert_eq!(h.choice("same").and_then(|c| c.has.clone()), Some(("0.333.2".into(), 9, 0)));
        assert_eq!(h.choice("windows").and_then(|c| c.has.clone()), Some(("0.333.2".into(), 20, 20)));
        assert_eq!(h.choice("mac").map(|c| c.has.clone()), Some(None));
        assert_eq!(h.shown().iter().map(|p| (p.free, p.path.as_str())).collect::<Vec<_>>(), [(None, "/home/u/Down loads"), (Some(5), "/run/media/u/MY USB")]);
        assert_eq!(h.found, [("0.333.1".to_string(), "/run/media/u/MY USB/333-0.333.1".to_string())]);
        assert_eq!(Here::read("copy none\n").copy, None);
        assert_eq!(value("at 1 9\nat 4 9\n", "at"), Some("4 9"));
    }

    #[test]
    fn every_trouble_and_choice_has_its_words() {
        let codes = [
            "none",
            "not-a-copy",
            "unsigned",
            "changed",
            "own",
            "missing",
            "unproven",
            "no-list",
            "no-app",
            "room",
            "no-folder",
            "inside",
            "busy",
            "held",
            "offline",
            "download",
            "files",
        ];
        let keys = codes.iter().map(|c| format!("share.bad.{c}"));
        let keys = keys.chain(export::WORDS.iter().flat_map(|w| [format!("share.for.{w}"), format!("share.for.{w}.about")]));
        let keys = keys.chain(["downloads", "desktop", "documents", "home"].iter().map(|k| format!("share.place.{k}")));
        let keys = keys.chain(kept::SYSTEMS.iter().map(|(k, _)| (*k).to_string()));
        let keys = keys.chain(export::SYSTEMS.iter().map(|s| format!("share.system.{s}")));
        for key in keys.chain([GET, TAKE, EXPORT].iter().map(|k| format!("{k}.at"))) {
            for lang in Lang::ALL {
                assert_ne!(tr(lang, &key), key, "{key} missing");
            }
        }
    }
}
