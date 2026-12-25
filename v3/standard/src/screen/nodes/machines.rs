//! One card for each machine: this computer with what its nodes share and what each
//! takes for itself, the user's other computers as the network shows their nodes, and
//! the ESP32 board as it says of itself.

use super::super::Cx;
use super::super::board;
use super::super::home::short;
use super::super::me::written;
use super::{Stands, change, computers, ended, failed, open_state, others, stands};
use crate::catalog::{bytes, rough, say, tr};
use crate::computers::LONGEST;
use crate::grow::{self, REMOVE};
use crate::link::Order;
use crate::machine::{Machine, Part};
use crate::status::Name;
use crate::ui::fonts::{medium, strong};
use crate::ui::logo;
use crate::ui::widgets::{self, Item, Work, ask, button, card, centred, divider, entry, icon_button, line, note, quiet_button, row, stand};
use egui::{Align2, FontFamily, FontId, Id, Label, RichText, Sense, Ui, vec2};

/// More nodes than this and the list opens with [`FIRST`] of them.
const FEW: usize = 8;
const FIRST: usize = 5;

/// From this width on what a node takes stands in columns; under it, in a line.
const WIDE: f32 = 640.0;
/// How wide a column of figures is, and the room of a node's two buttons.
const COLUMN: f32 = 104.0;
const TOOLS: f32 = 104.0;
/// The room before the words of a row, for its icon or its light.
const LEAD: f32 = 40.0;

fn sure_id() -> Id {
    Id::unique("nodes-remove")
}

fn known(cx: &Cx<'_>, id: &str) -> Option<Name> {
    cx.snap.status.as_ref().and_then(|s| s.names.iter().find(|n| n.id == id).cloned())
}

/// The head of a machine's card: its icon, its name, the user's own for it, and at the
/// end what `right` draws.
fn head(ui: &mut Ui, cx: &Cx<'_>, icon: &str, name: &str, about: &str, right: impl FnOnce(&mut Ui)) {
    let t = cx.t;
    ui.add_space(8.0);
    row(
        ui,
        58.0,
        |ui| {
            ui.spacing_mut().item_spacing.x = 0.0;
            let (at, _) = ui.allocate_exact_size(vec2(26.0, 26.0), Sense::hover());
            logo::icon(&mut ui.new_child(egui::UiBuilder::new().max_rect(at)), icon, 26.0, t.ink);
            ui.add_space(LEAD - 26.0);
            centred(ui, |ui| {
                line(ui, RichText::new(name).family(strong()).size(t.look.section).color(t.ink));
                if !about.is_empty() {
                    ui.add_space(3.0);
                    line(ui, RichText::new(about).size(t.look.meta).color(t.dim));
                }
            });
        },
        right,
    );
    ui.add_space(6.0);
}

/// A figure of a column, its right edge at the column's.
fn cell(ui: &mut Ui, cx: &Cx<'_>, text: &str, strong: bool) {
    let t = cx.t;
    let (rect, _) = ui.allocate_exact_size(vec2(COLUMN, 24.0), Sense::hover());
    let (size, ink) = if strong { (t.look.text, t.ink) } else { (t.look.meta, t.dim) };
    ui.painter().text(rect.right_center(), Align2::RIGHT_CENTER, text, FontId::new(size, FontFamily::Proportional), ink);
}

/// What a node does, in a word or two, and whether its light is on.
fn does(cx: &Cx<'_>, n: Option<&Name>, here: bool) -> (String, bool) {
    let lang = cx.lang;
    let text = |k: &str| (tr(lang, k).to_string(), false);
    match (stands(cx), n) {
        (Stands::Off, _) if here => text("nodes.off"),
        (Stands::Between, _) if here => text("nodes.between"),
        (Stands::Off, _) => text("nodes.unseen"),
        (Stands::Between, _) => text("nodes.looking"),
        (_, Some(n)) if n.praying => (tr(lang, "nodes.prayed").into(), true),
        _ if here => text("nodes.waits"),
        (_, None) => text("nodes.unmet"),
        (_, Some(n)) => {
            let s = cx.snap.status.as_ref();
            let (now, net) = s.map_or((0, 0), |s| (s.epoch, s.net));
            match n.last {
                Some(last) if now.saturating_sub(last) <= 1 => text("nodes.last.before"),
                Some(last) => (say(lang, "nodes.last", &[&rough(lang, now.saturating_sub(last) * net)]), false),
                None => text("nodes.waits"),
            }
        }
    }
}

/// The first words of a node's row: its light, its name and what it does.
fn who(ui: &mut Ui, cx: &Cx<'_>, id: &str, tag: Option<&str>, here: bool, takes: Option<&str>) {
    let t = cx.t;
    let (does, on) = does(cx, known(cx, id).as_ref(), here);
    ui.spacing_mut().item_spacing.x = 0.0;
    let (at, _) = ui.allocate_exact_size(vec2(26.0, 20.0), Sense::hover());
    ui.painter().circle_filled(at.center(), 5.0, if on { t.dot_good } else { t.edge_strong });
    ui.add_space(LEAD - 26.0);
    centred(ui, |ui| {
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 8.0;
            ui.add(Label::new(written(&short(id), &FontId::monospace(t.look.text), t.seal_ink, t.ink)).selectable(false));
            if let Some(tag) = tag {
                widgets::tag(ui, &t, tag, t.dim);
            }
        });
        ui.add_space(3.0);
        note(ui, RichText::new(does).size(t.look.meta).color(t.dim));
        if let Some(takes) = takes {
            note(ui, RichText::new(takes).size(t.look.meta).color(t.dim));
        }
    });
}

/// The small button that copies a node's name.
fn copies(ui: &mut Ui, cx: &Cx<'_>, id: &str) {
    let t = cx.t;
    widgets::copy_by(ui, id, (tr(cx.lang, "copy"), tr(cx.lang, "copied")), |ui, word| {
        icon_button(ui, &t, if word == tr(cx.lang, "copied") { "check" } else { "copy" }, word)
    });
}

/// What the nodes here share: the program, its connections and what it keeps of the
/// others. All that is measured of the node, less what each says it holds alone.
fn shared(cx: &Cx<'_>, m: Option<&Machine>) -> Option<[u64; 2]> {
    let holds: Vec<(u64, u64)> = cx.snap.names.own.iter().filter_map(|id| known(cx, id)?.holds).collect();
    let m = m.filter(|_| !holds.is_empty())?;
    let kept: u64 = m.disk.iter().filter(|(p, _)| matches!(p, Part::Own | Part::Others)).map(|p| p.1).sum();
    let sum = holds.iter().fold([0, 0], |[a, b], (x, y)| [a + x, b + y]);
    Some([m.node?.saturating_sub(sum[0]), kept.saturating_sub(sum[1])])
}

/// The row over the nodes, for what they share, with the names of the columns.
fn shared_row(ui: &mut Ui, cx: &Cx<'_>, [memory, disk]: [u64; 2], wide: bool) {
    let (lang, t) = (cx.lang, cx.t);
    let takes = say(lang, "nodes.takes", &[&bytes(lang, memory), &bytes(lang, disk)]);
    if wide {
        row(
            ui,
            26.0,
            |_| (),
            |ui| {
                ui.spacing_mut().item_spacing.x = 0.0;
                ui.add_space(TOOLS);
                cell(ui, cx, tr(lang, "machine.disk"), false);
                cell(ui, cx, tr(lang, "machine.memory"), false);
            },
        );
    }
    let words = |ui: &mut Ui| {
        ui.spacing_mut().item_spacing.x = 0.0;
        ui.add_space(LEAD);
        centred(ui, |ui| {
            note(ui, RichText::new(tr(lang, "nodes.shared")).family(medium()).size(t.look.text).color(t.ink));
            ui.add_space(3.0);
            note(ui, RichText::new(if wide { tr(lang, "nodes.shared.about") } else { &takes }).size(t.look.meta).color(t.dim));
        });
    };
    row(ui, 60.0, words, |ui| {
        ui.spacing_mut().item_spacing.x = 0.0;
        if wide {
            ui.add_space(TOOLS);
            cell(ui, cx, &bytes(lang, disk), true);
            cell(ui, cx, &bytes(lang, memory), true);
        }
    });
}

/// One node of this computer.
fn mine(ui: &mut Ui, cx: &Cx<'_>, id: &str, first: bool, wide: bool, figures: bool) {
    let (lang, t) = (cx.lang, cx.t);
    let holds = known(cx, id).and_then(|n| n.holds).filter(|_| figures);
    let takes = holds.filter(|_| !wide).map(|(m, d)| say(lang, "nodes.takes", &[&bytes(lang, m), &bytes(lang, d)]));
    let tag = first.then(|| tr(lang, "names.own"));
    let idle = ![grow::ADD, REMOVE, grow::MOVE].iter().any(|k| super::running(cx, k)) && stands(cx) != Stands::Between;
    ui.add_space(6.0);
    row(
        ui,
        if takes.is_some() { 76.0 } else { 56.0 },
        |ui| who(ui, cx, id, tag, true, takes.as_deref()),
        |ui| {
            ui.spacing_mut().item_spacing.x = 0.0;
            // Their room is the same with one button or two, so the columns stand still.
            let (tools, _) = ui.allocate_exact_size(vec2(TOOLS, t.look.control_sm), Sense::hover());
            let mut tools = ui.new_child(egui::UiBuilder::new().max_rect(tools).layout(egui::Layout::right_to_left(egui::Align::Center)));
            tools.spacing_mut().item_spacing.x = 6.0;
            copies(&mut tools, cx, id);
            // The name itself is not one to remove.
            if !first && idle && icon_button(&mut tools, &t, "trash-2", tr(lang, "nodes.remove")).clicked() {
                ui.data_mut(|d| d.insert_temp(sure_id(), id.to_string()));
            }
            if wide && figures {
                let not = tr(lang, "nodes.unknown").to_string();
                cell(ui, cx, &holds.map_or_else(|| not.clone(), |h| bytes(lang, h.1)), holds.is_some());
                cell(ui, cx, &holds.map_or(not, |h| bytes(lang, h.0)), holds.is_some());
            }
        },
    );
    ui.add_space(6.0);
}

/// This computer and its nodes.
pub(super) fn here(ui: &mut Ui, cx: &mut Cx<'_>, m: Option<&Machine>) {
    let (lang, t) = (cx.lang, cx.t);
    let own = cx.snap.names.own.clone();
    let called = computers(ui, cx).here;
    let all_id = Id::unique("nodes-all");
    card(ui, &t, |ui| {
        let name = called.clone().unwrap_or_else(|| tr(lang, "nodes.here").into());
        let about = match &called {
            Some(_) => format!("{}, {}", tr(lang, "nodes.here"), super::total::many(cx, own.len())),
            None => super::total::many(cx, own.len()),
        };
        let mut renames = false;
        head(ui, cx, "laptop", &name, &about, |ui| renames = icon_button(ui, &t, "pencil", tr(lang, "nodes.call")).clicked());
        calling(ui, cx, "here", renames, called.as_deref(), |c, name| c.call_here(name));
        divider(ui, &t);
        let wide = ui.available_width() >= WIDE;
        let on = stands(cx) == Stands::On;
        if let Some(shared) = shared(cx, m).filter(|_| on) {
            ui.add_space(8.0);
            shared_row(ui, cx, shared, wide);
            divider(ui, &t);
        }
        let all = own.len() <= FEW || open_state(ui, all_id);
        for (i, id) in own.iter().enumerate().take(if all { own.len() } else { FIRST }) {
            if i > 0 {
                divider(ui, &t);
            }
            mine(ui, cx, id, i == 0, wide, on);
        }
        if own.len() > FEW {
            divider(ui, &t);
            ui.add_space(6.0);
            let word = if all { tr(lang, "nodes.fewer").to_string() } else { say(lang, "nodes.rest", &[&(own.len() - FIRST).to_string()]) };
            if quiet_button(ui, &t, &word).clicked() {
                ui.data_mut(|d| d.insert_temp(all_id, !all));
            }
            ui.add_space(6.0);
        }
    });
}

/// Which name is being typed, and what is typed.
#[derive(Clone, Debug, Default)]
struct Calling {
    whose: String,
    text: String,
}

/// The field a computer is named in, under the row that asked for it (`asks`); `how` puts
/// the name where it goes.
fn calling(ui: &mut Ui, cx: &Cx<'_>, whose: &str, asks: bool, was: Option<&str>, how: impl Fn(&mut crate::computers::Computers, &str)) {
    let (lang, t) = (cx.lang, cx.t);
    let (id, field) = (Id::unique("nodes-calling"), Id::unique(("nodes-calling-field", whose)));
    let mut now: Calling = ui.data(|d| d.get_temp(id)).unwrap_or_default();
    if asks {
        let close = now.whose == whose;
        now = if close { Calling::default() } else { Calling { whose: whose.into(), text: was.unwrap_or_default().into() } };
        ui.memory_mut(|m| m.request_focus(field));
    }
    if now.whose == whose {
        let typing = ui.memory(|m| m.has_focus(field));
        let (enter, escape) = ui.input(|i| (i.key_pressed(egui::Key::Enter), i.key_pressed(egui::Key::Escape)));
        super::super::pages::keep_escape(ui.ctx());
        let mut done = (enter && typing).then(|| now.text.clone());
        ui.add_space(4.0);
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing = vec2(10.0, 10.0);
            let width = ui.available_width().min(300.0);
            entry(ui, &t, field, &mut now.text, tr(lang, "nodes.call.hint"), width, 1);
            if button(ui, &t, tr(lang, "tag.save"), true, true).clicked() {
                done = Some(now.text.clone());
            }
            if button(ui, &t, tr(lang, "plugins.cancel"), false, true).clicked() || escape {
                now = Calling::default();
            }
        });
        // The nodes of one computer take one name: those there are, to press.
        let names: Vec<String> = if whose == "here" { Vec::new() } else { computers(ui, cx).names() };
        if !names.is_empty() {
            ui.add_space(8.0);
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing = vec2(6.0, 6.0);
                for name in names.iter().filter(|n| Some(n.as_str()) != was) {
                    if quiet_button(ui, &t, name).clicked() {
                        done = Some(name.clone());
                    }
                }
            });
        }
        ui.add_space(4.0);
        note(ui, RichText::new(tr(lang, "nodes.call.about")).size(t.look.meta).color(t.dim));
        ui.add_space(12.0);
        if now.text.chars().count() > LONGEST {
            now.text = now.text.chars().take(LONGEST).collect();
        }
        if let Some(name) = done {
            change(ui, cx, |c| how(c, &name));
            now = Calling::default();
        }
    }
    ui.data_mut(|d| d.insert_temp(id, now));
}

/// The user's other computers.
pub(super) fn there(ui: &mut Ui, cx: &Cx<'_>) {
    let (lang, t) = (cx.lang, cx.t);
    let ids = others(cx);
    if ids.is_empty() {
        return;
    }
    for (name, few) in computers(ui, cx).sorted(&ids) {
        ui.add_space(t.look.gap_card);
        card(ui, &t, |ui| {
            let title = name.clone().unwrap_or_else(|| tr(lang, "nodes.there").into());
            let mut renames = false;
            // One name for all of them; those with none take theirs one by one.
            let group = name.as_ref().map(|n| format!("computer {n}")).or_else(|| (few.len() == 1).then(|| "computer".to_string()));
            head(ui, cx, "monitor", &title, &super::total::many(cx, few.len()), |ui| {
                renames = group.is_some()
                    && if name.is_some() {
                        icon_button(ui, &t, "pencil", tr(lang, "nodes.call")).clicked()
                    } else {
                        quiet_button(ui, &t, tr(lang, "nodes.call")).clicked()
                    };
            });
            if let Some(whose) = &group {
                calling(ui, cx, whose, renames, name.as_deref(), |c, n| c.call(&few, n));
            }
            for id in &few {
                divider(ui, &t);
                ui.add_space(6.0);
                let mut one = false;
                row(
                    ui,
                    56.0,
                    |ui| who(ui, cx, id, None, false, None),
                    |ui| {
                        ui.spacing_mut().item_spacing.x = 0.0;
                        copies(ui, cx, id);
                        if few.len() > 1 {
                            one = icon_button(ui, &t, "pencil", tr(lang, "nodes.call")).clicked();
                        }
                    },
                );
                calling(ui, cx, id, one, name.as_deref(), |c, n| c.call(std::slice::from_ref(id), n));
                ui.add_space(6.0);
            }
            divider(ui, &t);
            ui.add_space(12.0);
            note(ui, RichText::new(tr(lang, "nodes.there.takes")).size(t.look.meta).color(t.dim));
            ui.add_space(12.0);
        });
    }
}

/// The ESP32 board, when this computer has its module.
pub(super) fn board(ui: &mut Ui, cx: &mut Cx<'_>) {
    if !(cx.has("esp32") && cx.snap.installed.iter().any(|(n, _)| n == "esp32")) {
        return;
    }
    let (lang, t) = (cx.lang, cx.t);
    ui.add_space(t.look.gap_card);
    card(ui, &t, |ui| {
        if let Some(b) = board::facts(cx) {
            let about = say(lang, "nodes.board.chip", &["ESP32-S3", &b.build]);
            head(ui, cx, "cpu", tr(lang, "nodes.board"), &about, |_| ());
            divider(ui, &t);
            ui.add_space(6.0);
            row(ui, 56.0, |ui| who(ui, cx, &b.id, None, false, None), |ui| copies(ui, cx, &b.id));
            ui.add_space(6.0);
            divider(ui, &t);
            for (name, said) in [("machine.memory", &b.memory), ("nodes.board.storage", &b.storage)] {
                Item::new(tr(lang, name)).value(said.as_deref().unwrap_or_else(|| tr(lang, "nodes.board.unsaid"))).show(ui, &t);
                divider(ui, &t);
            }
        }
        super::super::modules::module_row(ui, cx, "esp32");
    });
}

/// How removing a node went, until the next thing is begun.
pub(super) fn removed(ui: &mut Ui, cx: &mut Cx<'_>) {
    let (lang, t) = (cx.lang, cx.t);
    if super::running(cx, REMOVE) {
        ui.add_space(t.look.gap_card);
        stand(ui, &t, Work::Running, tr(lang, "nodes.removing"), "", "");
        return;
    }
    let Some(ok) = ended(cx, REMOVE).map(|d| d.ok) else { return };
    ui.add_space(t.look.gap_card);
    if !ok {
        failed(ui, cx, REMOVE);
    } else if stand(ui, &t, Work::Done, tr(lang, "nodes.removed"), tr(lang, "nodes.removed.about"), tr(lang, "nodes.ok")) {
        cx.orders.push(Order::Forget(REMOVE));
    }
}

/// Asks before a node is stopped for good.
pub(super) fn remove(ui: &Ui, cx: &mut Cx<'_>) {
    let Some(id) = ui.data(|d| d.get_temp::<String>(sure_id())) else { return };
    let (lang, t) = (cx.lang, cx.t);
    let body = say(lang, "nodes.remove.sure", &[&short(&id)]);
    if let Some(yes) = ask(ui, &t, sure_id(), tr(lang, "nodes.remove.title"), &body, tr(lang, "nodes.remove"), tr(lang, "plugins.cancel")) {
        ui.data_mut(|d| d.remove_temp::<String>(sure_id()));
        if yes {
            cx.orders.push(Order::Forget(grow::ADD));
            cx.orders.push(Order::Job(grow::remove(&id)));
        }
    }
}
