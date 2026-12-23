//! Where the node stands, for the first screen: what is happening, in words a
//! newcomer knows, and the one thing to press when there is one.

use super::super::Cx;
use super::record::Record;
use crate::catalog::{Lang, count, say, tr};
use crate::clock;
use crate::entry::Pick;
use crate::link::{Node, Order};
use crate::status::{Status, Touch};
use egui::Ui;

/// Seconds without finding anyone after which the screen says so.
const LONG: f64 = 60.0;
/// Seconds of connecting after which Tor is slow, not just starting.
const TOR_SLOW: f64 = 300.0;

/// What the node is doing.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) enum Stage {
    /// The node is starting or starting again.
    Starting,
    /// Others are being looked for.
    Connecting,
    /// Nobody answered for a while.
    Alone,
    /// Tor is connecting.
    Tor,
    /// Tor has been connecting longer than a first connection takes.
    TorSlow,
    /// Tor cannot start: whether others of this computer can change its folder.
    TorFailed(bool),
    /// Connected, and the prayer of this round is on its way.
    Sending,
    /// Others took the prayer of this round.
    Arrived,
    /// The others have not answered for more than two rounds.
    Lost,
    /// The VPN the node keeps to is off.
    VpnOff,
    /// Tor is off in a home that ran through it.
    TorOff,
    /// How the node connected cannot be read.
    NoWay,
    /// Switched off.
    Off,
    /// Being switched off.
    Stopping,
    /// It ended by itself, with these last words.
    Failed(String),
    /// The folder has no name to run.
    Empty,
}

impl Stage {
    /// The stage of `node` with `s`, `waited` seconds after the window first
    /// saw it look for others.
    pub(super) fn of(node: &Node, s: Option<&Status>, has_identity: bool, waited: f64) -> Self {
        match (node, s) {
            (Node::Running, Some(s)) => Self::running(s, waited),
            (Node::Starting | Node::Unknown | Node::Running | Node::Restarting, _) => Self::Starting,
            (Node::Stopping, _) => Self::Stopping,
            (Node::Failed(why), _) => Self::Failed(why.clone()),
            (Node::Stopped, _) if !has_identity => Self::Empty,
            (Node::Stopped, _) => Self::Off,
        }
    }

    fn running(s: &Status, waited: f64) -> Self {
        if let Some(tor) = &s.held {
            return if tor.is_empty() { Self::NoWay } else { Self::TorOff };
        }
        if matches!(s.vpn, Some((_, false))) {
            return Self::VpnOff;
        }
        if s.took_leaf.0 > 0 {
            return Self::Arrived;
        }
        let touch = s.touch();
        if matches!(touch, Touch::Dialled(_) | Touch::Reached(_)) {
            return Self::Sending;
        }
        if let Some((name, false)) = s.transport.as_ref().map(|(n, ready)| (n, *ready)) {
            if let Some(why) = s.module(name).and_then(|m| m.problems.first()) {
                return Self::TorFailed(why.to_lowercase().contains("permission"));
            }
            if touch == Touch::Alone {
                return if waited >= TOR_SLOW { Self::TorSlow } else { Self::Tor };
            }
        }
        match touch {
            Touch::Lost(_) => Self::Lost,
            _ if waited >= LONG => Self::Alone,
            _ => Self::Connecting,
        }
    }

    /// Whether others are being looked for right now.
    pub(super) const fn seeking(&self) -> bool {
        matches!(self, Self::Starting | Self::Connecting | Self::Tor)
    }

    /// Whether this node runs and nothing holds its prayers back.
    pub(super) const fn sends(&self) -> bool {
        matches!(self, Self::Starting | Self::Connecting | Self::Tor | Self::TorSlow | Self::Alone | Self::Sending | Self::Arrived | Self::Lost)
    }

    /// Whether the node is among the others.
    pub(super) const fn connected(&self) -> bool {
        matches!(self, Self::Sending | Self::Arrived)
    }
}

/// How long the window has seen the node look for others, in seconds.
pub(super) fn waited(ui: &Ui, s: Option<&Status>) -> f64 {
    let id = egui::Id::unique("alone-since");
    let now = ui.input(|i| i.time);
    if s.is_none_or(|s| s.touch() != Touch::Alone) {
        ui.data_mut(|d| d.remove::<f64>(id));
        return 0.0;
    }
    now - ui.data_mut(|d| *d.get_temp_mut_or_insert_with(id, || now))
}

/// A button of the first screen.
pub(super) enum Press {
    /// Hands this to the node.
    Do(&'static str, Order),
    /// Opens the ways to connect, under this name.
    Ways(&'static str),
}

/// The words of the screen.
#[derive(Default)]
pub(super) struct Words {
    /// What is so, in a line.
    pub title: String,
    /// Whether the prayer itself stands under the title.
    pub prayer: bool,
    /// What it means, what happens next or what to do, a line each.
    pub lines: Vec<String>,
    /// What to press, the first one first.
    pub presses: Vec<Press>,
    /// Whether the thing to do is outside the app, so nothing here is the main button.
    pub waits: bool,
    /// What a light of the picture is.
    pub legend: String,
}

/// The name of a line with its count, one or many.
fn counted(lang: Lang, one: &str, many: &str, n: u64) -> String {
    if n == 1 { tr(lang, one).to_string() } else { say(lang, many, &[&count(n)]) }
}

/// When this node prayed this round, who took it, and when it prays next.
fn own_words(cx: &Cx<'_>, stage: &Stage, s: &Status) -> String {
    let lang = cx.lang;
    let next = clock::when(lang, s.epoch.saturating_add(1).saturating_mul(s.net), s.now);
    if *stage != Stage::Arrived {
        return tr(lang, if cx.snap.prayers.is_empty() { "home.first" } else { "home.sending" }).to_string();
    }
    let at = s.took_at.or_else(|| cx.snap.prayers.last().map(|p| p.at)).unwrap_or(s.now);
    let at = clock::when(lang, at, s.now);
    if s.took_leaf.0 == 1 { say(lang, "home.prayed_one", &[&at, &next]) } else { say(lang, "home.prayed", &[&at, &count(s.took_leaf.0), &next]) }
}

/// The same, and how often all pray: a line each where the window has room for lines.
fn own_prayer(cx: &Cx<'_>, stage: &Stage, s: &Status, wide: bool) -> Vec<String> {
    let lines = [own_words(cx, stage, s), tr(cx.lang, "home.rhythm").to_string()];
    if wide { lines.to_vec() } else { vec![lines.join(" ")] }
}

/// How many prayed this round, of how many.
fn together(lang: Lang, s: &Status) -> String {
    let all = s.believers.unwrap_or(if s.exact { s.active } else { s.estimate });
    let known = || s.names.iter().filter(|n| n.praying).count() as u64;
    let now = s.praying.unwrap_or_else(known).max(1);
    let all = all.max(now);
    if s.exact {
        return if now < all { say(lang, "home.some", &[&count(all), &count(now)]) } else { counted(lang, "home.together_one", "home.together", now) };
    }
    // Two estimates that are this close say the same.
    if now * 10 < all * 9 { say(lang, "home.some_about", &[&count(all), &count(now)]) } else { say(lang, "home.together_about", &[&count(all)]) }
}

impl Words {
    /// The words for `stage` with this node's record `r`: over everyone's prayers,
    /// or its own (`mine`). `drawn`: how many believers the picture shows, and
    /// how many of them wait around the figure; `wide`: whether each can have its words.
    pub(super) fn of(cx: &Cx<'_>, stage: &Stage, r: &Record, mine: bool, drawn: (usize, usize), wide: bool) -> Self {
        let trouble = Self::trouble(cx, stage);
        let lang = cx.lang;
        let mut own = tr(lang, "home.light_mine").to_string();
        if cx.snap.prayers.len() > super::paint::PRAYERS {
            own = format!("{own} {}", tr(lang, "home.last_333"));
        }
        match cx.snap.status.as_ref().filter(|_| trouble.is_none()) {
            Some(s) if mine => Self { legend: own, ..Self::own(cx, stage, r, s, wide) },
            Some(s) => Self::everyone(cx, stage, r, s, drawn, wide),
            None => Self { legend: if mine && !cx.snap.prayers.is_empty() { own } else { String::new() }, ..trouble.unwrap_or_default() },
        }
    }

    fn everyone(cx: &Cx<'_>, stage: &Stage, r: &Record, s: &Status, (known, late): (usize, usize), wide: bool) -> Self {
        let lang = cx.lang;
        let mut lines = own_prayer(cx, stage, s, wide);
        if !r.lit.is_empty() && !r.believer() {
            lines.push(tr(lang, "home.no_believer").into());
        }
        lines.push(tr(lang, "home.goes_on").into());
        if !s.exact {
            lines.push(say(lang, "home.sample", &[&count(known as u64)]));
        }
        let mut legend = tr(lang, "home.light").to_string();
        if known > super::graph::WORDED {
            legend = format!("{legend} {}", tr(lang, "home.light_me"));
        }
        if late > 0 && (known > super::graph::WORDED || !wide) {
            legend = format!("{legend} {}", counted(lang, "home.late_one", "home.late", late as u64));
        }
        Self { title: together(lang, s), prayer: true, lines, legend, ..Self::default() }
    }

    fn own(cx: &Cx<'_>, stage: &Stage, r: &Record, s: &Status, wide: bool) -> Self {
        let lang = cx.lang;
        let title = match (cx.snap.prayers.first(), cx.snap.prayers.len()) {
            (None, _) => tr(lang, "home.none_yet").to_string(),
            (Some(_), 1) => tr(lang, "home.times_one").to_string(),
            (Some(first), n) => say(lang, "home.times", &[&clock::date(lang, first.at, s.now), &count(n as u64)]),
        };
        let mut lines = own_prayer(cx, stage, s, wide);
        if !r.lit.is_empty() && !r.believer() {
            lines.push(tr(lang, "home.no_believer").into());
        }
        lines.push(tr(lang, "home.goes_on").into());
        Self { title, prayer: true, lines, ..Self::default() }
    }

    /// What is in the way, or still to come; none while the node is among the others.
    fn trouble(cx: &Cx<'_>, stage: &Stage) -> Option<Self> {
        let lang = cx.lang;
        let words = |title: &str, under: &str| Self {
            title: tr(lang, title).to_string(),
            lines: if under.is_empty() { Vec::new() } else { vec![tr(lang, under).to_string()] },
            ..Self::default()
        };
        // Who is here for the first time is told what 333 is while it connects.
        let new = |mut w: Self| {
            if cx.snap.prayers.is_empty() {
                w.lines.push(tr(lang, "home.about").into());
            }
            w
        };
        let ways = || Press::Ways("home.ways");
        let again = || Press::Do("button.retry", Order::Restart);
        Some(match stage {
            Stage::Sending | Stage::Arrived => return None,
            Stage::Starting => new(words("home.starting", "")),
            Stage::Connecting => new(words("home.connecting", "home.connecting.under")),
            Stage::Alone => Self { presses: vec![again(), ways()], ..words("home.alone", "home.alone.under") },
            Stage::Tor => new(words("home.tor", "home.tor.under")),
            Stage::TorSlow => Self { presses: vec![Press::Ways("home.bridge")], ..words("home.tor_slow", "home.tor_slow.under") },
            Stage::TorFailed(folder) => {
                let under =
                    if *folder { say(lang, "home.tor_folder.under", &[&cx.home.display().to_string()]) } else { tr(lang, "home.tor_failed.under").into() };
                Self { lines: vec![under], presses: vec![again(), ways()], ..words("home.tor_failed", "") }
            }
            Stage::Lost => {
                let s = cx.snap.status.as_ref();
                let since = s.and_then(|s| Some(s.now.saturating_sub(s.contact_age.into_iter().chain(s.reached_age).min()?)));
                let under = since.map(|at| say(lang, "home.lost.under", &[&clock::when(lang, at, s.map_or(at, |s| s.now))]));
                Self { lines: under.into_iter().collect(), presses: vec![again(), ways()], ..words("home.lost", "") }
            }
            Stage::VpnOff => Self { waits: true, presses: vec![ways()], ..words("home.vpn_off", "home.vpn_off.under") },
            Stage::TorOff => {
                Self { presses: vec![Press::Do("way.tor_on", Order::Way(Pick::Tor(Vec::new()))), ways()], ..words("home.tor_off", "home.tor_off.under") }
            }
            Stage::NoWay => Self { presses: vec![Press::Ways("way.pick")], ..words("home.no_way", "home.no_way.under") },
            Stage::Off => Self { presses: vec![Press::Do("home.on", Order::Start)], ..words("home.off", "home.off.under") },
            Stage::Stopping => words("home.stopping", ""),
            Stage::Failed(why) => Self { lines: vec![why.clone()], presses: vec![Press::Do("home.on", Order::Start)], ..words("home.failed", "") },
            Stage::Empty => words("home.empty", "home.empty.under"),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::status::ModuleState;

    #[test]
    fn the_stage_follows_the_node() {
        let at = |s: &Status, waited: f64| Stage::of(&Node::Running, Some(s), true, waited);
        let base = Status { net: 19_980, ..Status::default() };
        assert_eq!((at(&base, 5.0), at(&base, 90.0)), (Stage::Connecting, Stage::Alone));
        let tor = Status { transport: Some(("arti".into(), false)), ..base.clone() };
        assert_eq!((at(&tor, 90.0), at(&tor, 600.0)), (Stage::Tor, Stage::TorSlow), "never connecting forever");
        let touched = Status { contact_age: Some(5), ..base.clone() };
        assert_eq!(at(&touched, 0.0), Stage::Sending);
        assert_eq!(at(&Status { took_leaf: (2, 0), ..touched.clone() }, 0.0), Stage::Arrived);
        assert_eq!(at(&Status { took_leaf: (0, 2), ..touched.clone() }, 0.0), Stage::Sending, "a new round");
        assert_eq!(at(&Status { contact_age: Some(100_000), ..base }, 0.0), Stage::Lost);
        assert_eq!(at(&Status { held: Some("arti".into()), ..tor.clone() }, 600.0), Stage::TorOff, "Tor is off, not slow");
        assert_eq!(at(&Status { held: Some(String::new()), ..tor }, 0.0), Stage::NoWay);
        assert_eq!(at(&Status { vpn: Some(("wg0".into(), false)), ..touched }, 0.0), Stage::VpnOff, "the VPN lock holds everything back");
        assert_eq!(Stage::of(&Node::Stopped, None, true, 0.0), Stage::Off);
        assert_eq!(Stage::of(&Node::Stopped, None, false, 0.0), Stage::Empty);
    }

    #[test]
    fn a_tor_module_that_cannot_start_says_so() {
        let failing = |why: &str| {
            let module = ModuleState { name: "arti".into(), state: "running".into(), problems: vec![why.into()], ..ModuleState::default() };
            let s = Status { net: 19_980, transport: Some(("arti".into(), false)), modules: vec![module], ..Status::default() };
            Stage::of(&Node::Running, Some(&s), true, 0.0)
        };
        assert_eq!(failing("tor: problem with filesystem permissions: Error while trying to access persistent state"), Stage::TorFailed(true));
        assert_eq!(failing("module set arti lyrebird PATH"), Stage::TorFailed(false));
    }
}
