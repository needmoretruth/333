//! The first run: a home with no identity gets one from the window, so nobody
//! needs a terminal. The user picks how the node connects (directly, through the
//! Tor module the app carries, or through a VPN alone: [`super::way`]), each with
//! what other nodes then see and none picked beforehand, and one button enters the
//! network through the built-in genesis. What few need is folded under that: a name with
//! more 3s, which takes longer ([`super::name`]), an invitation ([`crate::entry`]), a
//! backup, or the file that makes this computer one more node of a name they have
//! ([`super::nodes`]). There is one button that begins, in the bar at the window's foot,
//! and it says with what ([`Plan`]) and, while it waits, for what. Tor where it is blocked opens the warning first, and its
//! buttons enter. Then the node starts
//! (`333-nano start`, as the program's own words say, so it runs after
//! restarts), and the backup shows ([`super::backup`]).
//!
//! A user whose node folder was lost, or who installed the app again, still has
//! the backup saved on this computer (`333-nano backup list`): that name comes
//! first, to go on with, and making a new one is the choice beside it. One
//! whose backup is somewhere else types it. Both run `333-nano restore`
//! (spec/stable.md 4.3), and the window waits while it looks.

use super::way::{self, Asked};
use super::{Cx, backup, choose, name};
use crate::catalog::{Lang, ago, from_nano, say, tr};
use crate::entry::{Entry, KIND, Network, Pick, RESTORE};
use crate::jobs::{Done, Secret};
use crate::link::{Node, Order};
use crate::ui::fonts::strong;
use crate::ui::tokens::{self, Tokens};
use crate::ui::widgets::{self, Item, Work, button, card, divider, field, option, para, quiet_button, row, section};
use egui::text::LayoutJob;
use egui::{Align, FontId, Id, Label, RichText, Ui};
use n333_modkit::kept;
use n333_wire::{BackupFault, backup_fault};

/// The job of kind `kind` of this run, once it has ended.
pub(super) fn ended<'a>(cx: &'a Cx<'_>, kind: &str) -> Option<&'a Done> {
    cx.snap.jobs.iter().find(|j| j.kind == kind && !j.running)
}

/// Whether a job of kind `kind` runs.
pub(super) fn running(cx: &Cx<'_>, kind: &str) -> bool {
    cx.snap.jobs.iter().any(|j| j.kind == kind && j.running)
}

/// Whether the first-run step shows instead of the node's state: the home has
/// no identity and nothing runs, or a restore looks for the identity (through
/// a node of its own, which runs meanwhile).
#[must_use]
pub(super) fn wanted(cx: &Cx<'_>) -> bool {
    !cx.snap.has_identity && cx.snap.node == Node::Stopped || running(cx, RESTORE)
}

/// What the user goes on with.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
enum Choice {
    /// A name whose backup this computer has.
    Saved(String),
    /// A new one, or one whose backup the user types.
    #[default]
    New,
}

/// What `333-nano backup list` said: the names to go on with, and what is
/// wrong with the files that hold none.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
struct Saved {
    names: Vec<String>,
    damaged: Vec<String>,
}

impl Saved {
    fn read(said: &str) -> Self {
        // The names come first; then two lines for each file that holds none.
        let trouble = tr(Lang::En, "nano.backup.damaged").split("{}").next().unwrap_or_default();
        let lines: Vec<String> = said.lines().filter(|l| !l.is_empty()).map(String::from).collect();
        let (names, damaged) = lines.split_at(lines.iter().position(|l| l.starts_with(trouble)).unwrap_or(lines.len()));
        Self { names: names.to_vec(), damaged: damaged.to_vec() }
    }

    /// What is picked: what the user did, or the one name there is. Of several
    /// none is taken for the user, and a new one is made unasked only where
    /// nothing is saved.
    fn picked(&self, choice: Option<Choice>) -> Option<Choice> {
        match (choice, self.names.as_slice()) {
            (_, []) | (Some(Choice::New), _) => Some(Choice::New),
            (Some(Choice::Saved(n)), names) if names.contains(&n) => Some(Choice::Saved(n)),
            (None, [one]) => Some(Choice::Saved(one.clone())),
            _ => None,
        }
    }
}

fn listed_id() -> Id {
    Id::unique("first-saved-asked")
}

fn saved_id() -> Id {
    Id::unique("first-saved")
}

fn choice_id() -> Id {
    Id::unique("first-choice")
}

/// Whether the other ways to begin are unfolded.
fn other_id() -> Id {
    Id::unique("first-other-open")
}

/// Which of them is open.
fn door_id() -> Id {
    Id::unique("first-door")
}

/// Whether the 3s of the name are unfolded.
fn threes_id() -> Id {
    Id::unique("first-threes-open")
}

/// One of the other ways to begin.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Door {
    Invite,
    Backup,
    Node,
    Network,
}

fn invite_id() -> Id {
    Id::unique("first-invite-text")
}

fn restore_id() -> Id {
    Id::unique("first-restore-text")
}

/// The node file chosen.
fn node_id() -> Id {
    Id::unique("first-node-path")
}

/// Set to bring the backup's field into view.
fn seek_id() -> Id {
    Id::unique("first-seek")
}

fn shows_id() -> Id {
    Id::unique("first-shows")
}

/// Brings what was just opened, from `top` to here, into view: under the foot of a low
/// window a press would seem to do nothing.
fn opened(ui: &Ui, top: egui::Pos2) {
    if ui.data_mut(|d| d.remove_temp::<bool>(shows_id())).unwrap_or(false) {
        ui.scroll_to_rect(egui::Rect::from_min_max(top, egui::pos2(top.x, ui.min_rect().bottom())), None);
    }
}

/// The field `r` of what was just opened takes the keys: a paste goes there at once.
fn at_once(ui: &Ui, r: &egui::Response) {
    if ui.data(|d| d.get_temp::<bool>(shows_id())).unwrap_or(false) {
        r.request_focus();
    }
}

fn sought(ui: &mut Ui) {
    if ui.data_mut(|d| d.remove_temp::<bool>(seek_id())).unwrap_or(false) {
        ui.scroll_to_cursor(Some(Align::Center));
    }
}

/// What the user put in the field `id`, without the room around it.
fn put_in(ui: &Ui, id: Id) -> Option<String> {
    ui.data(|d| d.get_temp::<String>(id)).map(|t| t.trim().to_string()).filter(|t| !t.is_empty())
}

/// What the button at the foot begins with: whoever pasted an invitation, chose a node
/// file or typed a backup means that, wherever on the page they are when they press it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Plan {
    /// A new name.
    New,
    /// A new name, by the invitation.
    Invite,
    /// One more node of a name, by the file.
    Node,
    /// The name of the backup, once it is whole.
    Backup(bool),
}

impl Plan {
    fn of(ui: &Ui) -> Self {
        if let Some(text) = put_in(ui, restore_id()) {
            return Self::Backup(backup_fault(&text).is_none());
        }
        if put_in(ui, node_id()).is_some() {
            return Self::Node;
        }
        if put_in(ui, invite_id()).is_some() { Self::Invite } else { Self::New }
    }

    /// The button's name, and what stands beside it.
    const fn words(self, way: Option<&Pick>) -> (&'static str, &'static str) {
        match self {
            Self::New => (
                "first.enter",
                match way {
                    Some(Pick::Direct) => "first.by.direct",
                    Some(Pick::Tor(_)) => "first.by.tor",
                    Some(Pick::Vpn(_)) => "first.by.vpn",
                    Some(Pick::Offline) | None => "",
                },
            ),
            Self::Invite => ("first.enter", "first.by.invite"),
            Self::Node => ("first.enter", "first.by.node"),
            Self::Backup(true) => ("first.restore.go", "first.by.backup"),
            Self::Backup(false) => ("first.restore.go", "first.wait.backup"),
        }
    }
}

/// The names saved on this computer, asked for when this step comes up and after
/// each restore that failed, whose file may be the reason; `None` until the first
/// answer is there, so the screen never changes under the user.
fn saved(ui: &Ui, cx: &mut Cx<'_>) -> Option<Saved> {
    // How many restores had ended when it was asked.
    let tries = ended(cx, RESTORE).map_or(0, |d| d.run);
    let asked = ui.data(|d| d.get_temp::<u64>(listed_id()));
    if asked != Some(tries) {
        ui.data_mut(|d| d.insert_temp(listed_id(), tries));
        cx.orders.push(backup::list());
    } else if let Some(d) = ended(cx, backup::LIST) {
        let now = if d.ok { Saved::read(&d.said) } else { Saved::default() };
        ui.data_mut(|d| d.insert_temp(saved_id(), now));
    }
    ui.data(|d| d.get_temp::<Saved>(saved_id()))
}

pub(super) fn heading(ui: &mut Ui, cx: &Cx<'_>, title: &str, about: &str) {
    ui.add_space(28.0);
    ui.add(Label::new(RichText::new(tr(cx.lang, title)).family(strong()).size((cx.t.look.hero * 1.3).round()).color(cx.t.ink)).wrap().selectable(false));
    ui.add_space(10.0);
    ui.add(Label::new(RichText::new(tr(cx.lang, about)).size(cx.t.look.text).color(cx.t.dim)).wrap().selectable(false));
}

/// The step itself: the names saved here, if there are some, then the way to
/// connect and the button that goes on with one or makes a new one.
pub(super) fn show(ui: &mut Ui, cx: &mut Cx<'_>) {
    if running(cx, RESTORE) {
        let time = ui.input(|i| i.time);
        super::home::threshold(ui, cx, 0.6, Some(time));
        looking(ui, cx);
        return;
    }
    if without(ui, cx) {
        let entry = offline(ui, cx);
        enter(ui, cx, entry);
        return;
    }
    let making = running(cx, KIND);
    let Some(saved) = (if making { Some(Saved::default()) } else { saved(ui, cx) }) else {
        ui.ctx().request_repaint_after(std::time::Duration::from_millis(50));
        return;
    };
    // The user's own place takes light with the way they pick, and burns once they begin.
    let light = ui.ctx().animate_bool(Id::unique("first-light"), making || way::touched(ui)) * 0.6;
    // Names kept here come first, and need the room over the ways to connect.
    if saved.names.is_empty() || seat(ui, &cx.t).is_some() {
        super::home::threshold(ui, cx, light, None);
    }
    let mut choice = saved.picked(ui.data(|d| d.get_temp::<Choice>(choice_id())));
    if saved.names.is_empty() {
        heading(ui, cx, "first.title", "first.about");
        no_way_out(ui, cx, making);
        damaged(ui, cx, &saved);
    } else {
        heading(ui, cx, "first.saved.title", "first.saved.about");
        names(ui, cx, &saved, &mut choice);
        damaged(ui, cx, &saved);
    }
    let entry = match &choice {
        Some(Choice::New) => make(ui, cx, making),
        Some(Choice::Saved(name)) => go_on(ui, cx, name),
        None => None,
    };
    if choice != Some(Choice::New) {
        ui.add_space(16.0);
        if quiet_button(ui, &cx.t, tr(cx.lang, "first.damaged.type")).clicked() {
            type_backup(ui);
        }
    }
    enter(ui, cx, entry);
}

/// Begins what was asked for.
fn enter(ui: &Ui, cx: &mut Cx<'_>, entry: Option<Entry>) {
    if let Some(e) = entry {
        // The node starts once for each name made or restored.
        ui.data_mut(|d| {
            d.remove_temp::<bool>(started_id());
            d.remove_temp::<bool>(backup::started_id());
        });
        cx.orders.push(Order::Enter(Box::new(e)));
    }
}

fn without_id() -> Id {
    Id::unique("first-without-internet")
}

/// Turns the step to the one for a computer kept without the internet.
pub(super) fn without_internet(ui: &Ui) {
    ui.data_mut(|d| d.insert_temp(without_id(), true));
    ui.ctx().request_repaint();
}

/// Whether the step is that one.
fn without(ui: &Ui, cx: &Cx<'_>) -> bool {
    super::files::there(cx) && super::open_state(ui, without_id())
}

/// Whether this computer has a way to anywhere. The system is asked for its routes; not
/// a packet leaves (these addresses are kept for documents, RFC 5737 and RFC 3849).
fn has_way_out() -> bool {
    let route = |from: &str, to: &str| std::net::UdpSocket::bind(from).and_then(|s| s.connect(to)).is_ok();
    route("0.0.0.0:0", "192.0.2.1:9") || route("[::]:0", "[2001:db8::1]:9")
}

/// On a computer that is on no network, 333 without the internet is offered first.
fn no_way_out(ui: &mut Ui, cx: &Cx<'_>, making: bool) {
    let id = without_id().with("way out");
    let now = ui.input(|i| i.time);
    let (at, out) = ui.data(|d| d.get_temp::<(f64, bool)>(id)).filter(|(at, _)| now - at < 5.0).unwrap_or_else(|| (now, has_way_out()));
    ui.data_mut(|d| d.insert_temp(id, (at, out)));
    if out || making || !super::files::there(cx) {
        return;
    }
    let (lang, t) = (cx.lang, cx.t);
    ui.add_space(20.0);
    widgets::panel(ui, &t, |ui| {
        super::files::head(ui, &t, "wifi-off", t.dim, tr(lang, "first.offline.none"));
        para(ui, &t, tr(lang, "first.offline.none.about"));
        ui.add_space(12.0);
        if button(ui, &t, tr(lang, "first.offline"), false, true).clicked() {
            without_internet(ui);
        }
    });
}

/// The step for a computer kept without the internet: a new name, or a file that came
/// from the user's other computer.
fn offline(ui: &mut Ui, cx: &mut Cx<'_>) -> Option<Entry> {
    let (lang, t) = (cx.lang, cx.t);
    heading(ui, cx, "first.offline", "first.offline.about");
    if super::files::busy(ui) {
        // A name of its own is another way on: not beside this one.
        ui.add_space(10.0);
        super::files::zone(ui, cx, "first.offline.file.about", false);
        return None;
    }
    let making = running(cx, KIND);
    let threes = name::pick(ui, cx, "name.title");
    let key = if making { "first.offline.making" } else { "first.offline.go" };
    let go = go(ui, Foot { key, ready: !making, says: "" });
    if !making {
        section(ui, &t, tr(lang, "first.offline.file"));
        super::files::zone(ui, cx, "first.offline.file.about", false);
        ui.add_space(24.0);
        if button(ui, &t, tr(lang, "first.offline.back"), false, true).clicked() {
            ui.data_mut(|d| d.insert_temp(without_id(), false));
        }
    }
    let entry = go.then(|| Entry { threes, ..Entry::by(Pick::Offline) });
    name::agreed(ui, cx, Id::unique("first-agreed"), (threes, 1), entry)
}

/// What the bar at the window's foot says on this step: the button that goes on is
/// always in sight, however long the page is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Foot {
    /// The button's catalogue key.
    key: &'static str,
    /// Whether it can be pressed.
    ready: bool,
    /// The key of what stands beside it, empty for nothing: what it begins with, or
    /// what it waits for.
    says: &'static str,
}

fn foot_id() -> Id {
    Id::unique("first-foot")
}

fn pressed_id() -> Id {
    Id::unique("first-foot-pressed")
}

/// Puts `foot` in the bar; whether its button was pressed. The bar is drawn before
/// the page, so it shows from the next frame on.
fn go(ui: &Ui, foot: Foot) -> bool {
    let now = ui.ctx().cumulative_pass_nr();
    let (before, pressed) = ui.data_mut(|d| {
        let before = d.get_temp::<(Foot, u64)>(foot_id()).map(|(f, _)| f);
        d.insert_temp(foot_id(), (foot, now));
        (before, d.remove_temp::<bool>(pressed_id()).unwrap_or(false))
    });
    if before != Some(foot) {
        ui.ctx().request_repaint();
    }
    pressed && foot.ready
}

/// What the page put in the bar on the frame before this one.
fn standing_foot(ui: &Ui) -> Option<Foot> {
    let now = ui.ctx().cumulative_pass_nr();
    ui.data(|d| d.get_temp::<(Foot, u64)>(foot_id())).filter(|(_, at)| at + 1 >= now).map(|(f, _)| f)
}

/// Where the column of the first steps begins in a wide window, from its left: the figure
/// stands in the room before it. Elsewhere the column is in the middle, under the figure.
pub(super) fn seat(ui: &Ui, t: &Tokens) -> Option<f32> {
    let whole = ui.ctx().content_rect().width();
    let before = whole * 0.34;
    (whole >= 1360.0).then(|| before + (whole - before - t.look.page_width) / 2.0)
}

/// Whether this step has its bar at the window's foot.
pub(super) fn has_foot(ui: &Ui, cx: &Cx<'_>) -> bool {
    wanted(cx) && standing_foot(ui).is_some()
}

/// The bar: why it did not work the last time, how far a search for a name has
/// come, or what is missing, and the button that goes on.
pub(super) fn foot(ui: &mut Ui, cx: &Cx<'_>) {
    let Some(foot) = standing_foot(ui) else { return };
    // Under the page's column, in its middle.
    let width = ui.available_width().min(cx.t.look.page_width);
    let side = seat(ui, &cx.t).map_or((ui.available_width() - width) / 2.0, |x| x - ui.max_rect().left());
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing = egui::vec2(0.0, 0.0);
        ui.add_space(side);
        ui.vertical(|ui| {
            ui.set_width(width);
            bar(ui, cx, foot);
        });
    });
}

fn bar(ui: &mut Ui, cx: &Cx<'_>, foot: Foot) {
    let (lang, t) = (cx.lang, cx.t);
    if running(cx, KIND) && name::searching(ui, cx, true) {
        return;
    }
    for (kind, title) in [(KIND, "first.failed"), (RESTORE, "first.restore.failed")] {
        if !running(cx, kind) && wrong(cx, kind).is_some() {
            failed(ui, cx, kind, title);
            ui.add_space(4.0);
        }
    }
    let pressed = row(
        ui,
        52.0,
        |ui| {
            if !foot.says.is_empty() {
                // What is still missing is read before what will happen.
                let ink = if foot.ready { t.dim } else { t.ink };
                widgets::note(ui, RichText::new(tr(lang, foot.says)).size(t.look.label).color(ink));
            }
        },
        |ui| button(ui, &t, tr(lang, foot.key), true, foot.ready).clicked(),
    );
    if pressed {
        ui.data_mut(|d| d.insert_temp(pressed_id(), true));
        ui.ctx().request_repaint();
    }
}

/// Opens the fields for an invitation and a backup, and shows the latter.
fn type_backup(ui: &Ui) {
    ui.data_mut(|d| {
        d.insert_temp(choice_id(), Choice::New);
        d.insert_temp(other_id(), true);
        d.insert_temp(door_id(), Some(Door::Backup));
        d.insert_temp(seek_id(), true);
    });
    ui.ctx().request_repaint();
}

/// The files of names whose backup cannot be read, and the way to type it.
fn damaged(ui: &mut Ui, cx: &Cx<'_>, saved: &Saved) {
    let (lang, t) = (cx.lang, cx.t);
    if saved.damaged.is_empty() {
        return;
    }
    ui.add_space(20.0);
    widgets::banner(ui, &t, |ui| {
        for line in from_nano(lang, &saved.damaged.join("\n")).lines() {
            let path = std::path::Path::new(line).is_absolute();
            let (font, ink) = if path { (FontId::monospace(t.look.meta), t.dim) } else { (FontId::proportional(t.look.label), t.ink) };
            let mut job = LayoutJob::simple(line.into(), font, ink, ui.available_width());
            // A path has no words to keep whole.
            job.wrap.break_anywhere = path;
            ui.add(Label::new(job));
            ui.add_space(4.0);
        }
        para(ui, &t, tr(lang, "first.damaged"));
        ui.add_space(12.0);
        if button(ui, &t, tr(lang, "first.damaged.type"), false, true).clicked() {
            type_backup(ui);
        }
    });
}

/// The names to go on with, and a new one beside them.
fn names(ui: &mut Ui, cx: &Cx<'_>, saved: &Saved, choice: &mut Option<Choice>) {
    let (lang, t) = (cx.lang, cx.t);
    section(ui, &t, tr(lang, "first.saved.names"));
    let since = |name: &str| {
        let at = std::fs::metadata(kept::dir()?.join(format!("{name}.txt"))).ok()?.modified().ok()?;
        Some(say(lang, "first.saved.when", &[&ago(lang, at.elapsed().ok()?.as_secs())]))
    };
    let mut items: Vec<(Choice, &str, String)> =
        saved.names.iter().map(|n| (Choice::Saved(n.clone()), n.as_str(), since(n).unwrap_or_else(|| tr(lang, "first.saved.here").into()))).collect();
    items.push((Choice::New, tr(lang, "first.saved.new"), tr(lang, "first.saved.new.about").into()));
    for (i, (item, name, about)) in items.into_iter().enumerate() {
        if i > 0 {
            ui.add_space(tokens::GAP);
        }
        if option(ui, &t, name, &about, choice.as_ref() == Some(&item)).clicked() {
            ui.data_mut(|d| d.insert_temp(choice_id(), item.clone()));
            *choice = Some(item);
        }
    }
}

/// Going on with the saved name `name`: the way to connect and the button.
fn go_on(ui: &mut Ui, cx: &Cx<'_>, name: &str) -> Option<Entry> {
    let t = cx.t;
    let asked = way::first(ui, cx, false);
    if ended(cx, RESTORE).is_some_and(|d| !d.ok) {
        // Someone whose computer reaches the network through a friend's only.
        section(ui, &t, tr(cx.lang, "first.invite"));
        invitation(ui, cx, "first.continue.invite");
    }
    let pick = match asked {
        Asked::Now(p) => p,
        a => {
            let pick = picked(&a);
            let says = if pick.is_some() { "" } else { way::missing(ui, &a) };
            go(ui, Foot { key: "first.continue", ready: pick.is_some(), says }).then_some(pick).flatten()?
        }
    };
    Some(Entry { invite: put_in(ui, invite_id()), backup: Some(Secret(name.to_string())), ..Entry::by(pick) })
}

/// What a press that begins stands for: a new name, or what was put in for it ([`Plan`]).
/// What was typed stays in its field, to be corrected should it not work, until the home
/// has its name ([`restored`]).
fn given(ui: &Ui, pick: Pick, threes: u8) -> Entry {
    let backup = put_in(ui, restore_id()).map(|b| Secret(b.to_lowercase()));
    let node = put_in(ui, node_id()).filter(|_| backup.is_none());
    // A backup looks for no 3s, however many are picked.
    let threes = if backup.is_some() || node.is_some() { 0 } else { threes };
    Entry { invite: put_in(ui, invite_id()), node, backup, threes, ..Entry::by(pick) }
}

/// The buttons that open the other ways to begin, and the threes to look for.
fn openers(ui: &mut Ui, cx: &Cx<'_>, more: &mut bool, other: &mut bool) {
    let (lang, t) = (cx.lang, cx.t);
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing = egui::vec2(tokens::GAP, tokens::GAP);
        for (id, open, key) in [(other_id(), other, "first.other"), (threes_id(), more, "first.threes")] {
            let r = quiet_button(ui, &t, tr(lang, key));
            let folded = !*open;
            r.widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, true, !folded, tr(lang, key)));
            if r.clicked() {
                *open = folded;
                ui.data_mut(|d| {
                    d.insert_temp(id, folded);
                    d.insert_temp(shows_id(), folded);
                });
            }
        }
    });
}

/// Making a new name: the way to connect and the button, and folded under them what
/// few need: more 3s in the name, an invitation, a backup, a node file.
fn make(ui: &mut Ui, cx: &Cx<'_>, making: bool) -> Option<Entry> {
    let asked = way::first(ui, cx, making);
    let plan = Plan::of(ui);
    let pick = picked(&asked);
    ui.add_space(18.0);
    let (mut more, mut other) = (super::open_state(ui, threes_id()), super::open_state(ui, other_id()));
    // A search under way shows what it looks for, also in a window opened since.
    let searching = making && name::busy(cx);
    ui.add_enabled_ui(!making, |ui| openers(ui, cx, &mut more, &mut other));
    let mut network = None;
    if other {
        network = ui.add_enabled_ui(!making, |ui| others(ui, cx, making, pick.is_some())).inner;
    }
    let top = ui.cursor().min;
    let threes = if more || searching { name::pick(ui, cx, "name.title") } else { 0 };
    // Also when it is the last thing opened and nothing under it is.
    if more && !other {
        opened(ui, top);
    }
    let whole = !matches!(plan, Plan::Backup(false));
    let mut entry = None;
    if making {
        go(ui, Foot { key: "first.entering", ready: false, says: "" });
    } else if let Asked::Now(pick) = &asked {
        entry = whole.then(|| given(ui, pick.clone(), threes));
    } else {
        let (key, does) = plan.words(pick.as_ref());
        // What was typed wrong is said before the way that is still to be picked.
        let says = if whole && pick.is_none() { way::missing(ui, &asked) } else { does };
        if go(ui, Foot { key, ready: whole && pick.is_some(), says }) {
            entry = pick.clone().map(|p| given(ui, p, threes));
        }
    }
    if let (Some(network), Some(pick)) = (network, pick) {
        entry = Some(Entry { network: Some(network), threes, ..Entry::by(pick) });
    }
    let threes = entry.as_ref().map_or(threes, |e| e.threes);
    name::agreed(ui, cx, Id::unique("first-agreed"), (threes, 1), entry)
}

/// When the restore that runs was first seen, by the window's clock.
fn looking_id() -> Id {
    Id::unique("first-looking-since")
}

/// While a restore looks for the name: which one, for how long already, what it does or
/// waits for, and the way out of it.
fn looking(ui: &mut Ui, cx: &Cx<'_>) {
    let (lang, t) = (cx.lang, cx.t);
    let choice = ui.data(|d| d.get_temp::<Choice>(choice_id()));
    heading(ui, cx, "first.restoring", "first.restoring.about");
    let saved = ui.data(|d| d.get_temp::<Saved>(saved_id())).unwrap_or_default();
    ui.add_space(20.0);
    if let Some(Choice::Saved(name)) = saved.picked(choice) {
        widgets::note(ui, RichText::new(name).family(egui::FontFamily::Monospace).size(t.look.meta).color(t.ink));
        ui.add_space(16.0);
    }
    let run = cx.snap.jobs.iter().find(|j| j.kind == RESTORE).map_or(0, |j| j.run);
    let now = ui.input(|i| i.time);
    let (_, since) = ui.data(|d| d.get_temp::<(u64, f64)>(looking_id())).filter(|(r, _)| *r == run).unwrap_or((run, now));
    ui.data_mut(|d| d.insert_temp(looking_id(), (run, since)));
    ui.ctx().request_repaint_after(std::time::Duration::from_secs(1));
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss, reason = "a span shown to a person")]
    let minutes = ((now - since) / 60.0) as u64;
    let time = if minutes == 0 { String::new() } else { say(lang, "first.restoring.time", &[&minutes.to_string()]) };
    let halt = cx.home.join(STOP);
    if halt.exists() {
        widgets::stand(ui, &t, Work::Running, tr(lang, "first.restoring.stopping"), "", "");
        return;
    }
    let status = cx.snap.status.as_ref().filter(|_| cx.snap.node == Node::Running);
    let stage = super::home::stage_of(ui, cx, status);
    let (how, title, about) = match super::home::stood(cx, &stage) {
        // The node of the look comes and goes with it; only what it meets is told.
        Some((title, under, _)) if status.is_some() => (if stage.seeking() { Work::Running } else { Work::Note }, title, under),
        None if status.is_some() => (Work::Running, tr(lang, "first.restoring.asking").to_string(), String::new()),
        _ => (Work::Running, tr(lang, "first.restoring.begins").to_string(), String::new()),
    };
    let about = [about, time].into_iter().filter(|l| !l.is_empty()).collect::<Vec<_>>().join(" ");
    if widgets::stand(ui, &t, how, &title, &about, tr(lang, "first.restoring.stop")) {
        let _ = std::fs::write(halt, "");
    }
}

/// The file that ends a restore while it looks (`333-nano`, `restore::STOP`).
const STOP: &str = "restore.stop";

/// The way picked, when it is whole.
fn picked(asked: &Asked) -> Option<Pick> {
    if let Asked::Ready(p) | Asked::Now(p) = asked { Some(p.clone()) } else { None }
}

/// The other ways to begin, a row each that opens what it asks for under itself. What is
/// put in there the button at the foot takes; only a network of one's own has buttons
/// of its own, and they wait for a way to connect (`ready`).
fn others(ui: &mut Ui, cx: &Cx<'_>, making: bool, ready: bool) -> Option<Network> {
    let (lang, t) = (cx.lang, cx.t);
    let mut open = ui.data(|d| d.get_temp::<Option<Door>>(door_id())).flatten();
    let mut network = None;
    ui.add_space(12.0);
    let top = ui.cursor().min;
    card(ui, &t, |ui| {
        let doors = [
            (Door::Invite, "first.invite", "mail", Some(invite_id())),
            (Door::Backup, "first.restore", "key-round", Some(restore_id())),
            (Door::Node, "first.node", "file", Some(node_id())),
            (Door::Network, "first.network", "globe", None),
        ];
        for (n, (door, key, icon, holds)) in doors.into_iter().enumerate() {
            if n > 0 {
                divider(ui, &t);
            }
            let held = holds.is_some_and(|id| put_in(ui, id).is_some());
            if Item::new(tr(lang, key)).icon(icon).value(if held { tr(lang, "first.held") } else { "" }).unfold(ui, &t, open == Some(door)) {
                open = Some(door).filter(|d| open != Some(*d));
                ui.data_mut(|d| d.insert_temp(shows_id(), open.is_some()));
            }
            if open != Some(door) {
                continue;
            }
            let top = ui.cursor().min;
            ui.add_space(4.0);
            match door {
                Door::Invite => invitation(ui, cx, "first.invite.about"),
                Door::Backup => restore(ui, cx),
                Door::Node => node_file(ui, cx),
                Door::Network => network = own_network(ui, cx, making || !ready),
            }
            ui.add_space(18.0);
            opened(ui, top);
        }
        if super::files::there(cx) {
            divider(ui, &t);
            if Item::new(tr(lang, "first.offline")).icon("wifi-off").open(ui, &t) {
                without_internet(ui);
            }
        }
    });
    ui.data_mut(|d| d.insert_temp(door_id(), open));
    if open.is_none() {
        opened(ui, top);
    }
    network
}

/// The field for an invitation, and `about` it.
fn invitation(ui: &mut Ui, cx: &Cx<'_>, about: &str) {
    para(ui, &cx.t, tr(cx.lang, about));
    ui.add_space(10.0);
    let mut text = ui.data(|d| d.get_temp::<String>(invite_id())).unwrap_or_default();
    // Named: which rows are over it changes with what was just opened.
    let width = ui.available_width();
    let r = widgets::entry(ui, &cx.t, invite_id().with("field"), &mut text, "PIN@IP:PORT", width, 1);
    at_once(ui, &r);
    ui.data_mut(|d| d.insert_temp(invite_id(), text));
}

/// One more node of a name the user has on another computer (`super::nodes`): the
/// file made there.
fn node_file(ui: &mut Ui, cx: &Cx<'_>) {
    let (lang, t, id) = (cx.lang, cx.t, Id::unique("first-node-file"));
    para(ui, &t, tr(lang, "first.node.about"));
    ui.add_space(12.0);
    let kept = node_id();
    if let Some(path) = super::plugins::picked(ui, id).or_else(|| super::plugins::written(ui, cx, id, "share.path.given")) {
        ui.data_mut(|d| d.insert_temp(kept, path));
    }
    let path = put_in(ui, kept);
    if let Some(p) = &path {
        widgets::note(ui, RichText::new(p).family(egui::FontFamily::Monospace).size(t.look.meta).color(t.ink));
        ui.add_space(10.0);
    }
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing = egui::vec2(tokens::GAP, tokens::GAP);
        if button(ui, &t, tr(lang, "share.choose.file"), false, true).clicked() {
            choose::ask(ui, id, tr(lang, "first.node"), true);
        }
        if path.is_some() && button(ui, &t, tr(lang, "first.node.drop"), false, true).clicked() {
            ui.data_mut(|d| d.remove::<String>(kept));
        }
    });
}

/// A network of one's own, for the few who run one: entering it by its first name,
/// or beginning it with 333's file.
fn own_network(ui: &mut Ui, cx: &Cx<'_>, busy: bool) -> Option<Network> {
    let id = Id::unique("first-network");
    para(ui, &cx.t, tr(cx.lang, "first.network.about"));
    let mut texts: [String; 4] = ui.data(|d| d.get_temp(id.with("texts"))).unwrap_or_default();
    let file_id = id.with("file");
    let (enter, begin) = network_fields(ui, cx, busy, &mut texts, file_id);
    let [genesis, seed, seconds, file] = &texts;
    let whole = |text: &str| Some(text.trim().to_string()).filter(|t| !t.is_empty());
    let asked = (enter || begin).then(|| Network {
        genesis: whole(genesis).filter(|_| enter),
        seed: whole(seed).filter(|_| enter),
        begin: whole(file).filter(|_| begin),
        seconds: whole(seconds),
    });
    ui.data_mut(|d| d.insert_temp(id.with("texts"), texts));
    asked
}

/// The fields of [`own_network`]: its first name, a node's address, the length of a
/// round and the file; whether to enter it, or to begin one.
fn network_fields(ui: &mut Ui, cx: &Cx<'_>, busy: bool, texts: &mut [String; 4], file_id: Id) -> (bool, bool) {
    let (lang, t) = (cx.lang, cx.t);
    let [genesis, seed, seconds, file] = texts;
    if let Some(choose::Chosen::Path(p)) = choose::answer(ui, file_id) {
        *file = p;
    }
    let named = |ui: &mut Ui, key: &str| {
        ui.add_space(12.0);
        widgets::note(ui, RichText::new(tr(lang, key)).size(t.look.meta).color(t.dim));
        ui.add_space(4.0);
    };
    named(ui, "first.network.seconds");
    field(ui, &t, seconds, "19980", ui.available_width(), 1);
    section(ui, &t, tr(lang, "first.network.enter"));
    named(ui, "first.network.genesis");
    field(ui, &t, genesis, "333...", ui.available_width(), 1);
    named(ui, "first.network.seed");
    field(ui, &t, seed, "IP:PORT", ui.available_width(), 1);
    ui.add_space(tokens::GAP);
    let enter = button(ui, &t, tr(lang, "first.network.enter.go"), false, !busy && !genesis.trim().is_empty()).clicked();
    section(ui, &t, tr(lang, "first.network.begin"));
    para(ui, &t, tr(lang, "first.network.begin.about"));
    ui.add_space(8.0);
    let word = tr(lang, "tools.choose");
    if row(ui, t.look.control, |ui| drop(field(ui, &t, file, "333.txt", ui.available_width(), 1)), |ui| button(ui, &t, word, false, true).clicked()) {
        choose::ask(ui, file_id, word, true);
    }
    ui.add_space(tokens::GAP);
    let begin = button(ui, &t, tr(lang, "first.network.begin.go"), false, !busy && !file.trim().is_empty()).clicked();
    (enter, begin)
}

/// The job of kind `kind` that failed; one its user ended did not.
fn wrong<'a>(cx: &'a Cx<'_>, kind: &str) -> Option<&'a Done> {
    let left = ["nano.name.quit", "nano.restore.quit"].map(|key| tr(Lang::En, key));
    ended(cx, kind).filter(|d| !d.ok && !left.iter().any(|l| d.said.contains(l)))
}

/// Why the job of kind `kind` failed, under the heading `title`, if it did. Words of the
/// nano that the window has no translation of are for whoever asks to see them.
fn failed(ui: &mut Ui, cx: &Cx<'_>, kind: &str, title: &str) {
    let (lang, t) = (cx.lang, cx.t);
    let Some(d) = wrong(cx, kind) else { return };
    let said = from_nano(lang, &d.said);
    let raw = lang != Lang::En && said == d.said;
    ui.add_space(12.0);
    ui.add(Label::new(RichText::new(tr(lang, title)).family(strong()).size(t.look.label).color(t.bad)).selectable(false));
    if !raw {
        ui.add(Label::new(RichText::new(said).size(t.look.meta).color(t.bad)).wrap());
        return;
    }
    let id = Id::unique(("first-why", kind));
    let open = super::open_state(ui, id);
    if open {
        ui.add(Label::new(RichText::new(said).size(t.look.meta).color(t.dim)).wrap());
    } else if widgets::word_link(ui, &t, tr(lang, "first.failed.more")).clicked() {
        ui.data_mut(|m| m.insert_temp(id, true));
    }
}

/// What is wrong with the backup typed so far, for the line under its field.
fn fault(lang: Lang, f: BackupFault) -> String {
    match f {
        BackupFault::Start => tr(lang, "first.fault.start").to_string(),
        BackupFault::Letter(c, group) => say(lang, "first.fault.letter", &[&c.to_string(), &group.to_string()]),
        BackupFault::Short(n) => say(lang, "first.fault.short", &[&n.to_string()]),
        BackupFault::Long(n) => say(lang, "first.fault.long", &[&n.to_string()]),
        BackupFault::Typo(Some(group)) => say(lang, "first.fault.group", &[&group.to_string()]),
        BackupFault::Typo(None) => tr(lang, "first.fault.typo").to_string(),
    }
}

/// The groups of `text` as they are written down, to hold against the paper: what is in
/// group `n` of them.
fn group(text: &str, n: usize) -> String {
    let all: String = text.chars().filter(|c| !c.is_whitespace()).collect();
    all.chars().skip(n333_wire::BACKUP_HRP.len() + 1 + (n - 1) * 4).take(4).collect()
}

/// Typing a backup: its field, and under it whether it is whole and where it is not. The
/// window keeps it in the field until the home has its name.
fn restore(ui: &mut Ui, cx: &Cx<'_>) {
    let (lang, t) = (cx.lang, cx.t);
    para(ui, &t, tr(lang, "first.restore.about"));
    ui.add_space(10.0);
    let id = restore_id();
    let mut text = ui.data(|d| d.get_temp::<String>(id)).unwrap_or_default();
    let width = ui.available_width();
    let r = widgets::entry(ui, &t, id.with("field"), &mut text, "333backup1 ...", width, 2);
    at_once(ui, &r);
    if !text.trim().is_empty() {
        ui.add_space(8.0);
        let (words, ink) = match backup_fault(&text) {
            None => (tr(lang, "first.fault.none").to_string(), t.ink),
            // Still being typed: how much is missing, and nothing wrong yet.
            Some(f @ BackupFault::Short(_)) => (fault(lang, f), t.dim),
            Some(f) => {
                let at = if let BackupFault::Letter(_, n) | BackupFault::Typo(Some(n)) = f { group(&text, n) } else { String::new() };
                (if at.is_empty() { fault(lang, f) } else { format!("{} {at}", fault(lang, f)) }, t.bad)
            }
        };
        widgets::note(ui, RichText::new(words).size(t.look.label).color(ink));
    }
    ui.data_mut(|d| d.insert_temp(id, text));
    sought(ui);
}

fn started_id() -> Id {
    Id::unique("first-restored-started")
}

/// Once the home has a name: starts the node once after a restore, and lets go
/// of what this step was told, to ask again should the folder go meanwhile.
pub(super) fn restored(ui: &Ui, cx: &mut Cx<'_>) {
    // A node of a name from another computer comes with no backup to show, whose card
    // starts the node of a new one.
    let entered = ended(cx, KIND).is_some_and(|d| d.ok) && !backup::fresh(cx) && !super::open_state(ui, backup::started_id());
    if (entered || ended(cx, RESTORE).is_some_and(|d| d.ok)) && !super::open_state(ui, started_id()) {
        ui.data_mut(|d| d.insert_temp(started_id(), true));
        cx.orders.push(Order::Start);
    }
    if ui.data(|d| d.get_temp::<u64>(listed_id())).is_some() {
        ui.data_mut(|d| {
            d.remove_temp::<u64>(listed_id());
            d.remove_temp::<Saved>(saved_id());
            d.remove_temp::<Choice>(choice_id());
            d.remove_temp::<bool>(other_id());
            d.remove_temp::<Option<Door>>(door_id());
            d.remove_temp::<bool>(threes_id());
            d.remove_temp::<bool>(seek_id());
            for id in [restore_id(), invite_id(), node_id()] {
                d.remove::<String>(id);
            }
        });
        cx.orders.push(Order::Forget(backup::LIST));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_saved_name_comes_before_a_new_one() {
        let one = Saved::read("333aa\nThe saved backup of 333bb cannot be read:\n/home/sam/333-backups/333bb.txt");
        assert_eq!((one.names.as_slice(), one.damaged.len()), (["333aa".to_string()].as_slice(), 2));
        let saved = |n: &str| Some(Choice::Saved(n.into()));
        assert_eq!(one.picked(None), saved("333aa"));
        assert_eq!(one.picked(Some(Choice::New)), Some(Choice::New));
        // Its file went meanwhile: no other is taken in its place.
        assert_eq!(one.picked(saved("333cc")), None);
        let two = Saved::read("333aa\n333cc\n");
        assert_eq!(two.picked(None), None);
        assert_eq!(two.picked(saved("333cc")), saved("333cc"));
        assert_eq!(Saved::read("").picked(None), Some(Choice::New));
    }
}
