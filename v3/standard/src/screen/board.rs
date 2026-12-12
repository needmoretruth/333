//! The ESP32 board under its module's row, while the module is on: what the
//! module found on the USB ports, and what can be done to the board (write the
//! firmware, set it up over the cable or a Wi-Fi, its screen and the screen's
//! Korean). Each action is `333-nano esp32 ...` as a job ([`crate::jobs`]): the
//! module is switched off for it, so the port is free, and on again after.

use super::Cx;
use crate::catalog::{say, tr};
use crate::jobs::{Job, Step};
use crate::link::Order;
use crate::ui::tokens;
use crate::ui::widgets::{button, field};
use egui::{Id, RichText, Ui};
use std::time::Duration;

/// The module's name, and the kind of its jobs.
const NAME: &str = "esp32";

/// A job of `333-nano esp32 <words>` with the module off meanwhile.
fn board_job(words: &[&[&str]], env: Vec<(String, String)>) -> Job {
    let nano = |w: &[&str]| Step::Nano(w.iter().map(|s| (*s).to_string()).collect());
    let mut steps = vec![nano(&["module", "off", NAME]), Step::Pause(Duration::from_secs(2))];
    steps.extend(words.iter().map(|w| nano(&[&[NAME], *w].concat())));
    Job { kind: NAME.into(), steps, after: vec![nano(&["module", "on", NAME])], env, input: None, held: false }
}

/// The board as the module found it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Board {
    /// None found yet, or none plugged in.
    None,
    /// One that does not answer: no 333 firmware on it.
    Silent,
    /// A 333 board without an identity.
    New,
    /// A set-up board.
    On,
}

/// What the module says it found, in the window's words, and which board.
fn found(cx: &Cx<'_>) -> (String, Board) {
    let lang = cx.lang;
    let value = cx.snap.status.as_ref().and_then(|s| s.module(NAME)).and_then(|m| m.value("board")).unwrap_or("");
    let words: Vec<&str> = value.split(' ').collect();
    match words.as_slice() {
        ["silent", port] => (say(lang, "board.silent", &[&port_name(port)]), Board::Silent),
        ["new", port, _] => (say(lang, "board.new", &[&port_name(port)]), Board::New),
        ["on", port, _, id] => (say(lang, "board.on", &[&short(id), &port_name(port)]), Board::On),
        ["none"] => (tr(lang, "board.none").to_string(), Board::None),
        _ => (tr(lang, "board.looking").to_string(), Board::None),
    }
}

/// The port as the system names the device (`/dev/ttyACM1`, not the long
/// name by USB identity the module uses to find it again).
fn port_name(port: &str) -> String {
    std::fs::canonicalize(port).map_or_else(|_| port.to_string(), |p| p.display().to_string())
}

/// An identity cut to its first characters, as the window shows names.
fn short(id: &str) -> String {
    id.chars().take(12).collect()
}

/// What was added to the boards of this computer (`parts.txt` of the module).
fn added(cx: &Cx<'_>, part: &str) -> bool {
    let file = n333_modkit::Registry::of_home(cx.home).data(NAME).join("parts.txt");
    std::fs::read_to_string(file).is_ok_and(|t| t.lines().any(|l| l.trim() == part))
}

/// The panel under the module's row.
pub(super) fn panel(ui: &mut Ui, cx: &mut Cx<'_>, on: bool) {
    if !on {
        return;
    }
    let (lang, t) = (cx.lang, cx.t);
    let job = cx.snap.jobs.iter().find(|j| j.kind == NAME).cloned();
    let busy = job.as_ref().is_some_and(|j| j.running);
    // While a job runs the module is off, so it says nothing of the board.
    let (text, board) = if busy { (String::new(), Board::None) } else { found(cx) };
    if !text.is_empty() {
        ui.add(egui::Label::new(RichText::new(text).size(tokens::META).color(t.dim)).wrap());
    }
    let wifi_id = Id::unique("board-wifi");
    let mut wifi_open: bool = ui.data(|d| d.get_temp(wifi_id)).unwrap_or(false) && matches!(board, Board::New | Board::On);
    let mut asked: Option<Job> = None;
    if board != Board::None {
        ui.add_space(tokens::GAP);
        asked = actions(ui, cx, board, &mut wifi_open);
    }
    if wifi_open && let Some(j) = wifi(ui, cx, busy) {
        asked = Some(j);
        wifi_open = false;
    }
    ui.data_mut(|d| d.insert_temp(wifi_id, wifi_open));
    if let Some(j) = job {
        let (text, colour) = match (j.running, j.ok) {
            (true, _) => (tr(lang, "board.working").to_string(), t.quiet),
            (false, true) => (crate::catalog::from_nano(lang, j.said.lines().last().unwrap_or_default()), t.seal_ink),
            (false, false) => (crate::catalog::from_nano(lang, j.said.lines().last().unwrap_or_default()), t.quiet),
        };
        ui.add_space(tokens::GAP);
        ui.add(egui::Label::new(RichText::new(text).size(tokens::META).color(colour)).wrap().selectable(true));
    }
    if let Some(j) = asked {
        cx.orders.push(Order::Job(j));
    }
    ui.add_space(tokens::GAP + 4.0);
}

/// The buttons for what can be done with this board next: firmware on a silent
/// one, an identity on a new one, parts and updates on a set-up one.
fn actions(ui: &mut Ui, cx: &Cx<'_>, board: Board, wifi_open: &mut bool) -> Option<Job> {
    let (lang, t) = (cx.lang, cx.t);
    let (screen, ko) = (added(cx, "screen"), added(cx, "ko"));
    let mut asked = None;
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing = egui::vec2(tokens::GAP, tokens::GAP);
        let mut act = |ui: &mut Ui, key: &str, words: &[&[&str]]| {
            if button(ui, &t, tr(lang, key), key == "board.flash" || key == "board.setup", true).clicked() {
                asked = Some(board_job(words, Vec::new()));
            }
        };
        match board {
            Board::Silent => act(ui, "board.flash", &[&["flash"]]),
            Board::New => act(ui, "board.setup", &[&["setup"]]),
            Board::On => {
                act(ui, if screen { "board.screen_off" } else { "board.screen_on" }, &[&[if screen { "remove" } else { "add" }, "screen"]]);
                if screen {
                    act(ui, if ko { "board.ko_off" } else { "board.ko_on" }, &[&[if ko { "remove" } else { "add" }, "ko"]]);
                }
                act(ui, "board.update", &[&["update"]]);
            }
            Board::None => {}
        }
        if matches!(board, Board::New | Board::On) && button(ui, &t, tr(lang, "board.wifi"), *wifi_open, true).clicked() {
            *wifi_open = !*wifi_open;
        }
    });
    asked
}

/// The Wi-Fi name and password, then setting the board up to use it.
fn wifi(ui: &mut Ui, cx: &Cx<'_>, busy: bool) -> Option<Job> {
    let (lang, t) = (cx.lang, cx.t);
    let (ssid_id, pass_id) = (Id::unique("board-ssid"), Id::unique("board-pass"));
    let mut ssid: String = ui.data(|d| d.get_temp(ssid_id)).unwrap_or_default();
    let mut pass: String = ui.data(|d| d.get_temp(pass_id)).unwrap_or_default();
    ui.add_space(tokens::GAP);
    field(ui, &t, &mut ssid, tr(lang, "board.ssid"), ui.available_width(), 1);
    ui.add_space(4.0);
    let width = ui.available_width();
    ui.add_sized([width, tokens::CONTROL], egui::TextEdit::singleline(&mut pass).password(true).hint_text(tr(lang, "board.password")));
    ui.add_space(tokens::GAP);
    let go = button(ui, &t, tr(lang, "board.wifi_setup"), true, !busy && !ssid.trim().is_empty()).clicked();
    let job = go.then(|| {
        board_job(
            &[&["wifi"], &["setup", "--via", "wifi"]],
            vec![("N333_WIFI_SSID".into(), ssid.trim().to_string()), ("N333_WIFI_PASSWORD".into(), pass.clone())],
        )
    });
    if go {
        pass.clear();
    }
    ui.data_mut(|d| {
        d.insert_temp(ssid_id, ssid);
        d.insert_temp(pass_id, pass);
    });
    job
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_board_action_frees_the_port_first_and_switches_back_on() {
        let j = board_job(&[&["wifi"], &["setup", "--via", "wifi"]], Vec::new());
        let words = |s: &Step| if let Step::Nano(w) = s { w.join(" ") } else { "pause".into() };
        let steps: Vec<String> = j.steps.iter().map(words).collect();
        assert_eq!(steps, ["module off esp32", "pause", "esp32 wifi", "esp32 setup --via wifi"]);
        assert_eq!(j.after.iter().map(words).collect::<Vec<_>>(), ["module on esp32"]);
    }
}
