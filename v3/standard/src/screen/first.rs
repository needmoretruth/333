//! The first run: a home with no identity gets one from the window, so nobody
//! needs a terminal. The user picks how the node connects (directly, through the
//! Tor module the app carries, or through a VPN alone: [`super::way`]), each with
//! what other nodes then see and none picked beforehand, and one button enters the
//! network through the built-in genesis; or an invitation joins it
//! ([`crate::entry`]). The user may also pick a name with more 3s, which takes longer
//! ([`super::name`]), or bring the file that makes this computer one more node of a
//! name they have ([`super::nodes`]). Tor where it is blocked opens the warning first, and its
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
use crate::ui::tokens;
use crate::ui::widgets::{self, button, field, option, para, row, section};
use egui::text::LayoutJob;
use egui::{Align, FontId, Id, Label, RichText, Ui};
use n333_modkit::kept;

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

fn other_id() -> Id {
    Id::unique("first-other-open")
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

/// Set to bring the backup's field, or why a restore failed, into view.
fn seek_id() -> Id {
    Id::unique("first-seek")
}

fn sought(ui: &mut Ui) {
    if ui.data_mut(|d| d.remove_temp::<bool>(seek_id())).unwrap_or(false) {
        ui.scroll_to_cursor(Some(Align::Center));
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
        ui.data_mut(|d| {
            d.insert_temp(listed_id(), tries);
            d.insert_temp(seek_id(), tries > 0);
        });
        cx.orders.push(backup::list());
    } else if let Some(d) = ended(cx, backup::LIST) {
        let now = if d.ok { Saved::read(&d.said) } else { Saved::default() };
        ui.data_mut(|d| {
            if d.get_temp::<Saved>(saved_id()).is_some_and(|was| was != now) {
                d.insert_temp(seek_id(), tries > 0);
            }
            d.insert_temp(saved_id(), now);
        });
    }
    ui.data(|d| d.get_temp::<Saved>(saved_id()))
}

fn heading(ui: &mut Ui, cx: &Cx<'_>, title: &str, about: &str) {
    ui.add_space(28.0);
    ui.add(Label::new(RichText::new(tr(cx.lang, title)).family(strong()).size(cx.t.look.hero).color(cx.t.ink)).wrap().selectable(false));
    ui.add_space(10.0);
    ui.add(Label::new(RichText::new(tr(cx.lang, about)).size(cx.t.look.text).color(cx.t.dim)).wrap().selectable(false));
}

/// The step itself: the names saved here, if there are some, then the way to
/// connect and the button that goes on with one or makes a new one.
pub(super) fn show(ui: &mut Ui, cx: &mut Cx<'_>) {
    if running(cx, RESTORE) {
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
    super::home::threshold(ui, cx);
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
        Some(Choice::New) => make(ui, cx, making, if saved.names.is_empty() { "name.title" } else { "first.saved.new.title" }),
        Some(Choice::Saved(name)) => go_on(ui, cx, name),
        None => {
            failed(ui, cx, RESTORE, "first.restore.failed");
            sought(ui);
            None
        }
    };
    if choice != Some(Choice::New) {
        ui.add_space(16.0);
        if button(ui, &cx.t, tr(cx.lang, "first.other"), false, true).clicked() {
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
    let go = go(ui, Foot { key, ready: !making, hint: false });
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
    /// Whether it says beside the button what is still missing.
    hint: bool,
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
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing = egui::vec2(0.0, 0.0);
        ui.add_space((ui.available_width() - width) / 2.0);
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
    if !running(cx, KIND) && wrong(cx, KIND).is_some() {
        failed(ui, cx, KIND, "first.failed");
        ui.add_space(4.0);
    }
    let pressed = row(
        ui,
        52.0,
        |ui| {
            if foot.hint {
                widgets::note(ui, RichText::new(tr(lang, "first.pick")).size(t.look.meta).color(t.dim));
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
    let (lang, t) = (cx.lang, cx.t);
    let asked = way::first(ui, cx, false);
    let mut invite = String::new();
    if ended(cx, RESTORE).is_some_and(|d| !d.ok) {
        failed(ui, cx, RESTORE, "first.restore.failed");
        sought(ui);
        // Someone whose computer reaches the network through a friend's only.
        ui.add_space(16.0);
        invite = ui.data(|d| d.get_temp::<String>(invite_id())).unwrap_or_default();
        field(ui, &t, &mut invite, "PIN@IP:PORT", ui.available_width(), 1);
        ui.data_mut(|d| d.insert_temp(invite_id(), invite.clone()));
        ui.add_space(8.0);
        para(ui, &t, tr(lang, "first.continue.invite"));
    }
    let pick = match asked {
        Asked::Now(p) => Some(p),
        Asked::Panel => None,
        a => {
            let pick = picked(&a);
            go(ui, Foot { key: "first.continue", ready: pick.is_some(), hint: way::untouched(ui) }).then_some(pick).flatten()
        }
    }?;
    let invite = Some(invite.trim().to_string()).filter(|i| !i.is_empty());
    Some(Entry { invite, backup: Some(Secret(name.to_string())), ..Entry::by(pick) })
}

/// What the button at the foot begins: a new name, or what was chosen above it. Someone
/// who pasted an invitation, chose a node file or typed a backup means that, whichever
/// button they press.
fn given(ui: &Ui, pick: Pick) -> Entry {
    let text = |id: Id| ui.data(|d| d.get_temp::<String>(id)).map(|t| t.trim().to_string()).filter(|t| !t.is_empty());
    let backup = text(restore_id()).filter(|b| b.contains("333backup1"));
    if backup.is_some() {
        ui.data_mut(|d| d.remove::<String>(restore_id()));
    }
    Entry { invite: text(invite_id()), node: text(node_id()).filter(|_| backup.is_none()), backup: backup.map(Secret), ..Entry::by(pick) }
}

/// Making a new name: the way to connect, the name, and the button (or the
/// buttons of Tor's own panel), the name under `title`; an invitation and a backup under it.
fn make(ui: &mut Ui, cx: &Cx<'_>, making: bool, title: &str) -> Option<Entry> {
    let (lang, t) = (cx.lang, cx.t);
    let asked = way::first(ui, cx, making);
    let threes = name::pick(ui, cx, title);
    let mut entry = None;
    if making {
        go(ui, Foot { key: "first.entering", ready: false, hint: false });
    } else if let Asked::Now(pick) = &asked {
        entry = Some(Entry::by(pick.clone()));
    } else if matches!(asked, Asked::Panel) {
        failed(ui, cx, KIND, "first.failed");
    } else {
        let pick = picked(&asked);
        if go(ui, Foot { key: "first.enter", ready: pick.is_some(), hint: way::untouched(ui) }) {
            entry = pick.map(|p| given(ui, p));
        }
    }
    // The task of the moment first: making a name. Joining by an invitation and
    // typing a backup are for the few who have one, a click away; open after a
    // restore that failed, so why stays in sight.
    let open = super::open_state(ui, other_id()) || ended(cx, RESTORE).is_some_and(|d| !d.ok);
    if !open {
        ui.add_space(16.0);
        if button(ui, &t, tr(lang, "first.other"), false, true).clicked() {
            ui.data_mut(|d| d.insert_temp(other_id(), true));
        }
    } else if let Some(e) = ui.add_enabled_ui(!making, |ui| others(ui, cx, making, picked(&asked))).inner {
        entry = Some(e);
    }
    let entry = entry.map(|e| Entry { threes: if e.backup.is_some() { 0 } else { threes }, ..e });
    // A backup looks for no 3s, however many are picked above.
    if entry.as_ref().is_some_and(|e| e.backup.is_some()) {
        return entry;
    }
    name::agreed(ui, cx, Id::unique("first-agreed"), (threes, 1), entry)
}

/// While a restore looks for the name: which one, and that it goes on.
fn looking(ui: &mut Ui, cx: &Cx<'_>) {
    let t = cx.t;
    let choice = ui.data(|d| d.get_temp::<Choice>(choice_id()));
    heading(ui, cx, "first.restoring", "first.restoring.about");
    let saved = ui.data(|d| d.get_temp::<Saved>(saved_id())).unwrap_or_default();
    ui.add_space(20.0);
    if let Some(Choice::Saved(name)) = saved.picked(choice) {
        widgets::note(ui, RichText::new(name).family(egui::FontFamily::Monospace).size(t.look.meta).color(t.ink));
        ui.add_space(16.0);
    }
    widgets::wait_run(ui, &t);
}

/// The way picked, when it is whole.
fn picked(asked: &Asked) -> Option<Pick> {
    if let Asked::Ready(p) | Asked::Now(p) = asked { Some(p.clone()) } else { None }
}

/// Joining by an invitation and restoring from a backup, under the first task; the
/// entry either asks for. Both wait for a way to connect, `pick`.
fn others(ui: &mut Ui, cx: &Cx<'_>, making: bool, pick: Option<Pick>) -> Option<Entry> {
    let (lang, t) = (cx.lang, cx.t);
    let mut entry = None;
    section(ui, &t, tr(lang, "first.invite"));
    let id = invite_id();
    let mut text = ui.data(|d| d.get_temp::<String>(id)).unwrap_or_default();
    // The button follows what the field held when this frame began.
    let typed = !text.trim().is_empty();
    let join = row(
        ui,
        t.look.row + 8.0,
        |ui| {
            field(ui, &t, &mut text, "PIN@IP:PORT", ui.available_width(), 1);
        },
        |ui| button(ui, &t, tr(lang, "first.join"), false, !making && typed && pick.is_some()).clicked(),
    );
    if join && let Some(pick) = pick.clone() {
        entry = Some(Entry { invite: Some(text.clone()), ..Entry::by(pick) });
    }
    ui.data_mut(|d| d.insert_temp(id, text.clone()));
    para(ui, &t, tr(lang, "first.invite.about"));
    // Restoring and a node file take the invitation too, when one is pasted above.
    let invite = Some(text.trim().to_string()).filter(|i| !i.is_empty());
    let file = node_file(ui, cx, making || pick.is_none());
    let backup = restore(ui, cx, making || pick.is_none());
    if super::files::there(cx) {
        section(ui, &t, tr(lang, "first.offline"));
        para(ui, &t, tr(lang, "first.offline.about"));
        ui.add_space(12.0);
        if button(ui, &t, tr(lang, "first.offline"), false, !making).clicked() {
            without_internet(ui);
        }
    }
    let network = network(ui, cx, making || pick.is_none());
    if let Some(pick) = pick {
        if let Some(file) = file {
            entry = Some(Entry { invite, node: Some(file), ..Entry::by(pick) });
        } else if let Some(backup) = backup {
            entry = Some(Entry { invite, backup: Some(backup), ..Entry::by(pick) });
        } else if network.is_some() {
            entry = Some(Entry { network, ..Entry::by(pick) });
        }
    }
    entry
}

/// One more node of a name the user has on another computer (`super::nodes`): the
/// file made there, once it is chosen and the button pressed.
fn node_file(ui: &mut Ui, cx: &Cx<'_>, busy: bool) -> Option<String> {
    let (lang, t, id) = (cx.lang, cx.t, Id::unique("first-node-file"));
    section(ui, &t, tr(lang, "first.node"));
    para(ui, &t, tr(lang, "first.node.about"));
    ui.add_space(12.0);
    let kept = node_id();
    if let Some(path) = super::plugins::picked(ui, id).or_else(|| super::plugins::written(ui, cx, id, "share.path.given")) {
        ui.data_mut(|d| d.insert_temp(kept, path));
    }
    let path = ui.data(|d| d.get_temp::<String>(kept));
    if let Some(p) = &path {
        widgets::note(ui, RichText::new(p).family(egui::FontFamily::Monospace).size(t.look.meta).color(t.ink));
        ui.add_space(10.0);
    }
    let mut go = false;
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing = egui::vec2(tokens::GAP, tokens::GAP);
        if button(ui, &t, tr(lang, "share.choose.file"), false, !busy).clicked() {
            super::choose::ask(ui, id, tr(lang, "first.node"), true);
        }
        go = path.is_some() && button(ui, &t, tr(lang, "first.join"), false, !busy).clicked();
    });
    path.filter(|_| go)
}

/// A network of one's own, for the few who run one: entering it by its first name,
/// or beginning it with 333's file. Folded away until asked for.
fn network(ui: &mut Ui, cx: &Cx<'_>, busy: bool) -> Option<Network> {
    let (lang, t) = (cx.lang, cx.t);
    let id = Id::unique("first-network");
    ui.add_space(24.0);
    let mut open = super::open_state(ui, id);
    if widgets::quiet_button(ui, &t, tr(lang, "first.network")).clicked() {
        open = !open;
        ui.data_mut(|d| d.insert_temp(id, open));
    }
    if !open {
        return None;
    }
    ui.add_space(8.0);
    para(ui, &t, tr(lang, "first.network.about"));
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

/// The fields of [`network`]: its first name, a node's address, the length of a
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

/// The job of kind `kind` that failed; a search its user left did not.
fn wrong<'a>(cx: &'a Cx<'_>, kind: &str) -> Option<&'a Done> {
    ended(cx, kind).filter(|d| !d.ok && !d.said.contains(tr(Lang::En, "nano.name.quit")))
}

/// Why the job of kind `kind` failed, under the heading `title`, if it did.
fn failed(ui: &mut Ui, cx: &Cx<'_>, kind: &str, title: &str) {
    let (lang, t) = (cx.lang, cx.t);
    if let Some(d) = wrong(cx, kind) {
        ui.add_space(12.0);
        ui.add(Label::new(RichText::new(tr(lang, title)).family(strong()).size(t.look.meta).color(t.bad)).selectable(false));
        ui.add(Label::new(RichText::new(crate::catalog::from_nano(lang, &d.said)).size(t.look.meta).color(t.bad)).wrap());
    }
}

/// Restoring from a typed backup: its field and button, and why it failed. Returns the backup when the button was pressed.
/// The field is emptied once the restore begins: the window keeps the backup
/// no longer than the job that types it into the nano.
fn restore(ui: &mut Ui, cx: &Cx<'_>, busy: bool) -> Option<Secret> {
    let (lang, t) = (cx.lang, cx.t);
    section(ui, &t, tr(lang, "first.restore"));
    let id = restore_id();
    let mut text = ui.data(|d| d.get_temp::<String>(id)).unwrap_or_default();
    let typed = text.contains("333backup1");
    let go = row(
        ui,
        t.look.row + 8.0,
        |ui| {
            field(ui, &t, &mut text, "333backup1 ...", ui.available_width(), 1);
        },
        |ui| button(ui, &t, tr(lang, "first.restore.go"), false, !busy && typed).clicked(),
    );
    let backup = go.then(|| Secret(std::mem::take(&mut text)));
    ui.data_mut(|d| d.insert_temp(id, text));
    para(ui, &t, tr(lang, "first.restore.about"));
    failed(ui, cx, RESTORE, "first.restore.failed");
    sought(ui);
    backup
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
            d.remove_temp::<bool>(seek_id());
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
