//! The ESP32 board under its module's row: what the module found on the USB
//! ports, how far a command on the board is, and what can be done next (write the
//! firmware, set the board up over a Wi-Fi or the cable, its screen and the
//! screen's Korean). Each action is `333-nano esp32 ...` as a job
//! ([`crate::jobs`]). The module stays on meanwhile: it lets the command have the
//! port and says how far it is, so the board never leaves the window for it.

use super::Cx;
use crate::catalog::{say, tr};
use crate::jobs::{Done, Job, Step};
use crate::link::{Node, Order};
use crate::ui::tokens;
use crate::ui::widgets::{self, button, field, wait_bar, wait_run};
use egui::{Id, RichText, Ui};

/// The module's name, and the kind of its jobs.
const NAME: &str = "esp32";
/// The version of the firmware this window carries, as the board says its own.
const CARRIED: &str = env!("CARGO_PKG_VERSION");

/// A job of `333-nano esp32 <words>`.
fn board_job(words: &[&str], env: Vec<(String, String)>) -> Job {
    let step = Step::Nano(std::iter::once(NAME).chain(words.iter().copied()).map(String::from).collect());
    Job { kind: NAME.into(), steps: vec![step], after: Vec::new(), env, input: None, held: false }
}

/// How a board's firmware stands to the one this window carries.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Age {
    Older,
    Same,
    /// Another computer or a later app wrote it: what this window would write
    /// takes the board back, so it offers none of that.
    Newer,
}

/// The age of `build` against `carried`. A build that is no version number is
/// one to replace.
fn age(build: &str, carried: &str) -> Age {
    if build == carried {
        Age::Same
    } else if n333_modkit::manifest::newer(build, carried) {
        Age::Newer
    } else {
        Age::Older
    }
}

/// What a board's firmware has beside the node.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
struct Parts {
    screen: bool,
    korean: bool,
}

/// The board as the module found it (its state value `board`, `watch.rs`).
#[derive(Clone, Debug, PartialEq, Eq)]
enum Board {
    /// The module has not looked yet.
    Looking,
    /// None is plugged in.
    None,
    /// One was plugged in and is asked who it is.
    Asking,
    /// This user may not open its port.
    Denied(String),
    /// Another program has its port.
    Taken(String),
    /// It does not answer: no 333 firmware on it.
    Silent,
    /// A 333 board with no name, its version and parts.
    New(String, Option<Parts>),
    /// A set-up board: its version, name and parts.
    On(String, String, Option<Parts>),
    /// A command works on it: which, and how far of 100.
    Busy(String, Option<u8>),
}

impl Board {
    /// Reads the module's word for it.
    fn read(value: &str) -> Self {
        let words: Vec<&str> = value.split(' ').collect();
        let parts = |word: Option<&&str>| match word {
            None | Some(&"?") => None,
            Some(w) => Some(Parts { screen: w.split(',').any(|p| p == "screen"), korean: w.split(',').any(|p| p == "ko") }),
        };
        match words.as_slice() {
            ["none"] => Self::None,
            ["asking", _] => Self::Asking,
            ["denied", port] => Self::Denied((*port).into()),
            ["taken", port] => Self::Taken((*port).into()),
            ["silent", _] => Self::Silent,
            ["new", _, build, rest @ ..] => Self::New((*build).into(), parts(rest.first())),
            ["on", _, build, id, rest @ ..] => Self::On((*build).into(), (*id).into(), parts(rest.first())),
            ["busy", work, percent] => Self::Busy((*work).into(), percent.parse().ok()),
            _ => Self::Looking,
        }
    }

    /// Whether a board is there to work on.
    const fn there(&self) -> bool {
        matches!(self, Self::Silent | Self::New(..) | Self::On(..) | Self::Busy(..))
    }
}

/// A name cut to its first characters.
fn short(id: &str) -> String {
    n333_wire::name_start(id).into()
}

/// What the module says, in the window's words: the line that says how the
/// board is, and under it what to do or know.
fn words(cx: &Cx<'_>, board: &Board) -> (String, String) {
    let lang = cx.lang;
    let text = |k: &str| tr(lang, k).to_string();
    let version = |build: &str| match age(build, CARRIED) {
        Age::Same => say(lang, "board.latest", &[build]),
        Age::Older => say(lang, "board.older", &[build, CARRIED]),
        Age::Newer => say(lang, "board.newer", &[build]),
    };
    match board {
        Board::Looking => (text("board.looking"), String::new()),
        Board::None => (text("board.none"), text("board.none.do")),
        Board::Asking => (text("board.asking"), String::new()),
        Board::Denied(port) => (text("board.found"), say(lang, "board.denied", &[&port_name(port)])),
        Board::Taken(port) => (text("board.found"), say(lang, "board.taken", &[&port_name(port)])),
        Board::Silent => (text("board.found"), text("board.silent")),
        Board::New(..) => (text("board.found"), text("board.new")),
        Board::On(build, id, _) => (say(lang, "board.on", &[&short(id)]), version(build)),
        Board::Busy(work, _) => {
            let key = match work.as_str() {
                "flash" => "board.busy.flash",
                "update" => "board.busy.update",
                "screen" => "board.busy.screen",
                "screen-off" => "board.busy.screen_off",
                "language" => "board.busy.language",
                "setup" => "board.busy.setup",
                "wifi" => "board.busy.wifi",
                _ => "board.busy",
            };
            (text(key), text("board.keep"))
        }
    }
}

/// The port as the system names the device (`/dev/ttyACM1`, not the long
/// name by USB identity the module uses to find it again).
fn port_name(port: &str) -> String {
    std::fs::canonicalize(port).map_or_else(|_| port.to_string(), |p| p.display().to_string())
}

/// What was added to the last board seen (`parts.txt` of the module), until
/// the board itself says it.
fn noted(cx: &Cx<'_>) -> Parts {
    let file = n333_modkit::Registry::of_home(cx.home).data(NAME).join("parts.txt");
    let text = std::fs::read_to_string(file).unwrap_or_default();
    let has = |part: &str| text.lines().any(|l| l.trim() == part);
    Parts { screen: has("screen"), korean: has("ko") }
}

/// Whether a board is on a USB port while the module is off, looked at once a
/// second.
fn plugged(ui: &Ui) -> bool {
    let (id, now) = (Id::unique("board-plugged"), ui.input(|i| i.time));
    let (at, there): (f64, bool) = ui.data(|d| d.get_temp(id)).unwrap_or((f64::MIN, false));
    ui.ctx().request_repaint_after(std::time::Duration::from_secs(1));
    if now - at < 1.0 {
        return there;
    }
    let there = n333_modkit::ports::found().is_some();
    ui.data_mut(|d| d.insert_temp(id, (now, there)));
    there
}

/// What a set-up board says of itself, for the page that lists the machines.
pub(super) struct Facts {
    /// Its node's name.
    pub id: String,
    /// The version of its firmware.
    pub build: String,
    /// The memory it uses and has left, and the storage it fills of what it has; none
    /// where its firmware does not say.
    pub memory: Option<String>,
    pub storage: Option<String>,
}

/// How much of the board's flash one block of its journal is.
const BLOCK: u64 = 64 << 10;
/// The blocks its journal keeps empty, or one or two that it is about to.
const SPARE: u64 = 4;

/// The board that is plugged in, once it has a name.
pub(super) fn facts(cx: &Cx<'_>) -> Option<Facts> {
    let module = cx.snap.status.as_ref()?.module(NAME)?;
    let Board::On(build, id, _) = Board::read(module.value("board")?) else { return None };
    let holds = module.value("board-holds").unwrap_or_default();
    let n = |key: &str| holds.split(' ').find_map(|w| w.strip_prefix(key)?.strip_prefix('=')?.parse::<u64>().ok());
    let left = n("free").map(|f| f + n("psram").unwrap_or(0));
    let start = n("boot").map(|b| b + n("boot-psram").unwrap_or(0));
    let size = |n: u64| crate::catalog::bytes(cx.lang, n);
    let of = |used: u64, left: u64| say(cx.lang, "nodes.board.of", &[&size(used), &size(left)]);
    let memory = start.zip(left).map(|(s, l)| of(s.saturating_sub(l), l));
    let storage = n("blocks").zip(n("of")).map(|(b, all)| {
        // Full is how it always is after a while: it lets go of what nobody needs to
        // write the next (the firmware's journal), so nothing about it runs out.
        if all.saturating_sub(b) <= SPARE { say(cx.lang, "nodes.board.round", &[&size(all * BLOCK)]) } else { of(b * BLOCK, all.saturating_sub(b) * BLOCK) }
    });
    Some(Facts { id, build, memory, storage })
}

/// The two lines of `words`, the first in the text's size.
fn said(ui: &mut Ui, cx: &Cx<'_>, (head, under): &(String, String)) {
    let t = cx.t;
    widgets::note(ui, RichText::new(head).size(t.look.text).color(t.ink));
    if !under.is_empty() {
        ui.add_space(2.0);
        widgets::note(ui, RichText::new(under).size(t.look.meta).color(t.dim));
    }
}

/// How the last command ended, until the board it was for is taken out or the
/// next one starts. A failure stays: taking the board out can be its cause.
fn ended(ui: &mut Ui, cx: &Cx<'_>, job: &Done, board: &Board) {
    let (lang, t) = (cx.lang, cx.t);
    let id = Id::unique("board-ended");
    let gone: Option<String> = ui.data(|d| d.get_temp(id));
    if job.ok && *board == Board::None {
        ui.data_mut(|d| d.insert_temp(id, job.said.clone()));
        return;
    }
    let text = crate::catalog::from_nano(lang, job.said.lines().last().unwrap_or_default());
    if text.is_empty() || gone.as_ref() == Some(&job.said) {
        return;
    }
    ui.add_space(tokens::GAP);
    let colour = if job.ok { t.ink } else { t.bad };
    ui.add(egui::Label::new(RichText::new(text).size(t.look.meta).color(colour)).wrap().selectable(true));
}

/// What to say while nothing looks for a board, "" for nothing: the module is
/// off, or the node it runs with is. `None` while it looks.
fn idle(ui: &Ui, cx: &Cx<'_>, on: bool) -> Option<&'static str> {
    if !on {
        return Some(if plugged(ui) { "board.plugged" } else { "" });
    }
    matches!(cx.snap.node, Node::Stopped | Node::Failed(_)).then_some("board.node_off")
}

/// How far a command is of 100, or only that it works.
fn progress(ui: &mut Ui, cx: &Cx<'_>, percent: Option<u8>) {
    ui.add_space(tokens::GAP + 2.0);
    match percent {
        Some(p) => wait_bar(ui, &cx.t, f32::from(p) / 100.0),
        None => wait_run(ui, &cx.t),
    }
    ui.ctx().request_repaint_after(std::time::Duration::from_millis(250));
}

/// The panel under the module's row.
pub(super) fn panel(ui: &mut Ui, cx: &mut Cx<'_>, on: bool) {
    if let Some(key) = idle(ui, cx, on) {
        if !key.is_empty() {
            widgets::note(ui, RichText::new(tr(cx.lang, key)).size(cx.t.look.meta).color(cx.t.dim));
            ui.add_space(tokens::GAP + 4.0);
        }
        return;
    }
    let job = cx.snap.jobs.iter().find(|j| j.kind == NAME).cloned();
    let running = job.as_ref().is_some_and(|j| j.running);
    let value = cx.snap.status.as_ref().and_then(|s| s.module(NAME)).and_then(|m| m.value("board")).unwrap_or("");
    let mut board = Board::read(value);
    // Pressed, and the module has not said so yet.
    if running && !matches!(board, Board::Busy(..)) {
        board = Board::Busy(String::new(), None);
    }
    if running {
        ui.data_mut(|d| d.remove::<String>(Id::unique("board-ended")));
    }
    said(ui, cx, &words(cx, &board));
    let wifi_id = Id::unique("board-wifi");
    let settable = matches!(board, Board::New(..) | Board::On(..));
    let mut wifi_open: bool = ui.data(|d| d.get_temp(wifi_id)).unwrap_or(false) && (settable || matches!(board, Board::Busy(..)));
    let mut asked: Option<Job> = None;
    match &board {
        Board::Busy(_, percent) => progress(ui, cx, *percent),
        b if b.there() => {
            ui.add_space(tokens::GAP + 2.0);
            asked = actions(ui, cx, b, &mut wifi_open);
        }
        _ => {}
    }
    if wifi_open
        && settable
        && let Some(j) = wifi(ui, cx, matches!(board, Board::On(..)))
    {
        asked = Some(j);
        wifi_open = false;
    }
    ui.data_mut(|d| d.insert_temp(wifi_id, wifi_open));
    if let Some(j) = job.filter(|j| !j.running) {
        ended(ui, cx, &j, &board);
    }
    if let Some(j) = asked {
        cx.orders.push(Order::Job(j));
    }
    ui.add_space(tokens::GAP + 4.0);
}

/// The buttons for what can be done with this board next, the likeliest first:
/// firmware on a silent one, a Wi-Fi or the cable for a new one, a newer firmware
/// and the parts on a set-up one.
fn actions(ui: &mut Ui, cx: &Cx<'_>, board: &Board, wifi_open: &mut bool) -> Option<Job> {
    let (lang, t) = (cx.lang, cx.t);
    let mut asked = None;
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing = egui::vec2(tokens::GAP, tokens::GAP);
        let mut act = |ui: &mut Ui, key: &str, main: bool, words: &[&str]| {
            if button(ui, &t, tr(lang, key), main, true).clicked() {
                asked = Some(board_job(words, Vec::new()));
            }
        };
        let mut wifi = |ui: &mut Ui, key: &str, main: bool| {
            if button(ui, &t, tr(lang, key), main, true).clicked() {
                *wifi_open = !*wifi_open;
            }
        };
        match board {
            Board::Silent => act(ui, "board.flash", true, &["flash"]),
            Board::New(build, _) => {
                wifi(ui, "board.wifi_setup", true);
                act(ui, "board.setup", false, &["setup"]);
                if age(build, CARRIED) == Age::Older {
                    act(ui, "board.update", false, &["update"]);
                }
            }
            Board::On(build, _, parts) => {
                let (parts, age) = (parts.unwrap_or_else(|| noted(cx)), age(build, CARRIED));
                if age == Age::Older {
                    act(ui, "board.update", true, &["update"]);
                }
                if parts.screen {
                    let (key, verb) = if parts.korean { ("board.ko_off", "remove") } else { ("board.ko_on", "add") };
                    act(ui, key, false, &[verb, "ko"]);
                }
                // The screen is code: with or without it is another firmware to write.
                if age != Age::Newer {
                    let (key, verb) = if parts.screen { ("board.screen_off", "remove") } else { ("board.screen_on", "add") };
                    act(ui, key, false, &[verb, "screen"]);
                }
                wifi(ui, "board.wifi", false);
                if age == Age::Same {
                    act(ui, "board.rewrite", false, &["update"]);
                }
            }
            _ => {}
        }
    });
    asked
}

/// The command that puts a Wi-Fi in: `setup` empties the board and names it
/// anew, so a `named` one takes only the Wi-Fi.
const fn wifi_words(named: bool) -> &'static [&'static str] {
    if named { &["wifi"] } else { &["setup", "--via", "wifi"] }
}

/// The Wi-Fi name and password, then the board's move to it. A board that is
/// `named` keeps its name and what it prayed; a new one is set up.
fn wifi(ui: &mut Ui, cx: &Cx<'_>, named: bool) -> Option<Job> {
    let (lang, t) = (cx.lang, cx.t);
    let (ssid_id, pass_id) = (Id::unique("board-ssid"), Id::unique("board-pass"));
    let mut ssid: String = ui.data(|d| d.get_temp(ssid_id)).unwrap_or_default();
    let mut pass: String = ui.data(|d| d.get_temp(pass_id)).unwrap_or_default();
    ui.add_space(tokens::GAP + 4.0);
    widgets::note(ui, RichText::new(tr(lang, "board.wifi.about")).size(t.look.meta).color(t.dim));
    ui.add_space(tokens::GAP);
    field(ui, &t, &mut ssid, tr(lang, "board.ssid"), ui.available_width(), 1);
    ui.add_space(tokens::GAP);
    widgets::password(ui, &t, &mut pass, tr(lang, "board.password"), ui.available_width());
    ui.add_space(tokens::GAP);
    let more_id = Id::unique("board-more");
    let (mut k, mut time): (String, String) = ui.data(|d| d.get_temp(more_id)).unwrap_or_default();
    if *cx.expert {
        if !named {
            field(ui, &t, &mut k, tr(lang, "board.watch"), ui.available_width(), 1);
            ui.add_space(tokens::GAP);
        }
        field(ui, &t, &mut time, tr(lang, "board.time"), ui.available_width(), 1);
        ui.add_space(tokens::GAP);
    }
    let go = button(ui, &t, tr(lang, "board.wifi_go"), true, !ssid.trim().is_empty()).clicked();
    let mut words: Vec<&str> = wifi_words(named).to_vec();
    if *cx.expert {
        if !named && !k.trim().is_empty() {
            words.extend(["--watch", k.trim()]);
        }
        words.extend(time.split_whitespace().flat_map(|server| ["--time", server]));
    }
    let job = go.then(|| board_job(&words, vec![("N333_WIFI_SSID".into(), ssid.trim().to_string()), ("N333_WIFI_PASSWORD".into(), pass.clone())]));
    if go {
        pass.clear();
    }
    ui.data_mut(|d| {
        d.insert_temp(ssid_id, ssid);
        d.insert_temp(pass_id, pass);
        d.insert_temp(more_id, (k.clone(), time.clone()));
    });
    job
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_board_action_leaves_the_module_on() {
        let j = board_job(&["setup", "--via", "wifi"], Vec::new());
        assert_eq!(j.steps, [Step::Nano(["esp32", "setup", "--via", "wifi"].map(String::from).to_vec())]);
        assert!(j.after.is_empty());
    }

    #[test]
    fn a_new_wifi_leaves_a_named_board_its_name() {
        assert_eq!(wifi_words(true), ["wifi"]);
        assert_eq!(wifi_words(false), ["setup", "--via", "wifi"]);
    }

    #[test]
    fn only_an_older_firmware_is_offered_an_update() {
        for (build, want) in [
            ("0.333.1", Age::Newer),
            ("0.334", Age::Newer),
            ("1.0.0", Age::Newer),
            ("0.333.0", Age::Same),
            ("0.332.9", Age::Older),
            ("0.99.0", Age::Older),
            ("dev", Age::Older),
        ] {
            assert_eq!(age(build, "0.333.0"), want, "{build}");
        }
    }

    #[test]
    fn every_word_of_the_module_is_read() {
        let both = Some(Parts { screen: true, korean: true });
        for (value, board, there) in [
            ("looking", Board::Looking, false),
            ("", Board::Looking, false),
            ("none", Board::None, false),
            ("asking /dev/ttyACM0", Board::Asking, false),
            ("denied /dev/ttyACM0", Board::Denied("/dev/ttyACM0".into()), false),
            ("taken COM3", Board::Taken("COM3".into()), false),
            ("silent /dev/ttyACM0", Board::Silent, true),
            ("new /dev/ttyACM0 0.333.0 ?", Board::New("0.333.0".into(), None), true),
            ("on /dev/ttyACM0 0.333.0 333ab screen,ko", Board::On("0.333.0".into(), "333ab".into(), both), true),
            ("on /dev/ttyACM0 0.333.0 333ab -", Board::On("0.333.0".into(), "333ab".into(), Some(Parts::default())), true),
            // A module older than the window says no parts.
            ("on /dev/ttyACM0 0.333.0 333ab", Board::On("0.333.0".into(), "333ab".into(), None), true),
            ("busy screen 40", Board::Busy("screen".into(), Some(40)), true),
            ("busy setup -", Board::Busy("setup".into(), None), true),
        ] {
            let read = Board::read(value);
            assert_eq!(read, board, "{value}");
            assert_eq!(read.there(), there, "{value}");
        }
    }
}
