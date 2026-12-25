//! The way to more nodes: first where, then what that place needs. Here it is how many
//! and how their names begin, with what they will take by what one takes now; for
//! another computer the steps from installing 333 there until its node is seen; for a
//! board, what the board needs.

use super::super::first::ended;
use super::super::letters::{folder, free};
use super::super::pages::{self, Page};
use super::super::settings::{self, Group};
use super::super::{Cx, choose, name};
use super::machines::kept;
use super::{Stands, change, computers, others, quit, running, stands};
use crate::catalog::{bytes, from_nano, say, tr};
use crate::grow::{self, ADD, Ask, COPY, MOST_NODES, What};
use crate::link::Order;
use crate::machine::Machine;
use crate::ui::fonts::{medium, strong};
use crate::ui::tokens::{GAP, Tokens};
use crate::ui::widgets::{self, Tile, Work, button, card, divider, icon_button, note, para, quiet_button, row, stand, step, tiles};
use egui::{Align2, FontId, Id, Label, RichText, Sense, Ui, vec2};
use n333_modkit::Way;
use std::path::{Path, PathBuf};

/// Where the installers are.
const DOWNLOADS: &str = "https://the333.dev/start";

/// Where the new node goes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Place {
    Here,
    There,
    Board,
}

/// What was chosen so far.
#[derive(Clone, Copy, Debug)]
struct Flow {
    open: bool,
    place: Option<Place>,
    count: u32,
    /// Whether the 3s of the names are being chosen.
    front: bool,
}

impl Default for Flow {
    fn default() -> Self {
        Self { open: false, place: None, count: 1, front: false }
    }
}

fn flow_id() -> Id {
    Id::unique("nodes-add")
}

fn threes_id() -> Id {
    Id::unique("nodes-threes")
}

/// The memory and disk of the nodes here before more were made.
fn before_id() -> Id {
    Id::unique("nodes-before")
}

/// Whether the nodes being made were counted already.
fn far_id() -> Id {
    Id::unique("nodes-far")
}

fn flow(ui: &Ui) -> Flow {
    ui.data(|d| d.get_temp(flow_id())).unwrap_or_default()
}

/// Whether the way is open.
pub(super) fn open(ui: &Ui) -> bool {
    flow(ui).open
}

/// Opens it.
pub(super) fn begin(ui: &Ui) {
    ui.data_mut(|d| d.insert_temp(flow_id(), Flow { open: true, ..Flow::default() }));
}

/// Draws the way, when it is open. Whether it shows the board, which then is not below.
pub(super) fn show(ui: &mut Ui, cx: &mut Cx<'_>, m: Option<&Machine>) -> bool {
    let (lang, t) = (cx.lang, cx.t);
    let mut f = flow(ui);
    // Nodes being made here show how far they are, also after the page was left.
    if running(cx, ADD) {
        (f.open, f.place) = (true, Some(Place::Here));
    }
    if !f.open {
        waiting(ui, cx);
        return false;
    }
    let board = cx.has("esp32") && cx.snap.installed.iter().any(|(n, _)| n == "esp32");
    ui.add_space(t.look.gap_card);
    let mut close = false;
    card(ui, &t, |ui| {
        ui.add_space(8.0);
        let title = RichText::new(tr(lang, "nodes.add.where")).family(strong()).size(t.look.section).color(t.ink);
        row(ui, 52.0, |ui| drop(widgets::line(ui, title)), |ui| close = icon_button(ui, &t, "x", tr(lang, "looks.close")).clicked());
        ui.add_space(4.0);
        places(ui, cx, &mut f, board);
        ui.add_space(18.0);
        match f.place {
            Some(Place::Here) => here(ui, cx, &mut f, m),
            Some(Place::There) => there(ui, cx),
            Some(Place::Board) => {
                note(ui, RichText::new(tr(lang, "nodes.add.board.about")).size(t.look.text).line_height(Some(25.0)).color(t.ink));
                ui.add_space(12.0);
                divider(ui, &t);
                super::super::modules::module_row(ui, cx, "esp32");
            }
            None => {}
        }
    });
    if close {
        f = Flow::default();
        cx.orders.push(Order::Forget(ADD));
    }
    ui.data_mut(|d| d.insert_temp(flow_id(), f));
    f.place == Some(Place::Board)
}

/// The choice of where.
fn places(ui: &mut Ui, cx: &mut Cx<'_>, f: &mut Flow, board: bool) {
    let (lang, t) = (cx.lang, cx.t);
    let all = [
        ("laptop", "nodes.here", "nodes.add.here", Place::Here),
        ("monitor", "nodes.there", "nodes.add.there", Place::There),
        ("cpu", "nodes.board", "nodes.add.board", Place::Board),
    ];
    let all: Vec<_> = all.into_iter().filter(|x| x.3 != Place::Board || board).collect();
    let shown: Vec<Tile<'_>> = all
        .iter()
        .map(|(icon, name, about, p)| Tile {
            icon,
            name: tr(lang, name),
            about: tr(lang, about),
            tag: "",
            picked: f.place == Some(*p),
            enabled: !running(cx, ADD),
        })
        .collect();
    let columns = if ui.available_width() >= 640.0 { shown.len() } else { 1 };
    if let Some((.., p)) = tiles(ui, &t, columns, &shown).0.and_then(|i| all.get(i)) {
        f.place = Some(*p);
        cx.orders.push(Order::Forget(ADD));
    }
}

/// How many: typed, or one more and one fewer, which go on while they are held.
fn how_many(ui: &mut Ui, cx: &Cx<'_>, count: &mut u32) {
    let (lang, t) = (cx.lang, cx.t);
    let label = |ui: &mut Ui| drop(note(ui, RichText::new(tr(lang, "nodes.count")).family(medium()).size(t.look.text).color(t.ink)));
    row(ui, t.look.control + 8.0, label, |ui| {
        ui.spacing_mut().item_spacing.x = GAP;
        let more = step(ui, &t, true, tr(lang, "nodes.count.more"), *count < MOST_NODES);
        widgets::number(ui, &t, flow_id().with("number"), tr(lang, "nodes.count"), count, 1..=MOST_NODES);
        let fewer = step(ui, &t, false, tr(lang, "nodes.count.fewer"), *count > 1);
        *count = (*count + widgets::held(ui, &more)).saturating_sub(widgets::held(ui, &fewer)).clamp(1, MOST_NODES);
    });
    ui.add_space(8.0);
}

/// What so many more take of the disk, by what a node here takes now. Memory is told
/// once they run ([`done`]): what a process grows by is not known before.
fn takes(ui: &mut Ui, cx: &Cx<'_>, count: u32) {
    let (lang, t) = (cx.lang, cx.t);
    let s = cx.snap.status.as_ref().filter(|_| stands(cx) == Stands::On);
    // The most one keeps: a new one has not made all of it yet.
    let one = s.and_then(|s| s.names.iter().filter_map(|n| n.holds).max());
    let said = one.map_or_else(
        || tr(lang, if stands(cx) == Stands::Off { "nodes.cost.off" } else { "nodes.cost.soon" }).to_string(),
        |one| say(lang, "nodes.cost.now", &[&bytes(lang, one * u64::from(count))]),
    );
    note(ui, RichText::new(said).size(t.look.text).line_height(Some(25.0)).color(t.ink));
    // In the first hour the node fetches what it missed: no day looks like that.
    if let Some((x, up)) = s.and_then(|s| Some((s.traffic?, s.now.saturating_sub(s.traffic?.since)))).filter(|(_, up)| *up >= 3600) {
        let day = (x.sent + x.received).saturating_mul(86_400) / up;
        note(ui, RichText::new(say(lang, "nodes.cost.traffic", &[&bytes(lang, day)])).size(t.look.label).color(t.dim));
    }
}

/// How many 3s their names start with: three, unless the user wants more.
fn front(ui: &mut Ui, cx: &Cx<'_>, f: &mut Flow) -> u8 {
    let (lang, t) = (cx.lang, cx.t);
    let mut threes = n333_wire::MARK_STEP;
    let label = |ui: &mut Ui| {
        widgets::centred(ui, |ui| {
            note(ui, RichText::new(tr(lang, "nodes.front")).family(medium()).size(t.look.text).color(t.ink));
            ui.add_space(3.0);
            note(ui, RichText::new(tr(lang, "nodes.front.about")).size(t.look.meta).color(t.dim));
        });
    };
    row(ui, 72.0, label, |ui| {
        if !f.front && quiet_button(ui, &t, tr(lang, "nodes.front.pick")).clicked() {
            f.front = true;
        }
    });
    if f.front {
        threes = name::choose(ui, cx, threes_id().with("count"), threes);
        ui.add_space(16.0);
    }
    threes
}

/// More on this computer.
fn here(ui: &mut Ui, cx: &mut Cx<'_>, f: &mut Flow, m: Option<&Machine>) {
    let (lang, t) = (cx.lang, cx.t);
    if running(cx, ADD) {
        making(ui, cx, f.count);
        return;
    }
    if done(ui, cx, m) {
        return;
    }
    divider(ui, &t);
    ui.add_space(8.0);
    how_many(ui, cx, &mut f.count);
    divider(ui, &t);
    let threes = front(ui, cx, f);
    divider(ui, &t);
    ui.add_space(16.0);
    takes(ui, cx, f.count);
    ui.add_space(18.0);
    // One search at a time: they share this computer's threads.
    let taken = name::busy(cx) || running(cx, grow::MOVE) || running(cx, grow::REMOVE);
    let go = say(lang, "nodes.add.many", &[&f.count.to_string()]);
    let pressed = button(ui, &t, &go, true, !taken).clicked();
    if taken {
        ui.add_space(10.0);
        para(ui, &t, tr(lang, "nodes.add.taken"));
    }
    if let Some(d) = ended(cx, ADD).filter(|d| !d.ok && !quit(&d.said)) {
        ui.add_space(14.0);
        stand(ui, &t, Work::Failed, tr(lang, "nodes.add.failed"), &from_nano(lang, &d.said), "");
    }
    ui.add_space(18.0);
    let asked = pressed.then_some(Ask { what: What::Add, threes, nodes: f.count, backup: None });
    if let Some(a) = name::agreed(ui, cx, threes_id(), (threes, f.count), asked) {
        f.front = false;
        cx.orders.push(Order::Forget(grow::REMOVE));
        ui.data_mut(|d| {
            d.remove_temp::<bool>(far_id());
            d.remove_temp::<[u64; 2]>(before_id());
            if let Some(was) = m.and_then(|m| Some([m.node?, kept(m)])) {
                d.insert_temp(before_id(), was);
            }
        });
        cx.orders.push(Order::Grow(a));
    }
}

/// How far the nodes asked for are, and the button that leaves it at those made.
fn making(ui: &mut Ui, cx: &Cx<'_>, asked: u32) {
    let (lang, t) = (cx.lang, cx.t);
    ui.ctx().request_repaint_after(std::time::Duration::from_millis(250));
    // The file of how far they are goes with the last one: from then on they are started.
    let now = grow::made(cx.home);
    let before = ui.data(|d| d.get_temp::<bool>(far_id())).unwrap_or(false);
    if now.is_some() && !before {
        ui.data_mut(|d| d.insert_temp(far_id(), true));
    }
    let starts = now.is_none() && before;
    let (made, want) = now.unwrap_or((0, if starts { 1 } else { asked }));
    note(ui, RichText::new(tr(lang, if starts { "nodes.adding.start" } else { "nodes.adding" })).family(strong()).size(t.look.section).color(t.ink));
    ui.add_space(6.0);
    if want > 1 {
        note(ui, RichText::new(say(lang, "nodes.adding.far", &[&want.to_string(), &made.to_string()])).size(t.look.text).color(t.dim));
    }
    ui.add_space(12.0);
    #[expect(clippy::cast_precision_loss, reason = "at most a hundred")]
    if want > 1 {
        widgets::wait_bar(ui, &t, made as f32 / want as f32);
    } else if !name::busy(cx) {
        widgets::wait_run(ui, &t);
    }
    ui.add_space(14.0);
    if name::busy(cx) {
        divider(ui, &t);
        ui.add_space(14.0);
        name::searching(ui, cx, false);
        ui.add_space(14.0);
    }
    if want > 1 {
        let stopping = grow::stopping(cx.home);
        if button(ui, &t, tr(lang, if stopping { "nodes.adding.stops" } else { "nodes.adding.stop" }), false, !stopping).clicked() {
            grow::stop(cx.home);
        }
        ui.add_space(6.0);
    }
    ui.add_space(12.0);
}

/// What was made, once it is; the way starts over on a press.
fn done(ui: &mut Ui, cx: &mut Cx<'_>, m: Option<&Machine>) -> bool {
    let (lang, t) = (cx.lang, cx.t);
    let Some(said) = ended(cx, ADD).filter(|d| d.ok).map(|d| d.said.clone()) else { return false };
    let made = said.lines().filter(|l| l.trim_start().starts_with("333")).count().max(1);
    let title = say(lang, "nodes.added.many", &[&made.to_string()]);
    let off = stands(cx) == Stands::Off;
    let (about, go) = if off { ("nodes.added.off", "home.on") } else { ("nodes.added.on", "nodes.add.more") };
    // Measured again since: more on the disk than before is the sign that it was.
    let before = ui.data(|d| d.get_temp::<[u64; 2]>(before_id()));
    let grown = m.filter(|_| !off).and_then(|m| Some([m.node?, kept(m)])).zip(before).filter(|(now, was)| now[1] > was[1]);
    let about = grown.map_or_else(
        || tr(lang, about).to_string(),
        |(now, was)| say(lang, "nodes.added.grown", &[was[0], now[0], was[1], now[1]].map(|n| bytes(lang, n)).each_ref().map(String::as_str)),
    );
    if stand(ui, &t, Work::Done, &title, &about, tr(lang, go)) {
        cx.orders.push(if off { Order::Start } else { Order::Forget(ADD) });
    }
    ui.add_space(18.0);
    true
}

/// One step of what another computer needs: its number, a head, and what `add` draws.
fn stage(ui: &mut Ui, t: &Tokens, n: u8, title: &str, add: impl FnOnce(&mut Ui)) {
    divider(ui, t);
    ui.add_space(18.0);
    let whole = ui.available_width();
    ui.horizontal_top(|ui| {
        ui.spacing_mut().item_spacing.x = 0.0;
        let (at, _) = ui.allocate_exact_size(vec2(28.0, 28.0), Sense::hover());
        ui.painter().circle_filled(at.center(), 14.0, t.raised_strong);
        ui.painter().text(at.center(), Align2::CENTER_CENTER, n.to_string(), FontId::new(t.look.label, strong()), t.ink);
        ui.add_space(14.0);
        ui.vertical(|ui| {
            ui.set_width(whole - 42.0);
            ui.spacing_mut().item_spacing.y = 0.0;
            ui.add_space(3.0);
            note(ui, RichText::new(title).family(strong()).size(t.look.text + 1.0).color(t.ink));
            ui.add_space(8.0);
            add(ui);
        });
    });
    ui.add_space(20.0);
}

fn words(ui: &mut Ui, cx: &Cx<'_>, text: &str) {
    note(ui, RichText::new(text).size(cx.t.look.label).line_height(Some(23.0)).color(cx.t.dim));
}

fn made_id() -> Id {
    Id::unique("nodes-file")
}

/// One on another computer, from nothing there until it is seen here.
fn there(ui: &mut Ui, cx: &mut Cx<'_>) {
    let (lang, t) = (cx.lang, cx.t);
    let mut to = None;
    stage(ui, &t, 1, tr(lang, "nodes.far.install"), |ui| {
        words(ui, cx, tr(lang, "nodes.far.install.about"));
        ui.add_space(12.0);
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing = vec2(10.0, 10.0);
            ui.add(Label::new(RichText::new(DOWNLOADS.trim_start_matches("https://")).monospace().size(t.look.text).color(t.ink)));
            widgets::copy(ui, &t, DOWNLOADS, (tr(lang, "copy"), tr(lang, "copied")));
        });
        if pages::there(cx, Page::Set(Group::Share)) {
            ui.add_space(8.0);
            if button(ui, &t, tr(lang, "nodes.far.share"), false, true).clicked() {
                to = Some(Page::Set(Group::Share));
            }
        }
    });
    let file = computers(ui, cx).file;
    stage(ui, &t, 2, tr(lang, "nodes.far.file"), |ui| match file.as_deref() {
        Some(at) => written(ui, cx, at),
        None => write(ui, cx),
    });
    stage(ui, &t, 3, tr(lang, "nodes.far.open"), |ui| {
        words(ui, cx, &say(lang, "nodes.far.open.about", &[tr(lang, "first.other")]));
        // The same name seen with this address and through Tor would tie the two.
        let way = match cx.snap.way.as_ref().map(|w| &w.way) {
            Some(Way::Tor(_) | Way::Held(_)) => Some("nodes.other.tor"),
            Some(Way::Vpn) => Some("nodes.other.vpn"),
            _ => None,
        };
        if let Some(key) = way {
            ui.add_space(10.0);
            widgets::warning(ui, &t, tr(lang, key));
        }
        ui.add_space(10.0);
        let id = Id::unique("nodes-has-333");
        let open = super::open_state(ui, id);
        if quiet_button(ui, &t, tr(lang, "nodes.far.has")).clicked() {
            ui.data_mut(|d| d.insert_temp(id, !open));
        }
        if open {
            ui.add_space(8.0);
            words(ui, cx, &say(lang, "nodes.far.has.about", &[tr(lang, "reset.all")]));
        }
    });
    stage(ui, &t, 4, tr(lang, "nodes.far.seen"), |ui| arrive(ui, cx));
    if let Some(p) = to {
        pages::open(ui, p);
    }
}

/// The file that is still to be made: first what it can do, then the button.
fn write(ui: &mut Ui, cx: &mut Cx<'_>) {
    let (lang, t) = (cx.lang, cx.t);
    widgets::warning(ui, &t, tr(lang, "nodes.far.care"));
    ui.add_space(14.0);
    // Made just now: from here on the page waits for the node that is made of it.
    if let Some(at) = ui.data(|d| d.get_temp::<PathBuf>(made_id())).filter(|_| ended(cx, COPY).is_some_and(|d| d.ok)) {
        ui.data_mut(|d| d.remove_temp::<PathBuf>(made_id()));
        let before = others(cx);
        change(ui, cx, |c| (c.file, c.before) = (Some(at), before));
        cx.orders.push(Order::Forget(COPY));
    }
    if button(ui, &t, tr(lang, "nodes.copy"), true, !running(cx, COPY)).clicked()
        && let (Some(folder), Some(own)) = (folder(), cx.snap.names.own.first())
    {
        let at = free(&folder, &format!("{}.333node", n333_wire::name_start(own)));
        ui.data_mut(|d| d.insert_temp(made_id(), at.clone()));
        cx.orders.push(Order::Job(grow::copy(&at.display().to_string())));
    }
    if let Some(d) = ended(cx, COPY).filter(|d| !d.ok) {
        ui.add_space(12.0);
        stand(ui, &t, Work::Failed, tr(lang, "nodes.copy.failed"), &from_nano(lang, &d.said), "");
    }
}

/// The file that was made: where it is, its folder, and deleting it once used.
fn written(ui: &mut Ui, cx: &mut Cx<'_>, at: &Path) {
    let (lang, t) = (cx.lang, cx.t);
    if !at.exists() {
        stand(ui, &t, Work::Note, tr(lang, "nodes.copy.gone"), tr(lang, "nodes.copy.gone.about"), "");
        ui.add_space(12.0);
        if button(ui, &t, tr(lang, "nodes.copy"), false, true).clicked() {
            change(ui, cx, |c| c.file = None);
        }
        return;
    }
    note(ui, RichText::new(tr(lang, "nodes.copied")).family(medium()).size(t.look.text).color(t.ink));
    ui.add_space(4.0);
    let mut job = egui::text::LayoutJob::simple(at.display().to_string(), FontId::monospace(t.look.meta), t.dim, ui.available_width());
    // A path has no words to keep whole.
    job.wrap.break_anywhere = true;
    ui.add(Label::new(job));
    ui.add_space(12.0);
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing = vec2(GAP, GAP);
        if choose::can_show()
            && let Some(folder) = at.parent()
            && button(ui, &t, tr(lang, "nodes.copy.show"), false, true).clicked()
        {
            choose::show(folder);
        }
        if widgets::danger_button(ui, &t, tr(lang, "nodes.copy.delete"), true).clicked() {
            let _ = std::fs::remove_file(at);
        }
    });
    leaked(ui, cx);
}

/// What to do when somebody else may have the file.
fn leaked(ui: &mut Ui, cx: &Cx<'_>) {
    let (lang, t) = (cx.lang, cx.t);
    if !cx.has("rotate") {
        return;
    }
    ui.add_space(14.0);
    words(ui, cx, tr(lang, "nodes.far.leaked"));
    if quiet_button(ui, &t, tr(lang, "tools.rotate.go")).clicked() {
        settings::seek(ui, Group::Name, "tools.rotate");
    }
}

/// Waits for the node of the file, and says it once it is seen.
fn arrive(ui: &mut Ui, cx: &mut Cx<'_>) {
    let (lang, t) = (cx.lang, cx.t);
    let c = computers(ui, cx);
    if c.file.is_none() {
        words(ui, cx, tr(lang, "nodes.far.first"));
        return;
    }
    let new: Vec<String> = others(cx).into_iter().filter(|id| !c.before.contains(id)).collect();
    if let Some(id) = new.first() {
        seen(ui, cx, id, c.file.as_deref());
    } else if stands(cx) == Stands::Off {
        if stand(ui, &t, Work::Note, tr(lang, "nodes.far.off"), "", tr(lang, "home.on")) {
            cx.orders.push(Order::Start);
        }
    } else {
        stand(ui, &t, Work::Running, tr(lang, "nodes.far.waits"), tr(lang, "nodes.far.waits.about"), "");
    }
}

/// The node of the file is there.
fn seen(ui: &mut Ui, cx: &Cx<'_>, id: &str, file: Option<&Path>) {
    let (lang, t) = (cx.lang, cx.t);
    let left = file.is_some_and(Path::exists);
    let about = say(lang, if left { "nodes.far.here.left" } else { "nodes.far.here" }, &[&super::super::home::short(id)]);
    let go = if left { "nodes.copy.delete" } else { "nodes.ok" };
    if stand(ui, &t, Work::Done, tr(lang, "nodes.far.linked"), &about, tr(lang, go)) {
        if let Some(at) = file {
            let _ = std::fs::remove_file(at);
        }
        change(ui, cx, |c| {
            c.file = None;
            c.before.clear();
        });
        ui.data_mut(|d| d.insert_temp(flow_id(), Flow::default()));
    }
}

/// While the way is closed: that a file waits to be used, or that its node came.
fn waiting(ui: &mut Ui, cx: &mut Cx<'_>) {
    let c = computers(ui, cx);
    if c.file.is_none() {
        return;
    }
    let (lang, t) = (cx.lang, cx.t);
    ui.add_space(t.look.gap_card);
    if let Some(id) = others(cx).iter().find(|id| !c.before.contains(id)) {
        seen(ui, cx, id, c.file.as_deref());
    } else if stand(ui, &t, Work::Running, tr(lang, "nodes.far.waits"), tr(lang, "nodes.far.waits.about"), tr(lang, "nodes.far.back")) {
        ui.data_mut(|d| d.insert_temp(flow_id(), Flow { open: true, place: Some(Place::There), ..Flow::default() }));
    }
}
