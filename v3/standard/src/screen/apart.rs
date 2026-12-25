//! The user's computer without the internet. On this side, where the node runs: the
//! names prayed for from a file it made, what can be asked of it, and how this home's
//! own keys go there. On that side ([`desk`]) it is the first screen: the prayers it
//! makes ahead, and the place files are put in.

use super::files::{self, day, found, head, trouble, written};
use super::first::{ended, running};
use super::pages::{self, Page};
use super::{Cx, home, manual, me, name, with_mark};
use crate::catalog::{say, tr};
use crate::link::Order;
use crate::offline::{self, ASK, DO, DROP, Kit, LIST, MAKE, Said};
use crate::ui::fonts::strong;
use crate::ui::tokens;
use crate::ui::widgets::{self, Item, ask, button, card, divider, note, para, quiet_button, row, section};
use egui::{FontId, Id, Label, RichText, Ui, vec2};

/// What the module last listed: the names prayed for here, and on the computer without
/// the internet when its last file ends. Asked again when something changed that.
fn listed(ui: &Ui, cx: &mut Cx<'_>) -> Said {
    let id = Id::unique("offline-listed");
    let of = |kind: &str| ended(cx, kind).map_or(0, |d| d.run);
    let stamp = (of(DO), of(DROP), of(MAKE), cx.snap.names.own.first().cloned(), cx.snap.node == crate::link::Node::Running);
    if ui.data(|d| d.get_temp(id)).as_ref() != Some(&stamp) && !running(cx, LIST) {
        ui.data_mut(|d| d.insert_temp(id, stamp));
        cx.orders.push(Order::Job(offline::job(LIST, &["list"], None)));
    }
    if let Some(d) = ended(cx, LIST).filter(|d| d.ok) {
        let said = Said::read(&d.said);
        ui.data_mut(|d| d.insert_temp(id.with("said"), said.clone()));
        return said;
    }
    ui.data(|d| d.get_temp(id.with("said"))).unwrap_or_default()
}

/// The names prayed for here from a file.
pub(super) fn kits(ui: &Ui, cx: &mut Cx<'_>) -> Vec<Kit> {
    if cx.snap.offline || !files::there(cx) || !offline::holds(cx.home) {
        return Vec::new();
    }
    offline::beside(cx.snap).unwrap_or_else(|| listed(ui, cx).kits())
}

/// Whether the keys of this home's own name are on the other computer.
pub(super) fn away(ui: &Ui, cx: &mut Cx<'_>) -> bool {
    let own = cx.snap.names.own.first().cloned();
    own.is_some_and(|own| kits(ui, cx).iter().any(|k| k.name == own))
}

/// A name and what its prayers stand at.
fn one(ui: &mut Ui, cx: &Cx<'_>, k: &Kit) {
    let (lang, t) = (cx.lang, cx.t);
    ui.vertical(|ui| {
        let font = FontId::monospace(t.look.text);
        ui.add(Label::new(me::written(&home::short(&k.name), &font, t.seal_ink, t.ink)).selectable(false));
        ui.add_space(3.0);
        let words = say(lang, &format!("apart.state.{}", k.state), &[&day(cx, k.until)]);
        note(ui, RichText::new(words).size(t.look.meta).color(if k.wants(cx.now()) { t.bad } else { t.dim }));
    });
}

/// The part of the nodes' page: the names prayed for from a file, and the way to all of
/// it.
pub(super) fn among_nodes(ui: &mut Ui, cx: &mut Cx<'_>) {
    if !files::there(cx) {
        return;
    }
    let (lang, t) = (cx.lang, cx.t);
    let kits = kits(ui, cx);
    super::section_explained(ui, cx, /* i */ "apart.title");
    card(ui, &t, |ui| {
        for k in &kits {
            ui.add_space(12.0);
            row(ui, t.look.control, |ui| one(ui, cx, k), |ui| widgets::copy(ui, &t, &k.name, (tr(lang, "copy"), tr(lang, "copied"))));
            ui.add_space(12.0);
            divider(ui, &t);
        }
        let (words, about) = if kits.is_empty() { ("apart.door", tr(lang, "apart.door.about")) } else { ("apart.door.kits", "") };
        if Item::new(tr(lang, words)).icon("wifi-off").about(about).open(ui, &t) {
            pages::open(ui, Page::Apart);
        }
    });
}

/// The way to the page, a row among those of the name; whether there is one.
pub(super) fn door(ui: &mut Ui, cx: &mut Cx<'_>) -> bool {
    if !files::there(cx) || cx.snap.offline {
        return false;
    }
    let (now, t) = (cx.now(), cx.t);
    // Prayers that end soon are said before the user opens it.
    let ends = kits(ui, cx).into_iter().filter(|k| k.wants(now)).min_by_key(|k| k.until).map(|k| offline::ends(cx.lang, &k, now).0);
    let about = ends.unwrap_or_else(|| tr(cx.lang, "apart.door.about").to_string());
    let item = Item::new(tr(cx.lang, "apart.title")).icon("wifi-off").about(&about);
    if with_mark(ui, cx, "apart.title", item, |item, ui| item.open(ui, &t)) {
        pages::open(ui, Page::Apart);
    }
    true
}

/// The page, on the side where the node runs.
pub(super) fn show(ui: &mut Ui, cx: &mut Cx<'_>) {
    let (lang, t) = (cx.lang, cx.t);
    manual::under(ui, cx, "apart.title");
    if files::busy(ui) {
        // One thing at a time: what is done with the file, and nothing beside it.
        files::zone(ui, cx, "apart.put.about", false);
        return;
    }
    note(ui, RichText::new(tr(lang, "apart.about")).size(t.look.text).line_height(Some(25.0)).color(t.dim));
    let kits = kits(ui, cx);
    if !kits.is_empty() {
        section(ui, &t, tr(lang, "apart.kits"));
        for (i, k) in kits.iter().enumerate() {
            ui.add_space(if i > 0 { tokens::GAP } else { 0.0 });
            card(ui, &t, |ui| kit(ui, cx, k));
        }
        failed(ui, cx, DROP);
    }
    let own = cx.snap.names.own.first().cloned().unwrap_or_default();
    if kits.iter().any(|k| k.name == own) {
        if ended(cx, DO).is_none_or(|d| !d.said.contains("own went")) {
            leftover(ui, cx);
        }
    } else if listed(ui, cx).get("ended").is_some() {
        over(ui, cx);
    } else {
        bring(ui, cx, &own);
    }
    section(ui, &t, tr(lang, "apart.put"));
    files::zone(ui, cx, "apart.put.about", false);
    dropping(ui, cx);
}

/// This computer's name was ended: nothing is left to do with it.
fn over(ui: &mut Ui, cx: &Cx<'_>) {
    let (lang, t) = (cx.lang, cx.t);
    ui.add_space(t.look.gap_card);
    card(ui, &t, |ui| {
        ui.add_space(16.0);
        head(ui, &t, "circle-alert", t.bad, tr(lang, "apart.ended"));
        para(ui, &t, tr(lang, "apart.ended.about"));
        ui.add_space(16.0);
    });
}

/// A backup that is still on this computer though the keys are not.
fn leftover(ui: &mut Ui, cx: &mut Cx<'_>) {
    use n333_modkit::kept::Place;
    let t = cx.t;
    if matches!(cx.snap.backup, Some(Place::Computer | Place::Folder)) {
        ui.add_space(t.look.gap_card);
        card(ui, &t, |ui| {
            ui.add_space(16.0);
            files::forget(ui, cx);
            ui.add_space(16.0);
        });
    }
}

fn open_id(name: &str) -> Id {
    Id::unique(("apart-open", name.to_string()))
}

fn drop_id() -> Id {
    Id::unique("apart-drop")
}

/// One name prayed for here: until when, what can be asked for it, and its end here.
fn kit(ui: &mut Ui, cx: &mut Cx<'_>, k: &Kit) {
    let (lang, t) = (cx.lang, cx.t);
    ui.add_space(14.0);
    row(
        ui,
        t.look.control,
        |ui| one(ui, cx, k),
        |ui| {
            ui.spacing_mut().item_spacing.x = 0.0;
            if quiet_button(ui, &t, tr(lang, "nodes.remove")).clicked() {
                ui.data_mut(|d| d.insert_temp(drop_id(), k.name.clone()));
            }
            widgets::copy(ui, &t, &k.name, (tr(lang, "copy"), tr(lang, "copied")));
        },
    );
    if k.wants(cx.now()) {
        ui.add_space(8.0);
        para(ui, &t, tr(lang, "apart.more"));
    }
    ui.add_space(4.0);
    if k.state != "ended" {
        if button(ui, &t, tr(lang, "apart.ask"), false, true).clicked() {
            let open = super::open_state(ui, open_id(&k.name));
            ui.data_mut(|d| d.insert_temp(open_id(&k.name), !open));
        }
        if super::open_state(ui, open_id(&k.name)) {
            ui.add_space(8.0);
            wishes(ui, cx, &k.name);
        }
    }
    ui.add_space(10.0);
}

/// What only the backup on the other computer can sign, each as a request to it.
fn wishes(ui: &mut Ui, cx: &mut Cx<'_>, of: &str) {
    let (lang, t) = (cx.lang, cx.t);
    let mut wish: Option<Vec<String>> = None;
    for word in ["key", "move", "end"] {
        divider(ui, &t);
        let press = |ui: &mut Ui| quiet_button(ui, &t, tr(lang, "apart.ask.go")).clicked();
        if super::setting(ui, cx, tr(lang, &format!("files.wish.{word}")), tr(lang, &format!("files.wish.{word}.about")), press) {
            wish = Some(vec![word.to_string()]);
        }
        if word == "move" {
            let threes = name::choose(ui, cx, Id::unique("apart-threes"), n333_wire::MARK_STEP);
            ui.add_space(14.0);
            if let Some(w) = &mut wish
                && threes > n333_wire::MARK_STEP
            {
                w.extend(["--threes".into(), threes.to_string()]);
            }
        }
    }
    if let Some(wish) = wish {
        request(cx, &wish.iter().map(String::as_str).collect::<Vec<_>>(), of);
    }
    requested(ui, cx, of);
}

/// Asks the module for a request about `of`, into the folder files are put in.
fn request(cx: &mut Cx<'_>, wish: &[&str], of: &str) {
    let folder = super::letters::folder().map(|f| f.display().to_string()).unwrap_or_default();
    let own = cx.snap.names.own.iter().any(|n| n == of);
    let mut words = vec!["ask"];
    words.extend(wish);
    if !own || wish != ["bring"] {
        words.extend(["--of", of]);
    }
    words.push(&folder);
    cx.orders.push(Order::Job(offline::job(ASK, &words, None)));
}

/// The request that was made, and what to do with it.
fn requested(ui: &mut Ui, cx: &Cx<'_>, of: &str) {
    let (lang, t) = (cx.lang, cx.t);
    let Some(d) = ended(cx, ASK) else { return };
    let said = Said::read(&d.said);
    if !d.ok {
        failed(ui, cx, ASK);
        return;
    }
    if said.get("name").is_some_and(|n| n != of) {
        return;
    }
    ui.add_space(14.0);
    head(ui, &t, "circle-check", t.dot_good, tr(lang, "apart.asked"));
    para(ui, &t, tr(lang, "apart.asked.about"));
    ui.add_space(12.0);
    written(ui, cx, said.get("request").unwrap_or_default());
}

/// Why the job of kind `kind` did not do it.
fn failed(ui: &mut Ui, cx: &Cx<'_>, kind: &str) {
    if let Some(d) = ended(cx, kind).filter(|d| !d.ok) {
        ui.add_space(10.0);
        note(ui, RichText::new(trouble(cx, &Said::read(&d.said), &d.said)).size(cx.t.look.label).color(cx.t.bad));
    }
}

/// How the keys of this home's own name go to the other computer.
fn bring(ui: &mut Ui, cx: &mut Cx<'_>, own: &str) {
    let (lang, t) = (cx.lang, cx.t);
    section(ui, &t, tr(lang, "apart.bring"));
    card(ui, &t, |ui| {
        ui.add_space(16.0);
        for (i, key) in ["apart.bring.one", "apart.bring.two", "apart.bring.three"].into_iter().enumerate() {
            ui.add_space(if i > 0 { 8.0 } else { 0.0 });
            ui.horizontal_top(|ui| {
                ui.spacing_mut().item_spacing.x = 10.0;
                note(ui, RichText::new(format!("{}.", i + 1)).family(strong()).size(t.look.text).line_height(Some(24.0)).color(t.seal_ink));
                note(ui, RichText::new(tr(lang, key)).size(t.look.text).line_height(Some(24.0)).color(t.ink));
            });
        }
        ui.add_space(14.0);
        if button(ui, &t, tr(lang, "apart.bring.go"), true, !running(cx, ASK)).clicked() {
            request(cx, &["bring"], own);
        }
        requested(ui, cx, own);
        ui.add_space(14.0);
        para(ui, &t, tr(lang, "apart.bring.new"));
        ui.add_space(16.0);
    });
}

/// Asks before a name is prayed for here no longer.
fn dropping(ui: &Ui, cx: &mut Cx<'_>) {
    let Some(name) = ui.data(|d| d.get_temp::<String>(drop_id())) else { return };
    let (lang, t) = (cx.lang, cx.t);
    let body = say(lang, "apart.drop.about", &[&home::short(&name)]);
    if let Some(yes) = ask(ui, &t, drop_id(), tr(lang, "apart.drop"), &body, tr(lang, "nodes.remove"), tr(lang, "plugins.cancel")) {
        ui.data_mut(|d| d.remove::<String>(drop_id()));
        if yes {
            cx.orders.push(Order::Job(offline::job(DROP, &["drop", &name], None)));
        }
    }
}

/// The first screen of the computer without the internet.
pub(super) fn desk(ui: &mut Ui, cx: &mut Cx<'_>) {
    let (lang, t) = (cx.lang, cx.t);
    let last = listed(ui, cx);
    ui.add_space(20.0);
    ui.add(Label::new(RichText::new(tr(lang, "desk.title")).family(strong()).size(t.look.hero).color(t.ink)).wrap().selectable(false));
    ui.add_space(8.0);
    para(ui, &t, tr(lang, "desk.about"));
    if let Some(own) = cx.snap.names.own.first() {
        ui.add_space(18.0);
        card(ui, &t, |ui| signs_as(ui, cx, own));
    }
    section(ui, &t, tr(lang, "desk.put"));
    // What is still to be made comes first.
    let made = last.number("offline").is_some_and(|until| until > cx.now());
    files::zone(ui, cx, "desk.put.about", made);
    if files::busy(ui) {
        return;
    }
    if last.get("ended").is_some() {
        over(ui, cx);
        return;
    }
    section(ui, &t, tr(lang, "desk.prayers"));
    card(ui, &t, |ui| {
        ui.add_space(18.0);
        prayers(ui, cx, &last, !made);
        ui.add_space(18.0);
    });
}

/// The name this computer signs as.
fn signs_as(ui: &mut Ui, cx: &Cx<'_>, own: &str) {
    let (lang, t) = (cx.lang, cx.t);
    ui.add_space(12.0);
    let words = |ui: &mut Ui| {
        ui.vertical(|ui| {
            note(ui, RichText::new(tr(lang, "desk.name")).size(t.look.meta).color(t.dim));
            ui.add_space(3.0);
            let font = FontId::monospace(t.look.text);
            ui.add(Label::new(me::written(&home::short(own), &font, t.seal_ink, t.ink)).selectable(false));
        });
    };
    row(ui, t.look.control, words, |ui| widgets::copy(ui, &t, own, (tr(lang, "copy"), tr(lang, "copied"))));
    ui.add_space(12.0);
}

/// Whether an answer was signed since the prayers of the `run`th time were made: it has
/// newer ones in it, and those of the key before it are of no use.
fn outdone(ui: &Ui, cx: &Cx<'_>, run: u64) -> bool {
    let id = Id::unique("desk-made");
    let signed = ended(cx, DO).map_or(0, |d| d.run);
    let since = ui.data(|d| d.get_temp::<(u64, u64)>(id)).filter(|(of, _)| *of == run).map_or(signed, |(_, at)| at);
    ui.data_mut(|d| d.insert_temp(id, (run, since)));
    signed > since && ended(cx, DO).is_some_and(|d| d.ok && Said::read(&d.said).get("answer").is_some())
}

/// Until when the last file goes, and making the next.
fn prayers(ui: &mut Ui, cx: &mut Cx<'_>, last: &Said, first: bool) {
    let (lang, t) = (cx.lang, cx.t);
    if running(cx, MAKE) {
        files::doing(ui, cx, MAKE);
        return;
    }
    if let Some(d) = ended(cx, MAKE).filter(|d| d.ok && !outdone(ui, cx, d.run)).cloned() {
        files::made(ui, cx, &Said::read(&d.said));
        ui.add_space(12.0);
        if quiet_button(ui, &t, tr(lang, "files.close")).clicked() {
            cx.orders.push(Order::Forget(MAKE));
        }
        return;
    }
    let (words, old) = match last.get("offline").unwrap_or_default().split_once(' ') {
        Some(_) => (tr(lang, "desk.last.old").to_string(), true),
        None => match last.number("offline") {
            Some(until) => (say(lang, "desk.last", &[&day(cx, until)]), until <= cx.now()),
            None => (tr(lang, "desk.last.none").to_string(), false),
        },
    };
    note(ui, RichText::new(words).size(t.look.text).color(if old { t.bad } else { t.ink }));
    ui.add_space(14.0);
    widgets::line(ui, RichText::new(tr(lang, "apart.span")).size(t.look.meta).color(t.dim));
    ui.add_space(6.0);
    let days = found::span(ui, cx, 366);
    found::today(ui, cx);
    ui.add_space(16.0);
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing = vec2(tokens::GAP, tokens::GAP);
        if button(ui, &t, tr(lang, "desk.make"), first, !running(cx, DO)).clicked() {
            let folder = super::letters::folder().map(|f| f.display().to_string()).unwrap_or_default();
            cx.orders.push(Order::Job(offline::job(MAKE, &["prayers", &days.to_string(), &folder], None)));
        }
    });
    failed(ui, cx, MAKE);
}

/// What the first screen says when prayers from a file end soon.
pub(super) fn soon(ui: &Ui, cx: &mut Cx<'_>) -> Option<String> {
    let now = cx.now();
    let k = kits(ui, cx).into_iter().filter(|k| k.wants(now)).min_by_key(|k| k.until)?;
    let (title, body) = offline::ends(cx.lang, &k, now);
    Some(format!("{title}. {body}"))
}
