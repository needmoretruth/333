//! Where the node stands, for the first screen: what is happening, in words a
//! newcomer knows, and the one thing to press when there is one.

use super::super::Cx;
use super::record::Record;
use crate::catalog::{Lang, count, fill, say, tr};
use crate::clock;
use crate::entry::Pick;
use crate::link::apply::Fault;
use crate::link::{Node, Order};
use crate::status::{Round, Status, Touch};
use egui::Ui;

/// Seconds without finding anyone after which the screen says so.
const LONG: f64 = 60.0;
/// The same through Tor, where the way to each of them takes a while to make.
const LONG_TOR: f64 = 240.0;
/// Seconds of connecting after which Tor is slow, not just starting.
const TOR_SLOW: f64 = 300.0;

/// Seconds of looking for others after which it takes longer than it mostly does.
const USUAL: f64 = 20.0;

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

/// How long the node has been on its way to the others without a break, in seconds:
/// what is said of it never promises ten seconds in the fourth minute.
pub(super) fn seeking(ui: &Ui, stage: &Stage) -> f64 {
    let id = egui::Id::unique("seeking-since");
    let now = ui.input(|i| i.time);
    if !stage.seeking() && !matches!(stage, Stage::Alone | Stage::TorSlow) {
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
    /// Goes to the node's own value of this key, which keeps it from starting.
    Value(&'static str),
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
    /// How this node stands, each its name and what is so: a believer or not, this
    /// round's prayer, the next one.
    pub facts: Vec<(&'static str, String)>,
    /// What it means, what happens next or what to do, a line each.
    pub lines: Vec<String>,
    /// What to press, the first one first.
    pub presses: Vec<Press>,
    /// Whether the thing to do is outside the app, so nothing here is the main button.
    pub waits: bool,
    /// That the node goes the way picked before, for one that connected by itself, with
    /// the way to change it beside it.
    pub way: Option<&'static str>,
    /// What a light of the picture is.
    pub legend: String,
    /// That prayers made ahead end soon: the title and what to do.
    pub ending: Option<(String, String)>,
    /// Whether others are being looked for right now.
    pub seeks: bool,
    /// Whether the node runs, so its places are not all dark.
    pub runs: bool,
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

/// Whether this computer is a believer.
fn me(cx: &Cx<'_>, r: &Record) -> (&'static str, String) {
    let is = match (r.lit.is_empty(), r.believer()) {
        (true, _) => "home.fact.not_yet",
        (_, true) => "home.believer",
        (_, false) => "home.fact.not_now",
    };
    (tr(cx.lang, "home.me"), tr(cx.lang, is).to_string())
}

/// How this node stands while it is among the others.
fn facts(cx: &Cx<'_>, stage: &Stage, r: &Record, s: &Status) -> Vec<(&'static str, String)> {
    let lang = cx.lang;
    let next = clock::when(lang, s.epoch.saturating_add(1).saturating_mul(s.net), s.now);
    let round = if *stage == Stage::Arrived {
        let at = s.took_at.or_else(|| cx.snap.prayers.last().map(|p| p.at)).unwrap_or(s.now);
        let at = clock::when(lang, at, s.now);
        if s.took_leaf.0 == 1 { say(lang, "home.fact.took_one", &[&at]) } else { say(lang, "home.fact.took", &[&at, &count(lang, s.took_leaf.0)]) }
    } else {
        tr(lang, "home.fact.sending").to_string()
    };
    vec![me(cx, r), (tr(lang, "home.fact.round"), round), (tr(lang, "home.fact.next"), next)]
}

/// What makes this computer a believer, where it is none.
fn becoming(lang: Lang, r: &Record, net: u64) -> Option<String> {
    if r.lit.is_empty() {
        return Some(tr(lang, "home.first").into());
    }
    let more = u64::try_from(r.more()).ok().filter(|n| *n > 0)?;
    let time = crate::catalog::rough(lang, more.saturating_mul(net).max(1));
    Some(say(lang, "home.no_believer", &[&count(lang, r.rounds() as u64), &count(lang, r.lit.len() as u64), &count(lang, more), &time]))
}

/// That the way was picked before, for a node that goes through Tor or a VPN.
fn picked_before(cx: &Cx<'_>, stage: &Stage) -> Option<&'static str> {
    use n333_modkit::way::Way;
    let s = cx.snap.status.as_ref().filter(|s| s.round.is_none() && s.held.is_none())?;
    let there = stage.connected() || *stage == Stage::TorFinding;
    let coming = matches!(stage, Stage::Tor | Stage::TorAgain | Stage::TorSlow | Stage::Connecting | Stage::Alone);
    let key = match (&cx.snap.way.as_ref()?.way, there, coming) {
        (Way::Tor(_), true, _) => "home.way.tor",
        (Way::Tor(_), _, true) => "home.way.tor.coming",
        (Way::Vpn, true, _) if s.vpn.is_some() => "home.way.vpn",
        (Way::Vpn, _, true) if s.vpn.is_some() => "home.way.vpn.coming",
        _ => return None,
    };
    Some(tr(cx.lang, key))
}

/// How many believers prayed this round, of how many; none where that would be this
/// node alone, or before anybody received its prayer.
fn together(lang: Lang, s: &Status, arrived: bool) -> Option<String> {
    let all = s.believers.unwrap_or(if s.exact { s.active } else { s.estimate });
    let known = || s.names.iter().filter(|n| n.praying).count() as u64;
    let now = s.praying.unwrap_or_else(known);
    let all = all.max(now);
    if all < 2 || now == 0 {
        return None;
    }
    if s.exact {
        return Some(if now < all || !arrived {
            say(lang, "home.some", &[&count(lang, all), &count(lang, now)])
        } else {
            say(lang, "home.together", &[&count(lang, now)])
        });
    }
    // Two estimates that are this close say the same.
    Some(if now * 10 < all * 9 || !arrived {
        say(lang, "home.some_about", &[&count(lang, all), &count(lang, now)])
    } else {
        say(lang, "home.together_about", &[&count(lang, all)])
    })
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
            Some(s) if mine => Self { legend: own, ..Self::own(cx, stage, r, s) },
            Some(s) => Self::everyone(cx, stage, r, s, drawn, wide),
            None => Self { legend: if mine && !cx.snap.prayers.is_empty() { own } else { String::new() }, ..trouble.unwrap_or_default() },
        };
        if let Some((s, name)) = cx.snap.status.as_ref().filter(|_| stage.sends()).and_then(|s| Some((s, meanwhile(s)?))) {
            words.notice = Some((tr(lang, name).into(), tr(lang, round_next(s)).into()));
            if words.presses.is_empty() {
                (words.presses, words.waits) = way_back(s);
            }
        }
        if words.facts.is_empty()
            && let Some(last) = cx.snap.prayers.last()
        {
            let now = cx.snap.status.as_ref().map_or_else(n333_run_std::unix_now, |s| s.now);
            words.facts = vec![me(cx, r), (tr(lang, "home.fact.last"), clock::when(lang, last.at, now))];
        }
        words.way = picked_before(cx, stage);
        words.alarm = stage.alarm();
        words.runs = !matches!(stage, Stage::Off | Stage::Stopping | Stage::Failed(_) | Stage::Empty);
        words
    }

    /// What is so of this round, over either picture.
    fn round(cx: &Cx<'_>, stage: &Stage, r: &Record, s: &Status) -> Self {
        let title = match (stage, cx.snap.prayers.is_empty()) {
            (Stage::Arrived, _) => "home.prayed_now",
            (_, true) => "home.none_yet",
            (_, false) => "home.sending",
        };
        Self { title: tr(cx.lang, title).into(), prayer: true, facts: facts(cx, stage, r, s), ..Self::default() }
    }

    fn everyone(cx: &Cx<'_>, stage: &Stage, r: &Record, s: &Status, (known, late): (usize, usize), wide: bool) -> Self {
        let lang = cx.lang;
        let lines = [becoming(lang, r, s.net), together(lang, s, *stage == Stage::Arrived)].into_iter().flatten().collect();
        let mut legend = cx.t.look.says(lang, "light").to_string();
        if known > 0 && !s.exact {
            legend = format!("{legend} {}", fill(lang, cx.t.look.says(lang, "sample"), &[&count(lang, known as u64)]));
        }
        if known > super::graph::WORDED && !cx.t.look.brief {
            legend = format!("{legend} {}", tr(lang, "home.light_me"));
        }
        if late > 0 && (known > super::graph::WORDED || !wide) {
            legend = format!("{legend} {}", fill(lang, cx.t.look.says(lang, if late == 1 { "late-one" } else { "late" }), &[&count(lang, late as u64)]));
        }
        let path = cx.t.look.says(lang, "path");
        if !path.is_empty() && wide && s.names.iter().any(|n| n.took) {
            legend = format!("{legend} {path}");
        }
        Self { lines, legend, ..Self::round(cx, stage, r, s) }
    }

    fn own(cx: &Cx<'_>, stage: &Stage, r: &Record, s: &Status) -> Self {
        let lang = cx.lang;
        let times = match (cx.snap.prayers.first(), cx.snap.prayers.len()) {
            (None, _) => None,
            (Some(_), 1) => Some(tr(lang, "home.times_one").to_string()),
            (Some(first), n) => Some(say(lang, "home.times", &[&clock::date(lang, first.at, s.now), &count(lang, n as u64)])),
        };
        let lines = [becoming(lang, r, s.net), times].into_iter().flatten().collect();
        Self { lines, ..Self::round(cx, stage, r, s) }
    }

    /// Says how long the node has been on its way, `secs` so far, and offers to begin
    /// again once that is longer than it takes.
    pub(super) fn patient(&mut self, lang: Lang, stage: &Stage, secs: f64) {
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss, reason = "a span shown to a person")]
        let minutes = (secs / 60.0) as u64;
        let late = secs >= if matches!(stage, Stage::Tor | Stage::TorFinding | Stage::TorAgain | Stage::Soon) { 180.0 } else { USUAL };
        if *stage == Stage::Connecting && !late {
            self.lines.push(tr(lang, "home.usual").into());
        } else if stage.seeking() && late {
            self.lines.push(tr(lang, "home.longer").into());
        }
        if minutes > 0 {
            let so_far = say(lang, "home.minutes", &[&minutes.to_string()]);
            match self.lines.last_mut() {
                Some(line) => *line = format!("{line} {so_far}"),
                None => self.lines.push(so_far),
            }
        }
        if matches!(stage, Stage::Starting | Stage::Connecting) && late && self.presses.is_empty() {
            self.presses.push(Press::Do("button.retry", Order::Restart));
        }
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
                w.lines.insert(0, tr(lang, "home.about").into());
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
            Stage::Failed(why) => ended(cx, why),
            Stage::Empty => words("home.empty", "home.empty.under"),
        })
    }
}

/// The words of a node that ended by itself with the last words `why`: which value does
/// not work and the way to it, else the way to begin again and the ways to connect.
fn ended(cx: &Cx<'_>, why: &str) -> Words {
    let on = Press::Do("home.on", Order::Start);
    let presses = match Fault::of(why, &cx.snap.settings) {
        Some(Fault::File) => vec![Press::Value("set.contacts"), on],
        Some(_) => vec![Press::Value("set.listen"), on],
        None => vec![on, Press::Ways("home.ways")],
    };
    let lines = vec![super::super::apply::why_off(cx.lang, why, &cx.snap.settings)];
    Words { title: tr(cx.lang, "home.failed").into(), lines, presses, ..Words::default() }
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
