//! The first run: a home with no identity gets one from the window, so nobody
//! needs a terminal. The user picks once how the node connects (directly, the
//! default, or through the Tor module the app carries), each with what other
//! nodes then see, and one button enters the network through the built-in
//! genesis; or an invitation joins it ([`crate::entry`]). Tor where it is
//! blocked opens the warning first, and its buttons enter. Then the node starts
//! (`333-nano start`, as the program's own words say, so it runs after
//! restarts). The backup `enter` and `join` print is shown once, with why to
//! keep it and a copy button, until the user says it is written down; the
//! window keeps it in memory only.

use super::{Cx, tor};
use crate::catalog::tr;
use crate::entry::{Entry, KIND};
use crate::jobs::Done;
use crate::link::{Node, Order};
use crate::ui::fonts::strong;
use crate::ui::tokens;
use crate::ui::widgets::{self, button, field, option, para, row, section};
use egui::{Id, Label, RichText, Ui};

/// The backup in what the nano said: from `333backup1` to the end of its line
/// (groups of four), whatever language the rest is in.
fn backup_in(said: &str) -> Option<String> {
    let at = said.find("333backup1")?;
    let line = said.get(at..)?.lines().next()?.trim();
    Some(line.to_string()).filter(|l| l.len() > 20)
}

/// The job of this run, once it has ended.
fn ended<'a>(cx: &'a Cx<'_>) -> Option<&'a Done> {
    cx.snap.jobs.iter().find(|j| j.kind == KIND && !j.running)
}

/// Whether the first-run step shows instead of the node's state: the home has
/// no identity and nothing runs.
#[must_use]
pub(super) fn wanted(cx: &Cx<'_>) -> bool {
    !cx.snap.has_identity && cx.snap.node == Node::Stopped
}

/// The two ways to connect; returns whether Tor is picked. Without a carried Tor
/// module there is nothing to pick and the node connects directly.
fn way(ui: &mut Ui, cx: &Cx<'_>) -> bool {
    if !cx.snap.can_tor {
        return false;
    }
    let (lang, t) = (cx.lang, cx.t);
    let id = Id::unique("first-way-tor");
    let mut tor_on = ui.data(|d| d.get_temp::<bool>(id)).unwrap_or(false);
    section(ui, &t, tr(lang, "first.way"));
    ui.add_space(14.0);
    if option(ui, &t, tr(lang, "first.direct"), tr(lang, "first.direct.about"), !tor_on).clicked() {
        tor_on = false;
        tor::close_first(ui);
    }
    ui.add_space(tokens::GAP);
    if option(ui, &t, tr(lang, "first.tor"), tr(lang, "first.tor.about"), tor_on).clicked() {
        tor_on = true;
    }
    ui.data_mut(|d| d.insert_temp(id, tor_on));
    tor_on
}

/// The step itself: what it does, the way to connect, the button (or the Tor
/// warning in its place), and joining by an invitation.
pub(super) fn show(ui: &mut Ui, cx: &mut Cx<'_>) {
    let (lang, t) = (cx.lang, cx.t);
    let running = cx.snap.jobs.iter().any(|j| j.kind == KIND && j.running);
    ui.add_space(28.0);
    ui.add(Label::new(RichText::new(tr(lang, "first.title")).family(strong()).size(tokens::HERO).color(t.ink)).selectable(false));
    ui.add_space(10.0);
    ui.add(Label::new(RichText::new(tr(lang, "first.about")).size(tokens::TEXT).color(t.dim)).wrap().selectable(false));
    let tor_on = way(ui, cx);
    ui.add_space(22.0);
    let mut entry = None;
    if running {
        button(ui, &t, tr(lang, "first.entering"), true, false);
    } else if tor_on && tor::warned(cx) {
        match tor::first(ui, cx) {
            Some(tor::Go::On) => entry = Some(Entry { tor: true, ..Entry::default() }),
            Some(tor::Go::Bridges(bridges)) => entry = Some(Entry { tor: true, bridges, ..Entry::default() }),
            None => {}
        }
    } else if button(ui, &t, tr(lang, "first.enter"), true, true).clicked() {
        entry = Some(Entry { tor: tor_on, ..Entry::default() });
    }
    if let Some(d) = ended(cx).filter(|d| !d.ok) {
        ui.add_space(12.0);
        ui.add(Label::new(RichText::new(tr(lang, "first.failed")).family(strong()).size(tokens::META).color(t.bad)).selectable(false));
        ui.add(Label::new(RichText::new(&d.said).size(tokens::META).color(t.bad)).wrap());
    }
    section(ui, &t, tr(lang, "first.invite"));
    let id = Id::unique("first-invite-text");
    let mut text = ui.data(|d| d.get_temp::<String>(id)).unwrap_or_default();
    // The button follows what the field held when this frame began.
    let typed = !text.trim().is_empty();
    let join = row(
        ui,
        tokens::ROW + 8.0,
        |ui| {
            field(ui, &t, &mut text, "PIN@IP:PORT", ui.available_width(), 1);
        },
        |ui| button(ui, &t, tr(lang, "first.join"), false, !running && typed).clicked(),
    );
    if join {
        entry = Some(Entry { tor: tor_on, invite: Some(text.clone()), ..Entry::default() });
    }
    ui.data_mut(|d| d.insert_temp(id, text));
    para(ui, &t, tr(lang, "first.invite.about"));
    if let Some(e) = entry {
        cx.orders.push(Order::Enter(e));
    }
}

/// After the identity is made: starts the node once, and shows the backup
/// until the user says it is written down. Returns whether it showed.
pub(super) fn backup(ui: &mut Ui, cx: &mut Cx<'_>) -> bool {
    let Some(code) = ended(cx).filter(|d| d.ok).and_then(|d| backup_in(&d.said)) else { return false };
    let (lang, t) = (cx.lang, cx.t);
    let (started, kept, copied) = (Id::unique("first-started"), Id::unique("first-kept"), Id::unique("first-copied"));
    if !ui.data(|d| d.get_temp::<bool>(started)).unwrap_or(false) {
        ui.data_mut(|d| d.insert_temp(started, true));
        cx.orders.push(Order::Start);
    }
    if ui.data(|d| d.get_temp::<bool>(kept)).unwrap_or(false) {
        return false;
    }
    section(ui, &t, tr(lang, "backup.title"));
    ui.add_space(14.0);
    ui.add(Label::new(RichText::new(&code).family(egui::FontFamily::Monospace).size(17.0).color(t.ink)).wrap());
    ui.add_space(12.0);
    ui.add(Label::new(RichText::new(tr(lang, "backup.about")).size(tokens::TEXT).color(t.dim)).wrap().selectable(false));
    ui.add_space(16.0);
    let was_copied = ui.data(|d| d.get_temp::<bool>(copied)).unwrap_or(false);
    let mut copy = false;
    let done = row(
        ui,
        tokens::ROW,
        |ui| copy = button(ui, &t, tr(lang, if was_copied { "backup.copied" } else { "backup.copy" }), false, true).clicked(),
        |ui| button(ui, &t, tr(lang, "backup.done"), true, true).clicked(),
    );
    if copy {
        ui.ctx().copy_text(code);
        ui.data_mut(|d| d.insert_temp(copied, true));
    }
    if done {
        ui.data_mut(|d| d.insert_temp(kept, true));
    }
    widgets::rule(ui, &t);
    true
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_backup_is_found_in_any_language() {
        let said = "Your identity: 3331abc\nRun it.\n\n\nYour backup: 333backup1 qqqq wwww eeee rrrr\nWrite it down.";
        assert_eq!(backup_in(said).as_deref(), Some("333backup1 qqqq wwww eeee rrrr"));
        assert_eq!(backup_in("백업: 333backup1 qqqq wwww eeee rrrr\n적어 두세요."), Some("333backup1 qqqq wwww eeee rrrr".into()));
        assert_eq!(backup_in("no backup here"), None);
    }
}
