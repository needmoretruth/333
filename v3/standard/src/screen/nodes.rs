//! The nodes of this home's name (spec/stable.md 4.2), by the machine each runs on: this
//! computer, the user's other computers and an ESP32 board. Over them how they do and
//! what 333 takes here, every figure measured, never written down. The one way to more
//! of them ([`add`]) opens under it.

mod add;
mod machines;
mod total;

use super::first::{ended, running};
use super::{Cx, open_state};
use crate::catalog::{Lang, from_nano, tr};
use crate::computers::Computers;
use crate::grow::{self, ADD, REMOVE};
use crate::link::Node;
use crate::ui::widgets::{note, section};
use egui::{Id, RichText, Ui};

/// How the node of this computer stands.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Stands {
    On,
    /// Between two: starting, or stopped for a moment to take or leave a node.
    Between,
    Off,
}

fn stands(cx: &Cx<'_>) -> Stands {
    match cx.snap.node {
        Node::Running => Stands::On,
        _ if [ADD, REMOVE, grow::MOVE].iter().any(|k| running(cx, k)) => Stands::Between,
        Node::Unknown | Node::Starting | Node::Restarting => Stands::Between,
        Node::Stopped | Node::Stopping | Node::Failed(_) => Stands::Off,
    }
}

/// The nodes of this name on other computers, as the network shows them.
fn others(cx: &Cx<'_>) -> Vec<String> {
    let names = cx.snap.status.as_ref().map(|s| s.names.clone()).unwrap_or_default();
    names.iter().filter(|n| n.mine && !n.own).map(|n| n.id.clone()).collect()
}

fn computers_id() -> Id {
    Id::unique("nodes-computers")
}

/// What the computers are called, read again once a second.
fn computers(ui: &Ui, cx: &Cx<'_>) -> Computers {
    let now = ui.input(|i| i.time);
    if let Some((at, c)) = ui.data(|d| d.get_temp::<(f64, Computers)>(computers_id()))
        && now - at < 1.0
    {
        return c;
    }
    let c = Computers::read(cx.home);
    ui.data_mut(|d| d.insert_temp(computers_id(), (now, c.clone())));
    c
}

/// Changes them, here and in the home.
fn change(ui: &Ui, cx: &Cx<'_>, how: impl FnOnce(&mut Computers)) {
    let mut c = Computers::read(cx.home);
    how(&mut c);
    let _ = c.save(cx.home);
    // Asked before: the window's state is locked while its data is written.
    let now = ui.input(|i| i.time);
    ui.data_mut(|d| d.insert_temp(computers_id(), (now, c)));
}

/// Why the job of kind `kind` did not do it, if it did not. A search the user ended
/// did what they asked.
pub(super) fn failed(ui: &mut Ui, cx: &Cx<'_>, kind: &str) {
    if let Some(d) = ended(cx, kind).filter(|d| !d.ok && !quit(&d.said)) {
        ui.add_space(8.0);
        note(ui, RichText::new(from_nano(cx.lang, &d.said)).size(cx.t.look.meta).color(cx.t.bad));
    }
}

/// Whether the nano says that the user ended it.
fn quit(said: &str) -> bool {
    ["nano.name.quit", "nano.node.none_added"].iter().any(|k| said.contains(tr(Lang::En, k)))
}

/// The page.
pub(super) fn show(ui: &mut Ui, cx: &mut Cx<'_>) {
    let t = cx.t;
    super::manual::under(ui, cx, "nodes.title");
    let machine = super::machine::looked(ui, cx);
    total::show(ui, cx, machine.as_deref());
    // A node of the name is signed by its keys, which may be on the other computer.
    let board = if super::apart::away(ui, cx) { false } else { add::show(ui, cx, machine.as_deref()) };
    machines::removed(ui, cx);
    ui.add_space(t.look.gap_card);
    machines::here(ui, cx, machine.as_deref());
    machines::there(ui, cx);
    if !board {
        machines::board(ui, cx);
    }
    super::apart::among_nodes(ui, cx);
    section(ui, &t, tr(cx.lang, "nodes.same"));
    note(ui, RichText::new(tr(cx.lang, "nodes.same.about")).size(t.look.label).color(t.dim));
    super::me::show(ui, cx);
    machines::remove(ui, cx);
}
