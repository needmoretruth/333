//! What the board's OLED shows (the layout and the way of drawing follow
//! OfflineCoin's `views.rs`). In English; a language pack ([`crate::lang`]), when
//! the board holds one, gives the words of another language.
//!
//! Two views. [`View::Glance`] is what a keeper wants from across the room:
//! whether the node is in touch, its believers (identities present in two
//! thirds of the last 333 epochs, `n333_rules::standing`), how many are praying
//! now (leaves counted this epoch), and the time to the next epoch with a bar
//! for it; before the node runs, what to run on the computer. [`View::Detail`]
//! is for checking the node: its identity, epoch, identities watched,
//! neighbours, memory, time up and build. The words match 333 Standard's.

use crate::lang::{Pack, fill};
use crate::panel::{Font, Picture, ROOM};
use alloc::format;
use alloc::string::String;
use serde::{Deserialize, Serialize};

/// Which view.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum View {
    /// The numbers a keeper looks for.
    #[default]
    Glance,
    /// The node's details.
    Detail,
}

impl View {
    /// The other view (a press of the board's button).
    #[must_use]
    pub const fn next(self) -> Self {
        match self {
            View::Glance => View::Detail,
            View::Detail => View::Glance,
        }
    }
}

/// Which language the screen uses.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum Language {
    /// English, the board's own.
    #[default]
    English,
    /// The language pack's, when the board holds one (English when not).
    Pack,
}

impl Language {
    /// The other language (a long press of the board's button, with a pack).
    #[must_use]
    pub const fn next(self) -> Self {
        match self {
            Language::English => Language::Pack,
            Language::Pack => Language::English,
        }
    }
}

/// How far the board is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Phase {
    /// It has no network or identity yet: `333-nano esp32 setup` gives them.
    Setup,
    /// It has them and waits for the computer's clock.
    Waiting,
    /// The node runs.
    Running,
}

/// What the views show.
#[derive(Clone, Debug)]
pub struct Info<'a> {
    /// Milliseconds since the board started.
    pub now_ms: u64,
    /// How far the board is.
    pub phase: Phase,
    /// Neighbours in touch now.
    pub neighbours: usize,
    /// Identities in standing.
    pub believers: usize,
    /// Identities counted present this epoch so far.
    pub praying: usize,
    /// Identities watched, and the most it watches.
    pub watched: (usize, usize),
    /// The current epoch.
    pub epoch: u64,
    /// Seconds into the epoch, and its length.
    pub into_epoch: (u64, u64),
    /// The identity, as text.
    pub identity: &'a str,
    /// The firmware's build.
    pub build: &'a str,
    /// Free bytes of internal memory and of PSRAM.
    pub free: (usize, usize),
}

/// The words: the pack's when there is one, else English.
#[derive(Clone, Copy)]
struct Words<'a>(Option<&'a Pack>);

impl<'a> Words<'a> {
    /// The pack's text of `key`, or `english`.
    fn say(self, key: &str, english: &'a str) -> &'a str {
        self.0.and_then(|p| p.word(key)).unwrap_or(english)
    }

    /// The pack's template of `key` filled with `args`, or `english`.
    fn form(self, key: &str, english: String, args: &[&str]) -> String {
        self.0.and_then(|p| p.word(key)).map_or(english, |t| fill(t, args))
    }
}

/// Draws `view` of `info`, in the words of `pack` if one is given.
pub fn draw(picture: &mut Picture, info: &Info, view: View, pack: Option<&Pack>) {
    picture.clear();
    picture.shift_for(info.now_ms);
    match view {
        View::Glance => glance(picture, info, Words(pack)),
        View::Detail => detail(picture, info, Words(pack)),
    }
}

/// The state word of the top line.
fn state<'a>(info: &Info, w: Words<'a>) -> &'a str {
    match (info.phase, info.neighbours) {
        (Phase::Setup, _) => w.say("state.setup", "Setup needed"),
        (Phase::Waiting, _) => w.say("state.waiting", "Waiting for PC"),
        (Phase::Running, 0) => w.say("state.searching", "Searching"),
        (Phase::Running, _) => w.say("state.connected", "Connected"),
    }
}

/// `4:12` under an hour, `5h33m` above.
fn left(seconds: u64, w: Words) -> String {
    let (h, m, s) = (seconds / 3600, seconds / 60 % 60, seconds % 60);
    match h {
        0 => format!("{m}:{s:02}"),
        _ => w.form("time.h", format!("{h}h{m:02}m"), &[&format!("{h}"), &format!("{m}")]),
    }
}

fn glance(p: &mut Picture, info: &Info, w: Words) {
    const LABELS: i32 = 12;
    const NUMBERS: i32 = 24;
    const RIGHT: i32 = 66;
    p.text_before(0, 0, state(info, w), Font::Regular, ROOM);
    let hint = match info.phase {
        Phase::Running => None,
        Phase::Setup => Some("333-nano esp32 setup"),
        Phase::Waiting => Some("333-nano esp32 bridge"),
    };
    if let Some(command) = hint {
        p.text(0, 20, w.say("hint", "On the computer:"), Font::Regular);
        p.text(0, 34, command, Font::Regular);
        return;
    }
    p.text(0, LABELS, w.say("believers", "Believers"), Font::Regular);
    p.text(RIGHT, LABELS, w.say("praying", "Praying"), Font::Regular);
    p.text_before(0, NUMBERS, &format!("{}", info.believers), Font::Big, RIGHT - 4);
    p.text_before(RIGHT, NUMBERS, &format!("{}", info.praying), Font::Big, ROOM);
    let (into, net) = info.into_epoch;
    let time = left(net.saturating_sub(into), w);
    p.text_before(0, 46, &w.form("next", format!("Next round in {time}"), &[&time]), Font::Regular, ROOM);
    p.bar(58, 4, into, net);
}

/// Bytes as `210k` or `7.9M`.
fn bytes(n: usize) -> String {
    match n {
        0..1_000_000 => format!("{}k", n / 1000),
        _ => format!("{}.{}M", n / 1_000_000, n / 100_000 % 10),
    }
}

fn detail(p: &mut Picture, info: &Info, w: Words) {
    let (watched, most) = (format!("{}", info.watched.0), format!("{}", info.watched.1));
    let (ram, psram) = (bytes(info.free.0), bytes(info.free.1));
    let id = if info.identity.is_empty() { "-" } else { info.identity };
    let epoch = if info.phase == Phase::Running { format!("{}", info.epoch) } else { String::from("-") };
    let (minutes, neighbours) = (info.now_ms / 60_000, format!("{}", info.neighbours));
    let (h, m) = (format!("{}", minutes / 60), format!("{}", minutes % 60));
    let watching = w.form("watching", format!("Watching {watched} of {most}"), &[&watched, &most]);
    let neighbours = w.form("neighbours", format!("Neighbours {neighbours}"), &[&neighbours]);
    let lines = [
        w.form("id", format!("Name {id}"), &[id]),
        w.form("epoch", format!("Round {epoch}"), &[&epoch]),
        watching,
        neighbours,
        w.form("memory", format!("RAM {ram} PSRAM {psram}"), &[&ram, &psram]),
        w.form("up", format!("Up {h}h{:02}m", minutes % 60), &[&h, &m]),
        w.form("build", format!("Build {}", info.build), &[info.build]),
    ];
    // English fits seven lines of the small font. A pack's letters are 13 rows
    // tall, so it gets six of the regular one and leaves out the build, which
    // `333-nano esp32 status` shows (two on one line cut the second off).
    let (font, step, top, count) = if w.0.is_some() { (Font::Regular, 10, 2, 6) } else { (Font::Small, 9, 0, 7) };
    for (y, line) in (0..).map(|i| top + i * step).zip(lines.iter().take(count)) {
        p.text_before(0, y, line, font, ROOM);
    }
}
