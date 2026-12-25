//! Where the node stands, for the first screen: what is happening, in words a
//! newcomer knows, and the one thing to press when there is one.

use super::super::Cx;
use super::record::Record;
use crate::catalog::{Lang, count, fill, say, tr};
use crate::clock;
use crate::entry::Pick;
use crate::link::{Node, Order};
use crate::status::{Round, Status, Touch};
use egui::Ui;

/// Seconds without finding anyone after which the screen says so.
const LONG: f64 = 60.0;
/// The same through Tor, where the way to each of them takes a while to make.
const LONG_TOR: f64 = 240.0;
/// Seconds of connecting after which Tor is slow, not just starting.
const TOR_SLOW: f64 = 300.0;

/// What the node is doing.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(in crate::screen) enum Stage {
    /// The node is starting or starting again.
    Starting,
    /// Others are being looked for.
    Connecting,
    /// Tor is there, and others are being looked for through it.
    TorFinding,
    /// Nobody answered for a while.
    Alone,
    /// Tor is connecting.
    Tor,
    /// Tor connected before and does not now: nothing leaves until it is back.
    TorAgain,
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
    /// The node's way is gone and its kill switch is off: soon it goes without.
    Soon,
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
        match s.round {
            Some(Round::Soon) => return Self::Soon,
            // It goes another way meanwhile: what holds its own way back stops nothing.
            Some(Round::Direct | Round::Vpn) => return Self::among(s, waited),
            None => {}
        }
        if let Some(tor) = &s.held {
            return if tor.is_empty() { Self::NoWay } else { Self::TorOff };
        }
        if matches!(s.vpn, Some((_, false))) {
            return Self::VpnOff;
        }
        // Whoever answered a moment ago: nothing leaves while Tor is not there.
        if let Some((name, false)) = s.transport.as_ref().map(|(n, ready)| (n, *ready)) {
            if let Some(why) = s.module(name).and_then(|m| m.problems.first()) {
                return Self::TorFailed(why.to_lowercase().contains("permission"));
            }
            return match s.touch() {
                _ if waited >= TOR_SLOW => Self::TorSlow,
                Touch::Alone => Self::Tor,
                _ => Self::TorAgain,
            };
        }
        Self::among(s, waited)
    }

    /// The stage of a node that nothing holds back.
    fn among(s: &Status, waited: f64) -> Self {
        if s.took_leaf.0 > 0 {
            return Self::Arrived;
        }
        match s.touch() {
            Touch::Dialled(_) | Touch::Reached(_) if unanswered(s) => Self::Lost,
            Touch::Dialled(_) | Touch::Reached(_) => Self::Sending,
            Touch::Lost(_) => Self::Lost,
            _ if matches!(s.transport, Some((_, true))) && s.round.is_none() => {
                if waited >= LONG_TOR {
                    Self::Alone
                } else {
                    Self::TorFinding
                }
            }
            _ if waited >= LONG => Self::Alone,
            _ => Self::Connecting,
        }
    }

    /// Whether others are being looked for right now.
    pub(in crate::screen) const fn seeking(&self) -> bool {
        matches!(self, Self::Starting | Self::Connecting | Self::Tor | Self::TorFinding | Self::TorAgain | Self::Soon)
    }

    /// Whether this node runs and nothing holds its prayers back.
    pub(in crate::screen) const fn sends(&self) -> bool {
        self.seeking() || matches!(self, Self::TorSlow | Self::Alone | Self::Sending | Self::Arrived | Self::Lost)
    }

    /// Whether a light warns of it: red when something is to be done, yellow
    /// while it mends itself.
    pub(in crate::screen) const fn alarm(&self) -> Option<bool> {
        match self {
            Self::TorAgain | Self::Soon => Some(false),
            Self::Lost | Self::VpnOff | Self::TorOff | Self::TorFailed(_) | Self::NoWay | Self::Failed(_) => Some(true),
            _ => None,
        }
    }

    /// Whether the node is among the others.
    pub(in crate::screen) const fn connected(&self) -> bool {
        matches!(self, Self::Sending | Self::Arrived)
    }
}

/// Seconds into a round after which a node nobody answered in it is not among the others.
const LATE: u64 = 180;

/// Whether this round runs for a while and nobody has answered since it began.
fn unanswered(s: &Status) -> bool {
    let into = s.now.saturating_sub(s.epoch.saturating_mul(s.net));
    let last = s.contact_age.into_iter().chain(s.reached_age).min();
    into > LATE.min(s.net / 2) && last.is_some_and(|age| age > into)
}

/// How long the window has seen the node look for others, or for Tor, in seconds.
pub(super) fn waited(ui: &Ui, s: Option<&Status>) -> f64 {
    let id = egui::Id::unique("alone-since");
    let now = ui.input(|i| i.time);
    let tor = s.is_some_and(|s| s.transport.as_ref().is_some_and(|(_, ready)| !ready));
    if !tor && s.is_none_or(|s| s.touch() != Touch::Alone) {
        ui.data_mut(|d| d.remove::<(bool, f64)>(id));
        return 0.0;
    }
    // Once Tor is there the look for others starts from its beginning.
    let (_, since) = ui.data_mut(|d| {
        let kept = d.get_temp_mut_or_insert_with(id, || (tor, now));
        if kept.0 != tor {
            *kept = (tor, now);
        }
        *kept
    });
    now - since
}

/// A button of the first screen.
pub(super) enum Press {
    /// Hands this to the node.
    Do(&'static str, Order),
    /// Opens the ways to connect, under this name.
    Ways(&'static str),
    /// Opens this page.
    Page(&'static str, crate::screen::pages::Page),
}

/// The words of the screen.
#[derive(Default)]
pub(super) struct Words {
    /// The way the node goes while its own is gone, and why: said before all else.
    pub notice: Option<(String, String)>,
    /// The light before the title of a node that is not connected: red when
    /// something is to be done, yellow while it mends itself.
    pub alarm: Option<bool>,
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
    /// Whether the node runs, so its places are not all dark.
    pub runs: bool,
}

/// The name of a line with its count, one or many.
fn counted(lang: Lang, one: &str, many: &str, n: u64) -> String {
    if n == 1 { tr(lang, one).to_string() } else { say(lang, many, &[&count(lang, n)]) }
}

/// The way a node goes while its own is gone and its kill switch is off.
const fn meanwhile(s: &Status) -> Option<&'static str> {
    match s.round {
        Some(Round::Direct) => Some("node.direct"),
        Some(Round::Vpn) => Some("way.now.vpn"),
        Some(Round::Soon) | None => None,
    }
}

/// What that means for its user, and what ends it.
fn round_next(s: &Status) -> &'static str {
    match (s.round, s.transport.is_some()) {
        (Some(Round::Direct), true) if s.held.is_some() => "next.round.held",
        (Some(Round::Direct), true) => "next.round.tor",
        (Some(Round::Direct), false) => "next.round.vpn",
        (Some(Round::Vpn), _) => "next.round.by_vpn",
        (_, true) => "next.soon.tor",
        (_, false) => "next.soon.vpn",
    }
}

/// What brings the node's own way back, and whether that is outside the app.
fn way_back(s: &Status) -> (Vec<Press>, bool) {
    let ways = Press::Ways("home.ways");
    match (&s.held, &s.transport) {
        (Some(tor), _) if !tor.is_empty() => (vec![Press::Do("way.tor_on", Order::Way(Pick::Tor(Vec::new()))), ways], false),
        (_, Some((name, _))) if s.module(name).is_some_and(|m| !m.problems.is_empty()) => (vec![Press::Do("button.retry", Order::Restart), ways], false),
        _ => (vec![ways], true),
    }
}

/// When another believer last answered.
pub(in crate::screen) fn last_touch(cx: &Cx<'_>) -> Option<String> {
    let s = cx.snap.status.as_ref()?;
    let age = s.contact_age.into_iter().chain(s.reached_age).min()?;
    Some(say(cx.lang, "home.last_touch", &[&clock::when(cx.lang, s.now.saturating_sub(age), s.now)]))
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
    if s.took_leaf.0 == 1 { say(lang, "home.prayed_one", &[&at, &next]) } else { say(lang, "home.prayed", &[&at, &count(lang, s.took_leaf.0), &next]) }
}

/// Whether the look says what happens now and leaves the rest to the answers
/// under "What is 333?".
const fn brief(cx: &Cx<'_>) -> bool {
    cx.t.look.brief
}

/// The same, and how often all pray: a line each where the window has room for lines.
fn own_prayer(cx: &Cx<'_>, stage: &Stage, s: &Status, wide: bool) -> Vec<String> {
    if brief(cx) {
        return vec![own_words(cx, stage, s)];
    }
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
        return if now < all {
            say(lang, "home.some", &[&count(lang, all), &count(lang, now)])
        } else {
            counted(lang, "home.together_one", "home.together", now)
        };
    }
    // Two estimates that are this close say the same.
    if now * 10 < all * 9 {
        say(lang, "home.some_about", &[&count(lang, all), &count(lang, now)])
    } else {
        say(lang, "home.together_about", &[&count(lang, all)])
    }
}

impl Words {
    /// The words for `stage` with this node's record `r`: over everyone's prayers,
    /// or its own (`mine`). `drawn`: how many believers the picture shows, and
    /// how many of them wait around the figure; `wide`: whether each can have its words.
    pub(super) fn of(cx: &Cx<'_>, stage: &Stage, r: &Record, mine: bool, drawn: (usize, usize), wide: bool) -> Self {
        let trouble = Self::trouble(cx, stage);
        let lang = cx.lang;
        let mut own = cx.t.look.says(lang, "light-mine").to_string();
        if cx.snap.prayers.len() > super::paint::PRAYERS {
            own = format!("{own} {}", tr(lang, "home.last_333"));
        }
        let mut words = match cx.snap.status.as_ref().filter(|_| trouble.is_none()) {
            Some(s) if mine => Self { legend: own, ..Self::own(cx, stage, r, s, wide) },
            Some(s) => Self::everyone(cx, stage, r, s, drawn, wide),
            None => Self { legend: if mine && !cx.snap.prayers.is_empty() { own } else { String::new() }, ..trouble.unwrap_or_default() },
        };
        if let Some((s, name)) = cx.snap.status.as_ref().filter(|_| stage.sends()).and_then(|s| Some((s, meanwhile(s)?))) {
            words.notice = Some((tr(lang, name).into(), tr(lang, round_next(s)).into()));
            if words.presses.is_empty() {
                (words.presses, words.waits) = way_back(s);
            }
        }
        words.alarm = stage.alarm();
        words.runs = !matches!(stage, Stage::Off | Stage::Stopping | Stage::Failed(_) | Stage::Empty);
        words
    }

    fn everyone(cx: &Cx<'_>, stage: &Stage, r: &Record, s: &Status, (known, late): (usize, usize), wide: bool) -> Self {
        let lang = cx.lang;
        let mut lines = own_prayer(cx, stage, s, wide);
        if !r.lit.is_empty() && !r.believer() {
            lines.push(tr(lang, "home.no_believer").into());
        }
        // Below what is said of another way out, the answers under "What is 333?" are enough.
        if meanwhile(s).is_none() && !brief(cx) {
            lines.push(tr(lang, "home.goes_on").into());
        }
        let mut legend = cx.t.look.says(lang, "light").to_string();
        if known > 0 && !s.exact && brief(cx) {
            legend = format!("{legend} {}", fill(lang, cx.t.look.says(lang, "sample"), &[&count(lang, known as u64)]));
        } else if known > 0 && !s.exact {
            lines.push(say(lang, "home.sample", &[&count(lang, known as u64)]));
        }
        if known > super::graph::WORDED && !brief(cx) {
            legend = format!("{legend} {}", tr(lang, "home.light_me"));
        }
        if late > 0 && (known > super::graph::WORDED || !wide) {
            legend = format!("{legend} {}", fill(lang, cx.t.look.says(lang, if late == 1 { "late-one" } else { "late" }), &[&count(lang, late as u64)]));
        }
        let path = cx.t.look.says(lang, "path");
        if !path.is_empty() && wide && s.names.iter().any(|n| n.took) {
            legend = format!("{legend} {path}");
        }
        Self { title: together(lang, s), prayer: true, lines, legend, ..Self::default() }
    }

    fn own(cx: &Cx<'_>, stage: &Stage, r: &Record, s: &Status, wide: bool) -> Self {
        let lang = cx.lang;
        let title = match (cx.snap.prayers.first(), cx.snap.prayers.len()) {
            (None, _) => tr(lang, "home.none_yet").to_string(),
            (Some(_), 1) => tr(lang, "home.times_one").to_string(),
            (Some(first), n) => say(lang, "home.times", &[&clock::date(lang, first.at, s.now), &count(lang, n as u64)]),
        };
        let mut lines = own_prayer(cx, stage, s, wide);
        if !r.lit.is_empty() && !r.believer() {
            lines.push(tr(lang, "home.no_believer").into());
        }
        // Below what is said of another way out, the answers under "What is 333?" are enough.
        if meanwhile(s).is_none() && !brief(cx) {
            lines.push(tr(lang, "home.goes_on").into());
        }
        Self { title, prayer: true, lines, ..Self::default() }
    }

    /// The node's own way broke off a moment ago: what happens until it is back.
    fn broken_off(cx: &Cx<'_>, stage: &Stage) -> Option<Self> {
        let (lang, s) = (cx.lang, cx.snap.status.as_ref()?);
        let title = match s.transport {
            Some(_) if s.held.is_some() => "home.soon.tor_off",
            Some(_) => "home.tor_again",
            None => "home.soon.vpn",
        };
        let soon = *stage == Stage::Soon;
        let mut lines = vec![tr(lang, if soon { round_next(s) } else { "home.tor_again.under" }).to_string()];
        lines.extend(last_touch(cx));
        let (presses, waits) = if soon { way_back(s) } else { (Vec::new(), false) };
        Some(Self { title: tr(lang, title).into(), lines, presses, waits, ..Self::default() })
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
            Stage::TorFinding => new(words("home.tor", "home.tor_finding.under")),
            Stage::TorAgain | Stage::Soon => return Self::broken_off(cx, stage),
            Stage::TorSlow => Self { presses: vec![Press::Ways("home.bridge")], ..words("home.tor_slow", "home.tor_slow.under") },
            Stage::TorFailed(folder) => Self { lines: vec![tor_failed(cx, *folder)], presses: vec![again(), ways()], ..words("home.tor_failed", "") },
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

/// What stands in the way: its name, what to know of it, and the press that mends it.
pub(in crate::screen) type Stood = (String, String, Option<(&'static str, Order)>);

/// What is in the way of the node at `stage`, for a page that is not the first screen.
/// None while it is among the others.
pub(in crate::screen) fn stood(cx: &Cx<'_>, stage: &Stage) -> Option<Stood> {
    let words = Words::trouble(cx, stage)?;
    let about = tr(cx.lang, "home.about");
    let under: Vec<String> = words.lines.into_iter().filter(|l| l != about).collect();
    let press = words.presses.into_iter().find_map(|p| if let Press::Do(key, order) = p { Some((key, order)) } else { None });
    Some((words.title, under.join(" "), press))
}

/// What there is to say of a Tor that cannot start: its folder, when others can change
/// it (`folder`), or that nothing is sent without it.
pub(in crate::screen) fn tor_failed(cx: &Cx<'_>, folder: bool) -> String {
    if folder { say(cx.lang, "home.tor_folder.under", &[&cx.home.display().to_string()]) } else { tr(cx.lang, "home.tor_failed.under").into() }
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
        let there = Status { transport: Some(("arti".into(), true)), ..base.clone() };
        assert_eq!((at(&there, 90.0), at(&there, 300.0)), (Stage::TorFinding, Stage::Alone), "through Tor it takes longer");
        let touched = Status { contact_age: Some(5), ..base.clone() };
        assert_eq!(at(&touched, 0.0), Stage::Sending);
        assert_eq!(at(&Status { took_leaf: (2, 0), ..touched.clone() }, 0.0), Stage::Arrived);
        assert_eq!(at(&Status { took_leaf: (0, 2), ..touched.clone() }, 0.0), Stage::Sending, "a new round");
        assert_eq!(at(&Status { contact_age: Some(100_000), ..base }, 0.0), Stage::Lost);
        assert_eq!(at(&Status { held: Some("arti".into()), ..tor.clone() }, 600.0), Stage::TorOff, "Tor is off, not slow");
        assert_eq!(at(&Status { held: Some(String::new()), ..tor }, 0.0), Stage::NoWay);
        assert_eq!(at(&Status { vpn: Some(("wg0".into(), false)), ..touched }, 0.0), Stage::VpnOff, "the VPN lock holds everything back");
        assert_eq!(Stage::of(&Node::Stopped, None, true, 0.0), Stage::Off);
        // The start of round 10, and the last answer an hour before it.
        let silent = |into: u64| Status { epoch: 10, now: 199_800 + into, contact_age: Some(3600 + into), net: 19_980, ..Status::default() };
        assert_eq!((at(&silent(60), 0.0), at(&silent(600), 0.0)), (Stage::Sending, Stage::Lost), "nobody answered in this round");
        assert_eq!(Stage::of(&Node::Stopped, None, false, 0.0), Stage::Empty);
    }

    #[test]
    fn nothing_that_stopped_leaving_looks_connected() {
        let at = |s: &Status, waited: f64| Stage::of(&Node::Running, Some(s), true, waited);
        // Others took this round's prayer, and then Tor broke off.
        let took = Status { net: 19_980, contact_age: Some(5), took_leaf: (3, 3), ..Status::default() };
        let tor = Status { transport: Some(("arti".into(), false)), ..took.clone() };
        assert_eq!((at(&tor, 0.0), at(&tor, 600.0)), (Stage::TorAgain, Stage::TorSlow));
        assert!(!Stage::TorAgain.connected() && !Stage::Soon.connected());
        let held = Status { held: Some("arti".into()), ..tor.clone() };
        let vpn = Status { vpn: Some(("wg0".into(), false)), ..took };
        for (s, soon, direct) in
            [(tor, "next.soon.tor", "next.round.tor"), (held, "next.soon.tor", "next.round.held"), (vpn, "next.soon.vpn", "next.round.vpn")]
        {
            let round = |r: Round| Status { round: Some(r), ..s.clone() };
            assert_eq!((at(&round(Round::Soon), 0.0), round_next(&round(Round::Soon))), (Stage::Soon, soon));
            assert_eq!((at(&round(Round::Direct), 600.0), round_next(&round(Round::Direct))), (Stage::Arrived, direct));
            assert_eq!((meanwhile(&round(Round::Soon)), meanwhile(&round(Round::Direct))), (None, Some("node.direct")));
            assert_eq!((round_next(&round(Round::Vpn)), meanwhile(&round(Round::Vpn))), ("next.round.by_vpn", Some("way.now.vpn")));
        }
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
