//! What `333-nano` and the modules can do that few people need, behind expert mode:
//! every command of theirs that has no place of its own in the window has a row
//! here, under one of four headings. A row opens the fields its command takes, runs
//! it, and says what came of it. One that cannot be taken back asks once more.
//!
//! [`PLACES`] names where each command of the nano is in the window; a test holds
//! it to what `333-nano help` lists, so a new command cannot be left out.

use super::pages::{self, Page};
use super::share;
use super::{Cx, choose, explained, open_state, setting};
use crate::catalog::{from_nano, say, tr};
use crate::jobs::{Done, Job, Secret, Step};
use crate::link::Order;
use crate::ui::fonts::strong;
use crate::ui::tokens;
use crate::ui::widgets::{self, button, card, danger_button, divider, field, para, password, quiet_button, section, segments, switch};
use egui::{FontFamily, Id, Label, RichText, Ui, vec2};
use n333_modkit::kept::Place;
use n333_modkit::{Registry, TRANSPORTS};

/// The headings.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Group {
    Modules,
    Board,
    Name,
    Files,
}

const GROUPS: [(Group, &str); 4] =
    [(Group::Modules, "tools.modules"), (Group::Board, "tools.board"), (Group::Name, "tools.name"), (Group::Files, "tools.files")];

/// What a command is given.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Takes {
    /// Words, with this hint.
    Words(&'static str),
    /// The board's name, filled in when one is plugged in.
    Board,
    /// A file.
    File,
    /// A folder.
    Folder,
    /// Typed into the command, never shown and never kept.
    Hidden(&'static str),
}

/// One field: its catalogue key, what it takes, and whether it must be filled.
type Field = (&'static str, Takes, bool);

/// How the row of a command shows what came of it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Says {
    /// The nano's own words.
    Nano,
    /// Lines of a program, as they are.
    Lines,
    /// The words of the module that hands 333 on.
    Share,
}

/// A command with a row of its own.
#[derive(Debug)]
struct Tool {
    /// Its catalogue key; the sentence under it is `<key>.about`, its button `<key>.go`.
    key: &'static str,
    group: Group,
    /// The module it is a command of.
    of: Option<&'static str>,
    fields: &'static [Field],
    /// The command itself, before what the fields hold.
    words: &'static [&'static str],
    /// Asked once more first, with `<key>.sure`.
    asks: bool,
    says: Says,
}

const fn tool(key: &'static str, group: Group, of: Option<&'static str>, words: &'static [&'static str], fields: &'static [Field]) -> Tool {
    Tool { key, group, of, fields, words, asks: false, says: Says::Nano }
}

const ID: Field = ("tools.field.board", Takes::Board, true);

const TOOLS: [Tool; 17] = [
    Tool { says: Says::Lines, ..tool("tools.sources", Group::Modules, None, &["module", "source", "list"], &[]) },
    tool(
        "tools.source",
        Group::Modules,
        None,
        &["module", "source", "add"],
        &[("tools.field.url", Takes::Words("https://"), true), ("tools.field.key", Takes::Words("333key:1:..."), true)],
    ),
    Tool { says: Says::Lines, ..tool("tools.board.status", Group::Board, Some("esp32"), &["esp32", "status"], &[]) },
    Tool { says: Says::Lines, ..tool("tools.board.log", Group::Board, Some("esp32"), &["esp32", "log", "--for", "20"], &[]) },
    Tool { says: Says::Lines, ..tool("tools.board.bench", Group::Board, Some("esp32"), &["esp32", "bench"], &[]) },
    tool("tools.board.leave", Group::Board, Some("esp32"), &["esp32", "leave-wifi"], &[]),
    tool("tools.board.records", Group::Board, Some("esp32"), &["esp32", "records"], &[ID, ("tools.field.count", Takes::Words("64"), false)]),
    tool("tools.board.cross", Group::Board, Some("esp32"), &["esp32", "cross"], &[ID]),
    Tool {
        asks: true,
        ..tool("tools.board.watch", Group::Board, Some("esp32"), &["esp32", "setup", "--watch"], &[("tools.field.watch", Takes::Words("300"), true)])
    },
    Tool { asks: true, ..tool("tools.board.update", Group::Board, Some("esp32"), &["esp32", "update"], &[("tools.field.image", Takes::File, true)]) },
    Tool { asks: true, ..tool("tools.board.flash", Group::Board, Some("esp32"), &["esp32", "flash"], &[("tools.field.image", Takes::File, true)]) },
    Tool { asks: true, ..tool("tools.rotate", Group::Name, None, &["rotate"], &[("tools.field.backup", Takes::Hidden("333backup1 ..."), true)]) },
    Tool { asks: true, ..tool("tools.retire", Group::Name, None, &["retire"], &[("tools.field.sure", Takes::Hidden("333..."), true)]) },
    Tool { says: Says::Share, ..tool("tools.check", Group::Files, Some("share"), &["share", "--lines", "check"], &[("tools.field.given", Takes::File, true)]) },
    Tool {
        says: Says::Share,
        ..tool("tools.give", Group::Files, Some("share"), &["share", "--lines", "give"], &[("tools.field.folder", Takes::Folder, true)])
    },
    tool("tools.collision", Group::Files, None, &["collision"], &[("tools.field.first", Takes::File, true), ("tools.field.second", Takes::File, true)]),
    tool("tools.canary", Group::Files, None, &["canary"], &[("tools.field.message", Takes::File, true), ("tools.field.signature", Takes::File, true)]),
];

/// A setting of a module that has no switch of its own in the window: the module, the
/// key, what stands in an empty field, and whether it takes several lines.
const SETTINGS: [(&str, &str, &str, bool); 16] = [
    ("archive", "keep", "2y", false),
    ("archive", "every", "111", false),
    ("archive", "from", "network", false),
    ("archive", "trust", "333...", false),
    ("archive", "bucket", "https://s3.example.com NAME REGION", false),
    ("archive", "upload", "1", false),
    ("meet", "listen", "0.0.0.0:3330", false),
    ("update", "minutes", "333", false),
    ("update", "mirror", "https://", true),
    ("share", "every", "24", false),
    ("tor", "tor", "/usr/bin/tor", false),
    ("tor", "lyrebird", "/usr/bin/lyrebird", false),
    ("tor", "snowflake", "/usr/bin/snowflake-client", false),
    ("arti", "lyrebird", "/usr/bin/lyrebird", false),
    ("arti", "snowflake", "/usr/bin/snowflake-client", false),
    ("esp32", "images", "/usr/lib/333/esp32", false),
];

/// Where the window has each command `333-nano help` lists, for whoever looks for it.
#[cfg(test)]
const PLACES: [(&str, &str); 35] = [
    ("offline", "Name: signing files, and a computer without the internet"),
    ("begin", "first screen: another network"),
    ("join", "first screen: an invitation"),
    ("enter", "first screen"),
    ("start", "Connection: the node's switch"),
    ("stop", "Connection: the node's switch"),
    ("status", "first screen, and expert mode"),
    ("invite", "Connection: an invitation"),
    ("affiliation", "Name"),
    ("message", "Name"),
    ("vpn", "Connection"),
    ("kill-switch", "Connection"),
    ("direct", "Connection"),
    ("reset settings", "Settings: the last row"),
    ("reset all", "Settings: the last row"),
    ("uninstall", "Settings: the last row"),
    ("help", "the manual"),
    ("version", "Settings: the version"),
    ("run", "Connection: the node's switch (the window has no terminal)"),
    ("restore", "first screen"),
    ("collision", "tools.collision"),
    ("canary", "tools.canary"),
    ("backup", "Name: the backup"),
    ("rotate", "tools.rotate"),
    ("retire", "tools.retire"),
    ("node", "Name: my nodes"),
    ("move", "Name: a new name"),
    ("update", "Settings: the version"),
    ("module add", "Settings: another module"),
    ("module remove|reinstall|update|rollback", "Tools: the module's row"),
    ("module list", "Tools: the modules"),
    ("module set", "Tools: the module's settings"),
    ("module on|off", "Settings: the module's switch"),
    ("module source add", "tools.source"),
    ("module source official", "Tools: the official source"),
];

/// The row of the settings that leads here.
pub(super) fn door(ui: &mut Ui, cx: &mut Cx<'_>) {
    let (lang, t) = (cx.lang, cx.t);
    ui.add_space(t.look.gap_card);
    let press = |ui: &mut Ui| button(ui, &t, tr(lang, "tools.open"), false, true).clicked();
    if card(ui, &t, |ui| setting(ui, cx, tr(lang, "tools.title"), tr(lang, "tools.about"), press)) {
        pages::open(ui, Page::Tools);
    }
}

fn job_of(cx: &Cx<'_>, kind: &str) -> Option<Done> {
    cx.snap.jobs.iter().find(|j| j.kind == kind).cloned()
}

/// The nano run with `words`, its end kept under `kind`.
pub(super) fn order(kind: &str, words: Vec<String>, input: Option<Secret>) -> Order {
    Order::Job(Job { kind: kind.into(), steps: vec![Step::Nano(words)], after: Vec::new(), env: Vec::new(), input, held: false })
}

/// The kind of the job of `tool`.
fn kind(tool: &Tool) -> String {
    format!("tool.{}", tool.key)
}

/// What the board plugged in is called, when it has a name.
fn board(cx: &Cx<'_>) -> Option<String> {
    let value = cx.snap.status.as_ref()?.module("esp32")?.value("board")?;
    match value.split(' ').collect::<Vec<_>>().as_slice() {
        ["on", _, _, id, ..] => Some((*id).to_string()),
        _ => None,
    }
}

/// Whether this row's field is asked for: a backup this computer keeps is not typed.
fn asked(cx: &Cx<'_>, tool: &Tool) -> bool {
    tool.key != "tools.rotate" || !matches!(cx.snap.backup, Some(Place::Computer | Place::Folder))
}

/// A field that takes a path, with the button that opens the system's window.
fn path(ui: &mut Ui, cx: &Cx<'_>, id: Id, text: &mut String, folder: bool) {
    let (lang, t) = (cx.lang, cx.t);
    if let Some(choose::Chosen::Path(p)) = choose::answer(ui, id) {
        *text = p;
    }
    let word = tr(lang, "tools.choose");
    let press = widgets::row(ui, t.look.control, |ui| drop(field(ui, &t, text, "", ui.available_width(), 1)), |ui| button(ui, &t, word, false, true).clicked());
    if press {
        choose::ask(ui, id, word, !folder);
    }
}

/// `text` with each line once: seven modules of one source that is away say it seven times.
fn once(text: &str) -> String {
    let mut seen = std::collections::HashSet::new();
    text.lines().filter(|l| l.trim().is_empty() || seen.insert(*l)).collect::<Vec<_>>().join("\n")
}

/// What came of the last run.
fn came(ui: &mut Ui, cx: &Cx<'_>, says: Says, j: &Done) {
    let (lang, t) = (cx.lang, cx.t);
    ui.add_space(tokens::GAP);
    if j.running {
        widgets::wait_run(ui, &t);
        ui.add_space(tokens::GAP);
        return;
    }
    let text = match says {
        Says::Share if j.ok => share::plainly(cx, &j.said),
        Says::Share => share::trouble(cx, &j.said, false),
        Says::Nano | Says::Lines => once(&from_nano(lang, &j.said)),
    };
    let text = if text.trim().is_empty() && j.ok { tr(lang, "tools.done").to_string() } else { text };
    if says == Says::Lines && j.ok {
        egui::ScrollArea::vertical().id_salt(&j.kind).max_height(280.0).show(ui, |ui| {
            ui.add(Label::new(RichText::new(&text).family(FontFamily::Monospace).size(t.look.meta).color(t.ink)).wrap().selectable(true));
        });
        widgets::copy(ui, &t, &text, (tr(lang, "copy"), tr(lang, "copied")));
    } else {
        ui.add(Label::new(RichText::new(text).size(t.look.label).color(if j.ok { t.ink } else { t.bad })).wrap().selectable(true));
    }
    ui.add_space(tokens::GAP + 6.0);
}

/// The fields a command takes, each under its name.
fn fields(ui: &mut Ui, cx: &Cx<'_>, tool: &Tool, id: Id, texts: &mut [String]) {
    let (lang, t) = (cx.lang, cx.t);
    for ((name, takes, _), text) in tool.fields.iter().zip(texts) {
        widgets::note(ui, RichText::new(tr(lang, name)).size(t.look.meta).color(t.dim));
        ui.add_space(4.0);
        match takes {
            Takes::Words(hint) => drop(field(ui, &t, text, hint, ui.available_width(), 1)),
            Takes::Board => {
                if text.is_empty() {
                    *text = board(cx).unwrap_or_default();
                }
                drop(field(ui, &t, text, "333...", ui.available_width(), 1));
            }
            Takes::Hidden(hint) => drop(password(ui, &t, text, hint, ui.available_width())),
            Takes::File | Takes::Folder => path(ui, cx, id.with(name), text, *takes == Takes::Folder),
        }
        ui.add_space(tokens::GAP);
    }
}

/// Whether to run `tool` now that its button was pressed (`run`): one that asks
/// first does it once more, and waits for the answer.
fn sure(ui: &Ui, cx: &Cx<'_>, tool: &Tool, sure: Id, mut run: bool) -> bool {
    let (lang, t) = (cx.lang, cx.t);
    if run && tool.asks {
        ui.data_mut(|d| d.insert_temp(sure, true));
        run = false;
    }
    if open_state(ui, sure) {
        let answer = widgets::ask(
            ui,
            &t,
            sure.with("ask"),
            tr(lang, tool.key),
            tr(lang, &format!("{}.sure", tool.key)),
            tr(lang, &format!("{}.go", tool.key)),
            tr(lang, "tools.keep"),
        );
        if let Some(yes) = answer {
            ui.data_mut(|d| d.remove_temp::<bool>(sure));
            run = yes;
        }
    }
    run
}

/// The row of one command.
fn row(ui: &mut Ui, cx: &mut Cx<'_>, tool: &Tool) {
    let (lang, t) = (cx.lang, cx.t);
    let id = Id::unique(("tool", tool.key));
    let kind = kind(tool);
    let job = job_of(cx, &kind);
    let busy = job.as_ref().is_some_and(|j| j.running);
    let takes = !tool.fields.is_empty() && asked(cx, tool);
    let mut open = open_state(ui, id);
    let go = tr(lang, &format!("{}.go", tool.key));
    let word = match (takes, open) {
        (true, true) => tr(lang, "tools.close"),
        _ => go,
    };
    let pressed = explained(ui, cx, tool.key, tr(lang, tool.key), tr(lang, &format!("{}.about", tool.key)), |ui| button(ui, &t, word, false, !busy).clicked());
    let mut run = pressed && !takes;
    if pressed && takes {
        open = !open;
        ui.data_mut(|d| d.insert_temp(id, open));
    }
    let mut texts: Vec<String> = ui.data(|d| d.get_temp(id.with("texts"))).unwrap_or_else(|| vec![String::new(); tool.fields.len()]);
    if takes && open {
        fields(ui, cx, tool, id, &mut texts);
        let whole = tool.fields.iter().zip(&texts).all(|((.., must), text)| !must || !text.trim().is_empty());
        run = if tool.asks { danger_button(ui, &t, go, whole && !busy).clicked() } else { button(ui, &t, go, true, whole && !busy).clicked() };
        ui.add_space(tokens::GAP + 4.0);
    }
    run = sure(ui, cx, tool, id.with("sure"), run);
    if run {
        cx.orders.push(command(tool, &kind, if takes { &texts } else { &[] }));
        // What was typed into it is held no longer than it runs.
        for ((_, takes, _), text) in tool.fields.iter().zip(&mut texts) {
            if matches!(takes, Takes::Hidden(_)) {
                text.clear();
            }
        }
    }
    ui.data_mut(|d| d.insert_temp(id.with("texts"), texts));
    if let Some(j) = job {
        came(ui, cx, tool.says, &j);
    }
}

/// The job that runs `tool` with what its fields hold.
fn command(tool: &Tool, kind: &str, texts: &[String]) -> Order {
    let mut words: Vec<String> = tool.words.iter().map(|w| (*w).to_string()).collect();
    let mut input = None;
    for ((_, takes, _), text) in tool.fields.iter().zip(texts) {
        match takes {
            Takes::Hidden(_) => input = Some(Secret(text.trim().to_string())),
            _ if text.trim().is_empty() => {}
            _ => words.push(text.trim().to_string()),
        }
    }
    order(kind, words, input)
}

/// What of the modules' files the window shows, read once a second.
#[derive(Clone, Debug, Default)]
struct Shelf {
    /// The version each module can go back to.
    before: Vec<(String, String)>,
    /// Whether the official source is trusted.
    official: bool,
}

fn shelf(ui: &Ui, cx: &Cx<'_>) -> Shelf {
    let (id, now) = (Id::unique("tools-shelf"), ui.input(|i| i.time));
    if let Some((at, s)) = ui.data(|d| d.get_temp::<(f64, Shelf)>(id)).filter(|(at, _)| now - at < 1.0) {
        let _ = at;
        return s;
    }
    let reg = Registry::of_home(cx.home);
    let before = reg.previous().modules().unwrap_or_default().into_iter().map(|m| (m.name, m.version)).collect();
    let s = Shelf { before, official: !reg.official_off() };
    ui.data_mut(|d| d.insert_temp(id, (now, s.clone())));
    s
}

/// The job of everything done to modules here: one at a time.
const MODULES: &str = "tool.module";

/// Every module of this home: its version, what can be done with it, and its settings.
fn modules(ui: &mut Ui, cx: &mut Cx<'_>) {
    let (lang, t) = (cx.lang, cx.t);
    let shelf = shelf(ui, cx);
    let job = job_of(cx, MODULES);
    let busy = job.as_ref().is_some_and(|j| j.running);
    let mine = |w: &[&str]| order(MODULES, w.iter().map(|w| (*w).to_string()).collect(), None);
    section(ui, &t, tr(lang, "tools.installed"));
    card(ui, &t, |ui| {
        let word = tr(lang, "tools.update_all.go");
        if setting(ui, cx, tr(lang, "tools.update_all"), tr(lang, "tools.update_all.about"), |ui| button(ui, &t, word, false, !busy).clicked()) {
            cx.orders.push(mine(&["module", "update"]));
        }
        if let Some(j) = &job {
            came(ui, cx, Says::Nano, j);
        }
        for (name, version) in cx.snap.installed.clone() {
            divider(ui, &t);
            one(ui, cx, &shelf, busy, &name, &version);
        }
    });
    section(ui, &t, tr(lang, "tools.source.section"));
    card(ui, &t, |ui| {
        let (name, about) = (tr(lang, "tools.official"), tr(lang, "tools.official.about"));
        if setting(ui, cx, name, about, |ui| switch(ui, &t, Id::unique("tools-official"), shelf.official, !busy, name).clicked()) {
            cx.orders.push(mine(&["module", "source", "official", if shelf.official { "off" } else { "on" }]));
            ui.data_mut(|d| d.remove_temp::<(f64, Shelf)>(Id::unique("tools-shelf")));
        }
        for tool in TOOLS.iter().filter(|x| x.group == Group::Modules) {
            divider(ui, &t);
            row(ui, cx, tool);
        }
    });
}

/// The example under the setting `of` (its module and key): `hint`, but how often it
/// looks as it is now, which a home of 0.333.7 and before may have said in hours.
fn example(cx: &Cx<'_>, of: (&str, &str), hint: &str) -> String {
    if of == ("update", "minutes") { cx.snap.update.rule.minutes.to_string() } else { hint.into() }
}

/// One module: its name and version, and open, its settings and what can be done.
fn one(ui: &mut Ui, cx: &mut Cx<'_>, shelf: &Shelf, busy: bool, name: &str, version: &str) {
    let (lang, t) = (cx.lang, cx.t);
    let id = Id::unique(("tools-module", name));
    let mut open = open_state(ui, id);
    let word = tr(lang, if open { "tools.close" } else { "tools.more" });
    if setting(ui, cx, &super::modules::called(cx, name), &format!("{name} {version}"), |ui| quiet_button(ui, &t, word).clicked()) {
        open = !open;
        ui.data_mut(|d| d.insert_temp(id, open));
    }
    if !open {
        return;
    }
    for (_, key, hint, many) in SETTINGS.iter().filter(|s| s.0 == name) {
        let hint = say(cx.lang, "tools.example", &[&example(cx, (name, key), hint)]);
        value(ui, cx, name, key, &hint, *many);
    }
    if name == "archive" {
        bucket_keys(ui, cx);
    }
    any(ui, cx, name);
    let before = shelf.before.iter().find(|b| b.0 == name).map(|b| b.1.clone());
    let mut words: Option<Vec<&str>> = None;
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing = vec2(tokens::GAP, tokens::GAP);
        for (key, verb) in [("tools.update", "update"), ("tools.reinstall", "reinstall")] {
            if button(ui, &t, tr(lang, key), false, !busy).clicked() {
                words = Some(vec!["module", verb, name]);
            }
        }
        if let Some(v) = &before
            && button(ui, &t, &say(lang, "tools.rollback", &[v]), false, !busy).clicked()
        {
            words = Some(vec!["module", "rollback", name]);
        }
        // The Tor the node goes through is left by choosing another way to connect.
        let in_use = cx.snap.way.as_ref().is_some_and(|s| s.way == n333_modkit::Way::Tor(name.to_string()));
        if !(TRANSPORTS.contains(&name) && in_use) && danger_button(ui, &t, tr(lang, "tools.remove"), !busy).clicked() {
            ui.data_mut(|d| d.insert_temp(id.with("sure"), true));
        }
    });
    if open_state(ui, id.with("sure")) {
        let title = say(lang, "tools.remove.sure", &[&super::modules::called(cx, name)]);
        let answer = widgets::ask(ui, &t, id.with("ask"), &title, tr(lang, "tools.remove.about"), tr(lang, "tools.remove"), tr(lang, "tools.keep"));
        if let Some(yes) = answer {
            ui.data_mut(|d| d.remove_temp::<bool>(id.with("sure")));
            words = words.or_else(|| yes.then(|| vec!["module", "remove", name]));
        }
    }
    if let Some(w) = words {
        cx.orders.push(order(MODULES, w.into_iter().map(String::from).collect(), None));
    }
    ui.add_space(tokens::GAP * 2.0);
}

/// What `mod.NAME.KEY` is set to, one value a line.
fn set_to(cx: &Cx<'_>, name: &str, key: &str) -> String {
    let full = format!("mod.{name}.{key}");
    cx.snap.settings.modules.iter().filter(|(k, _)| *k == full).map(|(_, v)| v.as_str()).collect::<Vec<_>>().join("\n")
}

/// A field for one setting of a module, and the button that saves it once it differs.
fn value(ui: &mut Ui, cx: &mut Cx<'_>, name: &str, key: &str, hint: &str, many: bool) {
    let (lang, t) = (cx.lang, cx.t);
    let id = Id::unique(("tools-value", name, key));
    let saved = set_to(cx, name, key);
    let (mut text, was): (String, String) = ui.data(|d| d.get_temp(id)).unwrap_or_else(|| (saved.clone(), saved.clone()));
    // Changed elsewhere: what is there now shows, unless something is being typed.
    if was != saved && text == was {
        text.clone_from(&saved);
    }
    let label = format!("tools.set.{name}.{key}");
    widgets::note(ui, RichText::new(tr(lang, &label)).size(t.look.label).color(t.ink));
    ui.add_space(2.0);
    para(ui, &t, tr(lang, &format!("{label}.about")));
    ui.add_space(6.0);
    let differs = text.trim() != saved;
    let save = if many {
        field(ui, &t, &mut text, hint, ui.available_width(), 2);
        differs && {
            ui.add_space(4.0);
            button(ui, &t, tr(lang, "tools.save"), true, true).clicked()
        }
    } else {
        widgets::row(
            ui,
            t.look.control,
            |ui| drop(field(ui, &t, &mut text, hint, ui.available_width(), 1)),
            |ui| differs && button(ui, &t, tr(lang, "tools.save"), true, true).clicked(),
        )
    };
    if save {
        let values = text.lines().map(str::trim).filter(|l| !l.is_empty()).map(String::from).collect();
        cx.orders.push(Order::Set(name.into(), key.into(), values));
    }
    ui.data_mut(|d| d.insert_temp(id, (text, saved)));
    ui.add_space(16.0);
}

/// The two keys of the archive's bucket, kept where the archive reads them and shown
/// nowhere again.
fn bucket_keys(ui: &mut Ui, cx: &Cx<'_>) {
    let (lang, t) = (cx.lang, cx.t);
    let id = Id::unique("tools-bucket-keys");
    let file = Registry::of_home(cx.home).data("archive").join("s3-key");
    let (mut key, mut secret): (String, String) = ui.data(|d| d.get_temp(id)).unwrap_or_default();
    widgets::note(ui, RichText::new(tr(lang, "tools.keys")).size(t.look.label).color(t.ink));
    ui.add_space(2.0);
    para(ui, &t, tr(lang, if file.is_file() { "tools.keys.there" } else { "tools.keys.about" }));
    ui.add_space(6.0);
    field(ui, &t, &mut key, "S3_ACCESS_KEY_ID", ui.available_width(), 1);
    ui.add_space(6.0);
    let whole = !key.trim().is_empty() && !secret.trim().is_empty();
    let save = widgets::row(
        ui,
        t.look.control,
        |ui| drop(password(ui, &t, &mut secret, "S3_SECRET_ACCESS_KEY", ui.available_width())),
        |ui| whole && button(ui, &t, tr(lang, "tools.save"), true, true).clicked(),
    );
    if save && keep_keys(&file, key.trim(), secret.trim()).is_ok() {
        (key, secret) = Default::default();
    }
    ui.data_mut(|d| d.insert_temp(id, (key, secret)));
    ui.add_space(16.0);
}

/// Writes the bucket's keys into a file only this user reads.
fn keep_keys(file: &std::path::Path, key: &str, secret: &str) -> std::io::Result<()> {
    use std::io::Write;
    if let Some(dir) = file.parent() {
        std::fs::create_dir_all(dir)?;
    }
    let _ = std::fs::remove_file(file);
    n333_modkit::os::create_private(file)?.write_all(format!("{key}\n{secret}\n").as_bytes())
}

/// A setting the window has no words for: its key and its values, and those that are set.
fn any(ui: &mut Ui, cx: &mut Cx<'_>, name: &str) {
    let (lang, t) = (cx.lang, cx.t);
    let id = Id::unique(("tools-any", name));
    let mut open = open_state(ui, id);
    if widgets::edge_button(ui, &t, tr(lang, "tools.any")).clicked() {
        open = !open;
        ui.data_mut(|d| d.insert_temp(id, open));
    }
    if open {
        let begins = format!("mod.{name}.");
        let set: Vec<String> = cx.snap.settings.modules.iter().filter_map(|(k, v)| Some(format!("{} {v}", k.strip_prefix(&begins)?))).collect();
        if !set.is_empty() {
            ui.add(Label::new(RichText::new(set.join("\n")).family(FontFamily::Monospace).size(t.look.meta).color(t.dim)).wrap().selectable(true));
            ui.add_space(6.0);
        }
        let (mut key, mut text): (String, String) = ui.data(|d| d.get_temp(id.with("texts"))).unwrap_or_default();
        field(ui, &t, &mut key, tr(lang, "tools.any.key"), ui.available_width(), 1);
        ui.add_space(6.0);
        field(ui, &t, &mut text, tr(lang, "tools.any.value"), ui.available_width(), 2);
        ui.add_space(6.0);
        para(ui, &t, tr(lang, "tools.any.about"));
        ui.add_space(6.0);
        if button(ui, &t, tr(lang, "tools.save"), false, n333_modkit::frame::valid_key(key.trim())).clicked() {
            let values = text.lines().map(str::trim).filter(|l| !l.is_empty()).map(String::from).collect();
            cx.orders.push(Order::Set(name.into(), key.trim().into(), values));
            (key, text) = Default::default();
        }
        ui.data_mut(|d| d.insert_temp(id.with("texts"), (key, text)));
    }
    ui.add_space(tokens::GAP);
}

/// Whether the module a command belongs to is in this home.
fn there(cx: &Cx<'_>, of: Option<&str>) -> bool {
    of.is_none_or(|m| cx.snap.installed.iter().any(|(n, _)| n == m))
}

/// The page.
pub(super) fn show(ui: &mut Ui, cx: &mut Cx<'_>) {
    let (lang, t) = (cx.lang, cx.t);
    ui.add(Label::new(RichText::new(tr(lang, "tools.title")).family(strong()).size(t.look.hero).color(t.ink)).selectable(false));
    ui.add_space(8.0);
    para(ui, &t, tr(lang, "tools.lede"));
    ui.add_space(16.0);
    let id = Id::unique("tools-group");
    let groups: Vec<(Group, &str)> = GROUPS
        .iter()
        .filter(|(g, _)| *g == Group::Modules || TOOLS.iter().any(|x| x.group == *g && there(cx, x.of)))
        .map(|(g, key)| (*g, tr(lang, key)))
        .collect();
    let mut group: Group = ui.data(|d| d.get_temp(id)).unwrap_or(Group::Modules);
    if let Some(g) = segments(ui, &t, id.with("tray"), &groups, group) {
        group = g;
        ui.data_mut(|d| d.insert_temp(id, g));
    }
    if group == Group::Modules {
        modules(ui, cx);
        return;
    }
    ui.add_space(t.look.gap_card);
    let tools: Vec<&Tool> = TOOLS.iter().filter(|x| x.group == group && there(cx, x.of)).collect();
    card(ui, &t, |ui| {
        for (i, tool) in tools.into_iter().enumerate() {
            if i > 0 {
                divider(ui, &t);
            }
            row(ui, cx, tool);
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::catalog::Lang;

    #[test]
    fn every_command_of_the_nano_has_a_place_in_the_window() {
        for line in help().lines().filter(|l| l.starts_with("  ") && !l.starts_with("  --") && !l.starts_with("   ")) {
            let line = line.trim();
            let known = PLACES.iter().any(|(c, _)| line.split([' ', ',']).next() == c.split(' ').next() && line.starts_with(c));
            assert!(known || line.starts_with("MODULE"), "{line:?} is nowhere in the window");
        }
        for (_, place) in PLACES.iter().filter(|(_, p)| p.starts_with("tools.")) {
            assert!(TOOLS.iter().any(|t| t.key == *place), "{place}");
        }
    }

    /// The nano's help, as its catalogue has it.
    fn help() -> String {
        let all = include_str!("../../../crates/nano/catalog.txt");
        let line = all.lines().find_map(|l| l.strip_prefix("usage = ")).unwrap_or_default();
        line.replace("\\n", "\n")
    }

    #[test]
    fn everything_here_has_its_words_in_each_language() {
        let mut keys: Vec<String> = Vec::new();
        for t in &TOOLS {
            keys.extend([t.key.to_string(), format!("{}.about", t.key), format!("{}.go", t.key)]);
            keys.extend(t.asks.then(|| format!("{}.sure", t.key)));
            keys.extend(t.fields.iter().map(|f| f.0.to_string()));
        }
        for (name, key, ..) in SETTINGS {
            keys.extend([format!("tools.set.{name}.{key}"), format!("tools.set.{name}.{key}.about")]);
        }
        keys.extend(GROUPS.iter().map(|g| g.1.to_string()));
        for lang in Lang::ALL {
            for k in &keys {
                assert_ne!(tr(lang, k), k, "{lang:?} has no {k}");
            }
        }
    }

    #[test]
    fn a_command_is_what_its_fields_hold_and_a_secret_is_typed_into_it() {
        let words = |o: Order| match o {
            Order::Job(j) => (j.steps.into_iter().map(|Step::Nano(w)| w.join(" ")).collect::<String>(), j.input),
            _ => Default::default(),
        };
        let of = |key: &str| TOOLS.iter().find(|t| t.key == key);
        let records = of("tools.board.records").map(|t| words(command(t, "k", &["333ab".into(), " ".into()])));
        assert_eq!(records, Some(("esp32 records 333ab".into(), None)));
        let retire = of("tools.retire").map(|t| words(command(t, "k", &[" 333ab ".into()])));
        assert_eq!(retire, Some(("retire".into(), Some(Secret("333ab".into())))), "never in the words, which other programs can read");
    }

    #[test]
    fn the_bucket_keys_are_written_as_the_archive_reads_them() {
        let file = std::env::temp_dir().join(format!("n333-keys-{}", std::process::id())).join("s3-key");
        assert!(keep_keys(&file, "a", "b").is_ok() && keep_keys(&file, "c", "d").is_ok());
        assert_eq!(std::fs::read_to_string(&file).ok().as_deref(), Some("c\nd\n"));
        let _ = file.parent().map(std::fs::remove_dir_all);
    }
}
