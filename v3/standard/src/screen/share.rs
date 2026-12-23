//! Handing 333 on: the copy of the whole release this computer keeps, where to
//! put it, and the number the person given it compares. Everything is done by
//! the share module's own commands (`333-nano share --lines ...`); the page says
//! what they answer in the window's language.

use super::Cx;
use super::choose::{self, Chosen};
use super::pages::MODULE;
use crate::catalog::{say, tr};
use crate::jobs::{Done, Job, Step};
use crate::link::Order;
use crate::ui::fonts::strong;
use crate::ui::tokens;
use crate::ui::widgets::{self, button, card, choice, danger_button, edge_button, field, note, option, panel, para, picker, section, segments, wait_bar};
use egui::{FontId, Id, Label, RichText, Ui};

/// How often the page looks for a drive plugged in meanwhile, in seconds.
const LOOK_EVERY: f64 = 3.0;

/// The jobs of this page.
const LOOK: &str = "share-look";
const GET: &str = "share.get";
const TAKE: &str = "share.take";
const GIVE: &str = "share.give";
const FORGET: &str = "share.forget";
const NUMBERS: &str = "share-numbers";

/// Where the choice between a folder and one file is kept.
const ZIP: &str = "share-zip";

/// The computers a person may be given 333 for: their catalogue key, and how
/// their installer's name ends.
const SYSTEMS: [(&str, &str); 6] = [
    ("share.for.windows", "-setup.exe"),
    ("share.for.mac", "-macos-aarch64.dmg"),
    ("share.for.mac_intel", "-macos-x86_64.dmg"),
    ("share.for.ubuntu", "_amd64.deb"),
    ("share.for.fedora", ".rpm"),
    ("share.for.arch", ".pkg.tar.zst"),
];

/// `333-nano share --lines <words>` as a job of kind `kind`.
pub(super) fn job(kind: &str, words: &[&str]) -> Order {
    let words = [MODULE, "--lines"].iter().chain(words).map(|w| (*w).to_string()).collect();
    Order::Job(Job { kind: kind.into(), steps: vec![Step::Nano(words)], after: Vec::new(), env: Vec::new(), input: None, held: false })
}

/// A place a copy can go.
#[derive(Clone, Debug, PartialEq, Eq)]
struct Place {
    kind: String,
    free: Option<u64>,
    path: String,
}

/// What the module last said is here.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
struct Here {
    /// The kept copy's version and size.
    copy: Option<(String, u64)>,
    places: Vec<Place>,
    /// Copies lying in those places: version and path.
    found: Vec<(String, String)>,
}

impl Here {
    fn read(said: &str) -> Self {
        let mut h = Self::default();
        for l in said.lines() {
            match l.split_once(' ') {
                Some(("copy", rest)) => {
                    let mut w = rest.split(' ');
                    h.copy = w.next().map(str::to_string).zip(w.next().and_then(|s| s.parse().ok()));
                }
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

    /// The places offered: the drives, and one folder of this computer. Any
    /// other folder is reached by its path.
    fn shown(&self) -> Vec<&Place> {
        self.places.iter().filter(|p| p.kind == "drive").chain(self.places.iter().find(|p| p.kind != "drive")).collect()
    }

    /// The version of the copy lying in `p`.
    fn holds(&self, p: &Place) -> Option<&str> {
        self.found.iter().find(|(_, path)| std::path::Path::new(path).parent() == Some(std::path::Path::new(&p.path))).map(|(v, _)| v.as_str())
    }
}

/// Bytes as the window writes them.
fn size(bytes: u64) -> String {
    if bytes >= 10_000_000_000 {
        format!("{} GB", crate::catalog::count(bytes / 1_000_000_000))
    } else {
        format!("{} MB", crate::catalog::count(bytes.div_ceil(1_000_000)))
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
fn trouble(cx: &Cx<'_>, said: &str) -> String {
    let Some(rest) = value(said, "trouble") else { return said.lines().last().unwrap_or_default().to_string() };
    let (code, about) = rest.split_once(' ').unwrap_or((rest, ""));
    let values: Vec<String> = if code == "room" { about.split(' ').filter_map(|n| n.parse().ok()).map(size).collect() } else { vec![about.to_string()] };
    let values: Vec<&str> = values.iter().map(String::as_str).collect();
    say(cx.lang, &format!("share.bad.{code}"), &values)
}

/// How far the running job `kind` has come: done and total bytes. The nano
/// writes its output into a file of the home while it runs ([`crate::jobs::nano`]).
fn progress(cx: &Cx<'_>, kind: &str) -> Option<(u64, u64)> {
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
    let text = if total == 0 { tr(cx.lang, "share.starting").to_string() } else { say(cx.lang, &format!("{kind}.at"), &[&size(done), &size(total)]) };
    para(ui, &cx.t, &text);
    ui.ctx().request_repaint_after(std::time::Duration::from_millis(200));
}

/// A copy that failed its check. No button of the page uses it any more.
#[derive(Clone, Debug, PartialEq, Eq)]
struct Refused {
    /// Where it lies; `None` for the copy this computer keeps.
    path: Option<String>,
    /// Whether it was seen on a drive: gone from there, it is forgotten, and
    /// what comes to the same place is a copy not checked yet.
    seen: bool,
    said: String,
}

/// A check under way: of the copy at a path, or of the kept one; and the run of
/// its job before it.
#[derive(Clone, Debug)]
struct Check {
    path: Option<String>,
    before: u64,
}

/// Whether `path` is the refused copy at `bad` or lies in it.
fn in_it(path: &str, bad: &str) -> bool {
    std::path::Path::new(path).starts_with(bad)
}

/// Whether `said` is about a copy nobody should use.
fn refuses(said: &str) -> bool {
    value(said, "trouble").is_some_and(|r| ["unsigned", "changed", "missing", "extra"].contains(&r.split(' ').next().unwrap_or_default()))
}

/// The copies still refused once `here` is known.
fn still_refused(mut refused: Vec<Refused>, here: &Here) -> Vec<Refused> {
    refused.retain_mut(|r| {
        let Some(p) = &r.path else { return here.copy.is_some() };
        let lies = here.found.iter().any(|(_, f)| in_it(f, p));
        let gone = r.seen && !lies;
        r.seen |= lies;
        !gone
    });
    refused
}

/// The copies still refused once a good one was taken: it took the place of the
/// kept one, and a folder chosen by hand is done with. One on a drive that is
/// still plugged in stays, so nobody opens it.
fn after_a_good_one(mut refused: Vec<Refused>) -> Vec<Refused> {
    refused.retain(|r| r.seen);
    refused
}

fn refused_id() -> Id {
    Id::unique("share-refused")
}

/// Remembers what the job about to be ordered checks.
fn checks(ui: &Ui, cx: &Cx<'_>, path: Option<&str>) {
    let before = find(cx, if path.is_some() { TAKE } else { GIVE }).map_or(0, |j| j.run);
    ui.data_mut(|d| d.insert_temp(Id::unique("share-check"), Some(Check { path: path.map(str::to_string), before })));
}

/// Checks the copy at `path` and keeps it.
fn take(ui: &Ui, cx: &mut Cx<'_>, path: &str) {
    checks(ui, cx, Some(path));
    // A path written again is checked again.
    let mut all: Vec<Refused> = ui.data(|d| d.get_temp(refused_id())).unwrap_or_default();
    all.retain(|r| r.path.as_deref() != Some(path));
    ui.data_mut(|d| d.insert_temp(refused_id(), all));
    cx.orders.push(job(TAKE, &["take", path]));
}

/// The copies refused so far. Each check is read once: its job stays in the
/// list long after the copy is gone.
fn refused(ui: &Ui, cx: &Cx<'_>, here: &Here) -> Vec<Refused> {
    let mut all: Vec<Refused> = ui.data(|d| d.get_temp(refused_id())).unwrap_or_default();
    let check: Option<Check> = ui.data(|d| d.get_temp(Id::unique("share-check"))).unwrap_or_default();
    if let Some(c) = check
        && let Some(j) = find(cx, if c.path.is_some() { TAKE } else { GIVE }).filter(|j| !j.running && j.run > c.before)
    {
        ui.data_mut(|d| d.insert_temp(Id::unique("share-check"), None::<Check>));
        if !j.ok && refuses(&j.said) {
            all.push(Refused { path: c.path, seen: false, said: j.said.clone() });
        } else if j.ok && c.path.is_some() {
            all = after_a_good_one(all);
        }
    }
    let all = still_refused(all, here);
    ui.data_mut(|d| d.insert_temp(refused_id(), all.clone()));
    all
}

/// One fact under its name: a file or a folder.
fn fact(ui: &mut Ui, cx: &Cx<'_>, name: &str, value: &str) {
    ui.add_space(12.0);
    note(ui, RichText::new(tr(cx.lang, name)).size(tokens::META).color(cx.t.dim));
    ui.add_space(2.0);
    note(ui, RichText::new(value).size(tokens::LABEL).color(cx.t.ink));
}

/// A refused copy: that it is not to be used, what to do now, and why. With a
/// good one `kept` there is nothing left to get.
fn refusal(ui: &mut Ui, cx: &mut Cx<'_>, r: &Refused, kept: bool) {
    let (lang, t) = (cx.lang, cx.t);
    let (head, now) = if r.path.is_none() { ("share.stop.kept", "share.stop.kept.now") } else { ("share.stop", "share.stop.now") };
    let (why, about) = value(&r.said, "trouble").and_then(|l| l.split_once(' ')).unwrap_or(("unsigned", ""));
    panel(ui, &t, |ui| {
        ui.add(Label::new(RichText::new(tr(lang, head)).family(strong()).size(tokens::SECTION).color(t.bad)).wrap());
        ui.add_space(8.0);
        ui.add(Label::new(RichText::new(tr(lang, now)).size(tokens::TEXT).color(t.ink)).wrap());
        if why == "unsigned" {
            ui.add_space(12.0);
            para(ui, &t, tr(lang, "share.why.unsigned"));
        } else {
            fact(ui, cx, &format!("share.why.{why}"), about);
        }
        if let Some(p) = &r.path {
            fact(ui, cx, "share.stop.where", p);
        }
        if r.path.is_some() && kept {
            return;
        }
        ui.add_space(18.0);
        if r.path.is_none() {
            if danger_button(ui, &t, tr(lang, "share.forget"), !runs(cx, FORGET)).clicked() {
                cx.orders.push(job(FORGET, &["forget"]));
            }
        } else if button(ui, &t, tr(lang, "share.get"), false, true).clicked() {
            cx.orders.push(job(GET, &["get"]));
        }
    });
}

/// The words of a job that failed, if `kind`'s last run did.
fn failed(ui: &mut Ui, cx: &Cx<'_>, kind: &str) {
    if let Some(j) = find(cx, kind).filter(|j| !j.running && !j.ok && !refuses(&j.said)) {
        ui.add_space(10.0);
        ui.add(Label::new(RichText::new(trouble(cx, &j.said)).size(tokens::LABEL).color(cx.t.bad)).wrap());
    }
}

/// Asks the module what is here, now and then.
fn look(ui: &Ui, cx: &mut Cx<'_>) -> Option<Here> {
    let id = Id::unique("share-here");
    let mut here: Option<Here> = ui.data(|d| d.get_temp(id)).unwrap_or_default();
    if let Some(j) = find(cx, LOOK).filter(|j| !j.running && j.ok) {
        here = Some(Here::read(&j.said));
        ui.data_mut(|d| d.insert_temp(id, here.clone()));
    }
    let now = ui.input(|i| i.time);
    let last: f64 = ui.data(|d| d.get_temp(id.with("at"))).unwrap_or(f64::MIN);
    if now - last >= LOOK_EVERY && ![LOOK, GET, TAKE, GIVE, FORGET].iter().any(|k| runs(cx, k)) {
        ui.data_mut(|d| d.insert_temp(id.with("at"), now));
        cx.orders.push(job(LOOK, &[]));
    }
    here
}

/// The page.
pub(super) fn show(ui: &mut Ui, cx: &mut Cx<'_>) {
    let (lang, t) = (cx.lang, cx.t);
    ui.add(Label::new(RichText::new(tr(lang, "share.title")).family(strong()).size(tokens::HERO).color(t.ink)).selectable(false));
    ui.add_space(8.0);
    para(ui, &t, tr(lang, "share.lede"));
    ui.add_space(20.0);
    let Some(mut here) = look(ui, cx) else {
        failed(ui, cx, LOOK);
        return;
    };
    let refused = refused(ui, cx, &here);
    if let Some(r) = refused.iter().find(|r| r.path.is_none()) {
        refusal(ui, cx, r, here.copy.is_some());
        return;
    }
    // What is offered is never a copy that was refused.
    here.found.retain(|(_, f)| !refused.iter().filter_map(|r| r.path.as_ref()).any(|p| in_it(f, p)));
    let bad = refused.last().filter(|_| !runs(cx, GET) && !runs(cx, TAKE));
    if let Some(r) = bad {
        refusal(ui, cx, r, here.copy.is_some());
        // Another panel follows; a section brings its own room.
        if here.copy.is_some() || !here.found.is_empty() {
            ui.add_space(20.0);
        }
    }
    match here.copy.clone() {
        None => first(ui, cx, &here, bad.is_some()),
        Some((version, bytes)) => {
            hand(ui, cx, &here, &version, bytes);
            number(ui, cx, &version);
            keep(ui, cx, &here, &version, bytes);
        }
    }
    // The module fetches by itself while it is on: its switch belongs with the
    // files it fetches, not among what the node does.
    ui.add_space(tokens::GAP_CARD);
    card(ui, &t, |ui| super::modules::module_row(ui, cx, MODULE));
}

/// No copy yet: one lying on a drive is taken, or the newest is downloaded.
/// `refused` says that a refused copy stands above, which offers the download.
fn first(ui: &mut Ui, cx: &mut Cx<'_>, here: &Here, refused: bool) {
    let (lang, t) = (cx.lang, cx.t);
    let found = here.found.first().cloned();
    let busy = runs(cx, GET) || runs(cx, TAKE);
    if let Some(p) = choose::dropped(ui).filter(|_| !busy) {
        take(ui, cx, &p);
    }
    let mut offer = |ui: &mut Ui| {
        if busy {
            working(ui, cx, if runs(cx, GET) { GET } else { TAKE });
            return;
        }
        let (head, about) = match &found {
            Some((v, p)) => (say(lang, "share.found", &[v]), p.clone()),
            None => (tr(lang, "share.none").to_string(), tr(lang, "share.none.about").to_string()),
        };
        note(ui, RichText::new(head).family(strong()).size(tokens::SECTION).color(t.ink));
        ui.add_space(6.0);
        para(ui, &t, &about);
        if found.is_some() {
            ui.add_space(4.0);
            para(ui, &t, tr(lang, "share.take.about"));
        }
        ui.add_space(16.0);
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing = egui::vec2(12.0, 10.0);
            if let Some((_, path)) = &found
                && button(ui, &t, tr(lang, "share.take"), true, true).clicked()
            {
                take(ui, cx, path);
            }
            if button(ui, &t, tr(lang, "share.get"), found.is_none(), true).clicked() {
                cx.orders.push(job(GET, &["get"]));
            }
        });
        failed(ui, cx, GET);
        if found.is_some() {
            failed(ui, cx, TAKE);
        }
    };
    if refused && found.is_none() {
        failed(ui, cx, GET);
    } else {
        panel(ui, &t, &mut offer);
    }
    if found.is_none() && !busy {
        section(ui, &t, tr(lang, if refused { "share.given.new" } else { "share.given" }));
        given(ui, cx);
    }
}

/// Taking a copy somebody gave: chosen in the system's window or dropped on
/// this one, and written by hand where there is no such window.
fn given(ui: &mut Ui, cx: &mut Cx<'_>) {
    let (lang, t) = (cx.lang, cx.t);
    let (ask_id, by_hand_id) = (Id::unique("share-take-ask"), Id::unique("share-take-by-hand"));
    let mut by_hand: bool = ui.data(|d| d.get_temp(by_hand_id)).unwrap_or(false);
    match choose::answer(ui, ask_id) {
        Some(Chosen::Path(p)) => take(ui, cx, &p),
        Some(Chosen::NoWindow) => by_hand = true,
        Some(Chosen::Nothing) | None => {}
    }
    let shown = panel(ui, &t, |ui| {
        let over = choose::held_over(ui);
        let about = if over {
            "share.given.drop"
        } else if choose::takes_a_drop() {
            "share.given.about"
        } else {
            "share.given.choose"
        };
        note(ui, RichText::new(tr(lang, about)).size(tokens::TEXT).color(t.ink));
        ui.add_space(4.0);
        para(ui, &t, tr(lang, "share.take.about"));
        ui.add_space(16.0);
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing = egui::vec2(12.0, 10.0);
            if button(ui, &t, tr(lang, "share.choose"), false, true).clicked() {
                choose::ask(ui, ask_id, tr(lang, "share.choose"), false);
            }
            if button(ui, &t, tr(lang, "share.choose.zip"), false, true).clicked() {
                choose::ask(ui, ask_id, tr(lang, "share.choose.zip"), true);
            }
        });
        if by_hand {
            ui.add_space(14.0);
            typed_take(ui, cx);
        } else {
            ui.add_space(6.0);
            by_hand = edge_button(ui, &t, tr(lang, "share.by_hand")).clicked();
        }
        failed(ui, cx, TAKE);
        ui.min_rect()
    });
    if choose::held_over(ui) {
        let round = egui::CornerRadius::same(tokens::RADIUS_CARD);
        ui.painter().rect_stroke(shown.expand(f32::from(tokens::CARD_X)), round, egui::Stroke::new(2.0, t.seal), egui::StrokeKind::Inside);
    }
    ui.data_mut(|d| d.insert_temp(by_hand_id, by_hand));
}

/// A field for the path of a copy somebody gave, and the button that takes it.
fn typed_take(ui: &mut Ui, cx: &mut Cx<'_>) {
    let (lang, t) = (cx.lang, cx.t);
    let id = Id::unique("share-take-path");
    let mut path: String = ui.data(|d| d.get_temp(id)).unwrap_or_default();
    field(ui, &t, &mut path, tr(lang, "share.path"), ui.available_width(), 1);
    ui.add_space(8.0);
    if button(ui, &t, tr(lang, "share.take"), false, !path.trim().is_empty()).clicked() {
        take(ui, cx, path.trim());
        path = String::new();
    }
    ui.data_mut(|d| d.insert_temp(id, path));
}

/// Where to put the copy, and the button that does.
fn hand(ui: &mut Ui, cx: &mut Cx<'_>, here: &Here, version: &str, bytes: u64) {
    let (lang, t) = (cx.lang, cx.t);
    if runs(cx, GIVE) {
        panel(ui, &t, |ui| working(ui, cx, GIVE));
        return;
    }
    if handed(ui, cx) {
        return;
    }
    let (into, zip) = target(ui, cx, here, bytes);
    let mut zip = zip;
    let mut go = false;
    ui.add_space(16.0);
    widgets::row(
        ui,
        tokens::CONTROL,
        |ui| {
            if let Some(z) = segments(ui, &t, Id::unique(ZIP).with("choice"), &[(false, tr(lang, "share.as.folder")), (true, tr(lang, "share.as.zip"))], zip) {
                zip = z;
            }
        },
        |ui| go = button(ui, &t, tr(lang, "share.give"), true, !into.is_empty() && !runs(cx, GET) && !runs(cx, TAKE)).clicked(),
    );
    ui.data_mut(|d| d.insert_temp(Id::unique(ZIP), zip));
    ui.add_space(8.0);
    para(ui, &t, &say(lang, "share.what", &[version, &size(bytes)]));
    failed(ui, cx, GIVE);
    if go {
        checks(ui, cx, None);
        let words = ["give", into.as_str(), "--zip"];
        cx.orders.push(job(GIVE, if zip { &words } else { &words[..2] }));
    }
}

/// What the last handing on did, until another is wanted; `true` while it shows.
fn handed(ui: &mut Ui, cx: &Cx<'_>) -> bool {
    let (lang, t) = (cx.lang, cx.t);
    if let Some(j) = find(cx, GIVE).filter(|j| j.ok).cloned() {
        let id = Id::unique("share-given-seen");
        let seen: String = ui.data(|d| d.get_temp(id)).unwrap_or_default();
        if seen != j.said {
            let gave = value(&j.said, "gave");
            let path = gave.or_else(|| value(&j.said, "there")).unwrap_or_default().to_string();
            panel(ui, &t, |ui| {
                note(
                    ui,
                    RichText::new(tr(lang, if gave.is_some() { "share.done" } else { "share.there" })).family(strong()).size(tokens::SECTION).color(t.ink),
                );
                ui.add_space(6.0);
                ui.add(Label::new(RichText::new(&path).size(tokens::LABEL).color(t.dim)).wrap());
                ui.add_space(10.0);
                para(ui, &t, tr(lang, if path.ends_with(".zip") { "share.done.zip" } else { "share.done.about" }));
                ui.add_space(14.0);
                if button(ui, &t, tr(lang, "share.again"), false, true).clicked() {
                    ui.data_mut(|d| d.insert_temp(id, j.said.clone()));
                }
            });
            return true;
        }
    }
    false
}

/// The place picked (empty while none is), and whether as one file.
fn target(ui: &mut Ui, cx: &Cx<'_>, here: &Here, bytes: u64) -> (String, bool) {
    let (lang, t) = (cx.lang, cx.t);
    let picked_id = Id::unique("share-place");
    let mut picked: Option<String> = ui.data(|d| d.get_temp(picked_id)).unwrap_or_default();
    // Nothing picked yet, or the drive was pulled out: the first drive or folder.
    // A drive that already holds a copy is not the one meant.
    let places = here.shown();
    if picked.as_ref().is_none_or(|p| !p.is_empty() && !places.iter().any(|h| h.path == *p)) {
        picked = places.iter().find(|p| here.holds(p).is_none()).or(places.first()).map(|p| p.path.clone());
    }
    if !places.iter().any(|p| p.kind == "drive") {
        para(ui, &t, tr(lang, "share.plug"));
        ui.add_space(12.0);
    }
    for p in places {
        let name = match p.kind.as_str() {
            "drive" => p.path.trim_end_matches(['/', '\\']).rsplit(['/', '\\']).next().unwrap_or(&p.path).to_string(),
            k => tr(lang, &format!("share.place.{k}")).to_string(),
        };
        let room = |f: u64| if f < bytes { say(lang, "share.full", &[&size(f)]) } else { say(lang, "share.free", &[&size(f)]) };
        let about = here.holds(p).map_or_else(|| p.free.map_or_else(String::new, room), |v| say(lang, "share.has", &[v]));
        if option(ui, &t, &name, &about, picked.as_deref() == Some(p.path.as_str())).clicked() {
            picked = Some(p.path.clone());
        }
        ui.add_space(8.0);
    }
    let path = another(ui, cx, &mut picked);
    let into = if picked.as_deref() == Some("") { path.trim().to_string() } else { picked.clone().unwrap_or_default() };
    ui.data_mut(|d| {
        d.insert_temp(picked_id, picked);
    });
    (into, ui.data(|d| d.get_temp(Id::unique(ZIP))).unwrap_or(false))
}

/// The place that is none of those listed (`picked` empty): a folder chosen in
/// the system's window, or written where there is none. Returns its path.
fn another(ui: &mut Ui, cx: &Cx<'_>, picked: &mut Option<String>) -> String {
    let (lang, t) = (cx.lang, cx.t);
    let ask_id = Id::unique("share-give-ask");
    let mut path: String = ui.data(|d| d.get_temp(Id::unique("share-path"))).unwrap_or_default();
    let mut by_hand: bool = ui.data(|d| d.get_temp(ask_id.with("by-hand"))).unwrap_or(false);
    match choose::answer(ui, ask_id) {
        Some(Chosen::Path(p)) => (path, *picked) = (p, Some(String::new())),
        Some(Chosen::NoWindow) => (by_hand, *picked) = (true, Some(String::new())),
        Some(Chosen::Nothing) | None => {}
    }
    let other = picked.as_deref() == Some("");
    let about = if path.trim().is_empty() || by_hand { tr(lang, "share.other.about") } else { path.trim() };
    // Pressed again it asks again: another folder may be meant.
    if option(ui, &t, tr(lang, "share.other"), about, other).clicked() {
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

/// The number of an installer in lines of sixteen, in fours.
fn in_lines(hex: &str) -> String {
    let fours: Vec<&str> = (0..hex.len()).step_by(4).filter_map(|i| hex.get(i..(i + 4).min(hex.len()))).collect();
    fours.chunks(4).map(|l| l.join(" ")).collect::<Vec<_>>().join("\n")
}

/// The number the person given 333 compares with their own computer's.
fn number(ui: &mut Ui, cx: &mut Cx<'_>, version: &str) {
    let (lang, t) = (cx.lang, cx.t);
    // Asked again when another copy took the place of the one they are of.
    let id = Id::unique("share-numbers-of");
    let of: String = ui.data(|d| d.get_temp(id)).unwrap_or_default();
    if of != version && !runs(cx, NUMBERS) {
        ui.data_mut(|d| d.insert_temp(id, version.to_string()));
        cx.orders.push(job(NUMBERS, &["numbers"]));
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
        for (i, (key, _)) in SYSTEMS.iter().enumerate() {
            if choice(ui, &t, tr(lang, key), "", i == pick).clicked() {
                (pick, open) = (i, false);
            }
        }
    }
    ui.data_mut(|d| {
        d.insert_temp(pick_id, pick);
        d.insert_temp(open_id, open);
    });
    let said = find(cx, NUMBERS).map(|j| j.said.as_str()).unwrap_or_default();
    let line = said.lines().filter_map(|l| l.strip_prefix("number ")?.split_once(' ')).find(|(name, _)| name.ends_with(end));
    if let Some((name, hex)) = line {
        // As the command START-HERE gives there writes it.
        let hex = if end.ends_with(".exe") { hex.to_ascii_uppercase() } else { hex.to_string() };
        ui.add_space(12.0);
        panel(ui, &t, |ui| {
            ui.add(Label::new(RichText::new(in_lines(&hex)).font(FontId::monospace(18.0)).line_height(Some(28.0)).color(t.ink)));
            ui.add_space(8.0);
            note(ui, RichText::new(name).size(tokens::META).color(t.dim));
        });
    }
}

/// The kept copy: a newer one lying on a drive or to download, and deleting it.
fn keep(ui: &mut Ui, cx: &mut Cx<'_>, here: &Here, version: &str, bytes: u64) {
    let (lang, t) = (cx.lang, cx.t);
    section(ui, &t, tr(lang, "share.kept"));
    if runs(cx, GET) || runs(cx, TAKE) {
        panel(ui, &t, |ui| working(ui, cx, if runs(cx, GET) { GET } else { TAKE }));
        return;
    }
    para(ui, &t, &say(lang, "share.kept.about", &[version, &size(bytes)]));
    let newer = here.found.iter().find(|(v, _)| n333_modkit::manifest::newer(v, version)).cloned();
    if let Some((v, path)) = newer {
        ui.add_space(10.0);
        para(ui, &t, &say(lang, "share.newer", &[&v, &path]));
        ui.add_space(8.0);
        if button(ui, &t, tr(lang, "share.take"), false, true).clicked() {
            take(ui, cx, &path);
        }
    }
    let ask_id = Id::unique("share-take-ask");
    let by_hand_id = Id::unique("share-take-by-hand");
    match choose::answer(ui, ask_id) {
        Some(Chosen::Path(p)) => take(ui, cx, &p),
        Some(Chosen::NoWindow) => {
            ui.data_mut(|d| d.insert_temp(by_hand_id, true));
        }
        Some(Chosen::Nothing) | None => {}
    }
    ui.add_space(6.0);
    ui.horizontal_wrapped(|ui| {
        if edge_button(ui, &t, tr(lang, "share.renew")).clicked() {
            cx.orders.push(job(GET, &["get"]));
        }
        if edge_button(ui, &t, tr(lang, "share.given.take")).clicked() {
            choose::ask(ui, ask_id, tr(lang, "share.choose"), false);
        }
    });
    if ui.data(|d| d.get_temp(by_hand_id)).unwrap_or(false) {
        ui.add_space(8.0);
        typed_take(ui, cx);
    }
    if find(cx, GET).is_some_and(|j| j.ok && j.said.lines().any(|l| l == "newest")) {
        ui.add_space(6.0);
        para(ui, &t, tr(lang, "share.newest"));
    }
    failed(ui, cx, GET);
    failed(ui, cx, TAKE);
    delete(ui, cx, version, bytes);
}

/// Deleting the kept copy: asked first, with what goes and what stays.
fn delete(ui: &mut Ui, cx: &mut Cx<'_>, version: &str, bytes: u64) {
    let (lang, t) = (cx.lang, cx.t);
    let id = Id::unique("share-delete");
    let mut asking: bool = ui.data(|d| d.get_temp(id)).unwrap_or(false);
    ui.add_space(14.0);
    if asking {
        panel(ui, &t, |ui| {
            note(ui, RichText::new(say(lang, "share.forget.sure", &[version, &size(bytes)])).family(strong()).size(tokens::SECTION).color(t.ink));
            ui.add_space(6.0);
            para(ui, &t, tr(lang, "share.forget.about"));
            ui.add_space(16.0);
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing = egui::vec2(12.0, 10.0);
                if danger_button(ui, &t, tr(lang, "share.forget"), !runs(cx, FORGET) && !runs(cx, GIVE)).clicked() {
                    cx.orders.push(job(FORGET, &["forget"]));
                    asking = false;
                }
                if button(ui, &t, tr(lang, "share.forget.no"), false, true).clicked() {
                    asking = false;
                }
            });
        });
    } else {
        asking = danger_button(ui, &t, tr(lang, "share.forget"), !runs(cx, GIVE)).clicked();
    }
    ui.data_mut(|d| d.insert_temp(id, asking));
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::catalog::Lang;

    #[test]
    fn what_the_module_says_reads() {
        let h =
            Here::read("copy 0.333.0 270000000 9\nplace drive 5 /run/media/u/MY USB\nplace home - /home/u\nfound 0.333.1 /run/media/u/MY USB/333-0.333.1\n");
        assert_eq!(h.copy, Some(("0.333.0".into(), 270_000_000)));
        assert_eq!(h.places.first().map(|p| (p.free, p.path.as_str())), Some((Some(5), "/run/media/u/MY USB")));
        assert_eq!(h.places.get(1).and_then(|p| p.free), None);
        assert_eq!(h.found, [("0.333.1".to_string(), "/run/media/u/MY USB/333-0.333.1".to_string())]);
        assert_eq!(Here::read("copy none\n").copy, None);
        assert_eq!(h.shown().len(), 2);
        assert_eq!(h.shown().first().and_then(|p| h.holds(p)), Some("0.333.1"));
        assert_eq!(value("at 1 9\nat 4 9\n", "at"), Some("4 9"));
    }

    #[test]
    fn a_refused_copy_is_offered_again_only_after_it_left() {
        assert!(refuses("at 1 9\ntrouble changed install/x.exe\n") && refuses("trouble unsigned /x") && refuses("trouble missing a"));
        assert!(!refuses("trouble room 1 2") && !refuses("trouble offline x"));
        let with = Here::read("copy none\nfound 0.333.0 /media/A/333-0.333.0\n");
        let gone = Here::read("copy none\n");
        let r = |path: Option<&str>| vec![Refused { path: path.map(str::to_string), seen: false, said: String::new() }];
        let drive = still_refused(r(Some("/media/A/333-0.333.0")), &with);
        assert_eq!(drive.len(), 1);
        assert!(still_refused(drive, &gone).is_empty());
        // A folder no drive holds was written by hand, and stays refused.
        assert_eq!(still_refused(r(Some("/tmp/x")), &gone).len(), 1);
        // A good one taken after it leaves only the one still on the drive.
        assert!(after_a_good_one([r(Some("/tmp/x")), r(None)].concat()).is_empty());
        assert_eq!(after_a_good_one(still_refused(r(Some("/media/A/333-0.333.0")), &with)).len(), 1);
        // The kept copy is refused until it is deleted.
        assert_eq!(still_refused(r(None), &Here::read("copy 0.333.0 9 9\n")).len(), 1);
        assert!(still_refused(r(None), &gone).is_empty());
    }

    #[test]
    fn a_number_stands_in_four_lines() {
        assert_eq!(in_lines(&"0123456789abcdef".repeat(4)), ["0123 4567 89ab cdef"; 4].join("\n"));
    }

    #[test]
    fn every_trouble_and_system_has_its_words() {
        let codes = ["none", "not-a-copy", "room", "no-folder", "inside", "busy", "held", "offline", "download", "files"];
        let keys = codes
            .iter()
            .map(|c| format!("share.bad.{c}"))
            .chain(["unsigned", "changed", "missing", "extra"].iter().map(|c| format!("share.why.{c}")))
            .chain(SYSTEMS.iter().map(|(k, _)| (*k).to_string()));
        let keys = keys.chain(["drive", "downloads", "desktop", "documents", "home"].iter().skip(1).map(|k| format!("share.place.{k}")));
        for key in keys.chain([GET, TAKE, GIVE].iter().map(|k| format!("{k}.at"))) {
            for lang in Lang::ALL {
                assert_ne!(tr(lang, &key), key, "{key} missing");
            }
        }
    }
}
