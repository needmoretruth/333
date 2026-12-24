//! What the board's OLED shows (the way of drawing follows OfflineCoin's
//! `views.rs`). In English; a language pack ([`crate::lang`]), when the board
//! holds one, gives the words of another language.
//!
//! Two views. [`View::Glance`] is what a keeper wants from across the room:
//! 333's three candles, alight while the node is in touch and burning down with
//! the round, the believers (identities present in two thirds of the last 333
//! epochs, `n333_rules::standing`), and one line that says how it goes or what
//! to do next. [`View::Detail`] is for checking the node: its name with the
//! 3s it starts with, the round, the connections and the board, a page
//! at a time, turning by themselves. The words match 333 Standard's.

use crate::candles::{self, Flames};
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
    /// It has no network or identity yet: the computer's setup gives them.
    Setup,
    /// It has them and waits for the time.
    Waiting,
    /// The node runs.
    Running,
    /// The computer is about to write its firmware: the last picture drawn
    /// stays on the panel until the new firmware starts.
    Writing,
}

/// The computer at the other end of the cable.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Pc {
    /// None: the cable is out, or goes to a charger.
    Away,
    /// One is there, and no 333 on it speaks to the board.
    Plugged,
    /// Its 333 speaks to the board.
    Talking,
}

/// What the views show.
#[derive(Clone, Debug)]
pub struct Info<'a> {
    /// Milliseconds since the board started.
    pub now_ms: u64,
    /// How far the board is.
    pub phase: Phase,
    /// The computer on the cable.
    pub pc: Pc,
    /// Whether the board's connections go over Wi-Fi, and whether it is joined;
    /// `None` when they go over the cable.
    pub wifi: Option<bool>,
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
    /// The hex digits `3` the name starts with.
    pub threes: u8,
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

/// How long each line under the number stays, and each page of the detail.
const LINE_MS: u64 = 4_000;
const PAGE_MS: u64 = 5_000;
/// How long a new round is told, in seconds.
const FRESH: u64 = 4;

/// Draws `view` of `info`, in the words of `pack` if one is given.
pub fn draw(picture: &mut Picture, info: &Info, view: View, pack: Option<&Pack>) {
    picture.clear();
    picture.shift_for(info.now_ms);
    match view {
        View::Detail if info.phase != Phase::Writing => detail(picture, info, Words(pack)),
        _ => glance(picture, info, Words(pack)),
    }
}

/// What the board waits for, if it waits: said until it is over.
fn waits<'a>(info: &Info, w: Words<'a>) -> Option<&'a str> {
    let pc = |talking: &'a str| match info.pc {
        Pc::Away => w.say("pc.away", "Plug into a PC"),
        Pc::Plugged => w.say("pc.plugged", "Open 333 on PC"),
        Pc::Talking => talking,
    };
    Some(match (info.phase, info.wifi) {
        (Phase::Writing, _) => w.say("writing", "Keep plugged in"),
        (Phase::Setup, _) => pc(w.say("setup", "Set up on the PC")),
        (Phase::Waiting, Some(false)) => w.say("wifi.joining", "Joining Wi-Fi"),
        (Phase::Waiting, Some(true)) => w.say("time", "Getting the time"),
        (Phase::Waiting, None) => pc(w.say("starting", "Starting")),
        (Phase::Running, Some(false)) => w.say("wifi.down", "Wi-Fi is down"),
        (Phase::Running, None) if info.pc == Pc::Away => w.say("pc.out", "PC unplugged"),
        (Phase::Running, None) if info.pc == Pc::Plugged => pc(""),
        (Phase::Running, _) if info.neighbours == 0 => w.say("searching", "Finding nodes"),
        (Phase::Running, _) => return None,
    })
}

/// `4:12` under an hour, `5h33m` above.
fn left(info: &Info, w: Words) -> String {
    let seconds = info.into_epoch.1.saturating_sub(info.into_epoch.0);
    let (h, m, s) = (seconds / 3600, seconds / 60 % 60, seconds % 60);
    match h {
        0 => format!("{m}:{s:02}"),
        _ => w.form("time.h", format!("{h}h{m:02}m"), &[&format!("{h}"), &format!("{m}")]),
    }
}

fn next_in(info: &Info, w: Words) -> String {
    let time = left(info, w);
    w.form("next", format!("Next in {time}"), &[&time])
}

fn praying(info: &Info, w: Words) -> String {
    let n = format!("{}", info.praying);
    w.form("praying", format!("{n} praying now"), &[&n])
}

fn neighbours(info: &Info, w: Words) -> String {
    let n = format!("{}", info.neighbours);
    w.form("neighbours", format!("{n} neighbour{}", if info.neighbours == 1 { "" } else { "s" }), &[&n])
}

fn glance(p: &mut Picture, info: &Info, w: Words) {
    const RIGHT: i32 = 46;
    let (into, net) = info.into_epoch;
    let running = info.phase == Phase::Running;
    let waits = waits(info, w);
    let flames = match (info.phase, waits) {
        (Phase::Setup, _) => Flames::Out,
        (Phase::Running, None) => Flames::Lit,
        (Phase::Running, Some(_)) if info.wifi.is_none() && info.pc != Pc::Talking => Flames::Out,
        _ => Flames::Catching,
    };
    candles::draw(p, info.now_ms, flames, if running { (into, net) } else { (0, 1) });
    if running {
        p.number(RIGHT, 3, &format!("{}", info.believers));
        p.text(RIGHT, 31, w.say("believers", "believers"), Font::Regular);
    } else {
        p.number(RIGHT, 3, "333");
        let under = if info.phase == Phase::Writing { w.say("updating", "updating") } else { "nano zero" };
        p.text(RIGHT, 31, under, Font::Regular);
    }
    let line = match waits {
        Some(text) => String::from(text),
        None if into < FRESH => String::from(w.say("round.new", "A new round")),
        None => match info.now_ms / LINE_MS % 3 {
            0 => praying(info, w),
            1 => next_in(info, w),
            _ => neighbours(info, w),
        },
    };
    p.text_before(0, if running { 46 } else { 48 }, &line, Font::Reading, ROOM);
    if running {
        p.rule(61, into, net);
    }
}

/// Bytes as `210k` or `7.9M`.
fn bytes(n: usize) -> String {
    match n {
        0..1_000_000 => format!("{}k", n / 1000),
        _ => format!("{}.{}M", n / 1_000_000, n / 100_000 % 10),
    }
}

fn detail(p: &mut Picture, info: &Info, w: Words) {
    const PAGES: u64 = 4;
    let page = info.now_ms / PAGE_MS % PAGES;
    let title = match page {
        0 => String::from(w.say("page.name", "My name")),
        1 if info.phase == Phase::Running => w.form("page.round", format!("Round {}", info.epoch), &[&format!("{}", info.epoch)]),
        1 => String::from(w.say("page.rounds", "Round")),
        2 => String::from(w.say("page.links", "Connection")),
        _ => String::from(w.say("page.board", "This board")),
    };
    p.text_before(0, 2, &title, Font::Regular, ROOM - 28);
    p.dots(5, page, PAGES);
    p.rule(13, 0, 1);
    let lines = match page {
        0 => return name(p, info, w),
        1 => {
            let (watched, most) = (format!("{}", info.watched.0), format!("{}", info.watched.1));
            [praying(info, w), w.form("watching", format!("Watching {watched}/{most}"), &[&watched, &most]), next_in(info, w)]
        }
        2 => [
            String::from(match info.wifi {
                None => w.say("by.cable", "Over the cable"),
                Some(true) => w.say("by.wifi", "Over Wi-Fi"),
                Some(false) => w.say("wifi.down", "Wi-Fi is down"),
            }),
            neighbours(info, w),
            String::from(match info.pc {
                Pc::Away => w.say("pc.out", "PC unplugged"),
                Pc::Plugged => w.say("pc.idle", "PC: 333 is off"),
                Pc::Talking => w.say("pc.on", "PC connected"),
            }),
        ],
        _ => {
            let (ram, psram) = (bytes(info.free.0), bytes(info.free.1));
            let minutes = info.now_ms / 60_000;
            let (h, m) = (format!("{}", minutes / 60), format!("{}", minutes % 60));
            [
                w.form("up", format!("On for {h}h{:02}m", minutes % 60), &[&h, &m]),
                w.form("memory", format!("Free {ram} {psram}"), &[&ram, &psram]),
                w.form("build", format!("Build {}", info.build), &[info.build]),
            ]
        }
    };
    for (y, line) in (18..).step_by(15).zip(lines.iter()) {
        p.text_before(0, y, line, Font::Reading, ROOM);
    }
}

/// The whole name: the 3s it starts with big, the rest under them.
fn name(p: &mut Picture, info: &Info, w: Words) {
    if info.identity.is_empty() {
        p.text_before(0, 24, w.say("name.none", "Not set up yet"), Font::Reading, ROOM);
        return;
    }
    let (threes, mut rest) = info.identity.split_at_checked(usize::from(info.threes.min(12))).unwrap_or(("", info.identity));
    p.text(0, 16, threes, Font::Big);
    for y in [38, 46, 54] {
        let (line, more) = rest.split_at_checked(25).unwrap_or((rest, ""));
        p.text(0, y, line, Font::Small);
        rest = more;
    }
}
