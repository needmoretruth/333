//! The expert settings as the user edits them: text in fields until it is
//! checked and saved, so a half-typed address never reaches the node.

use n333_run_std::{Encrypt, Settings};
use std::net::SocketAddr;
use std::path::Path;

/// The fields of the expert settings.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Draft {
    /// K.
    pub watch: String,
    /// Neighbours.
    pub neighbours: String,
    /// Windows of past rounds it keeps.
    pub history: String,
    /// The listen address, empty for none.
    pub listen: String,
    /// Same-network beacons.
    pub nearby: bool,
    /// 333 DHT seeds, one a line.
    pub seeds: String,
    /// The mainline DHT rendezvous.
    pub mainline_dht: bool,
    /// Extra mainline bootstrap nodes, one a line.
    pub mainline: String,
    /// Extra meeting points, one a line.
    pub meets: String,
    /// The built-in meeting points and mainline nodes.
    pub default_sources: bool,
    /// The contacts file's path.
    pub contacts: String,
    /// The contacts file's lines.
    pub direct: String,
    /// Encryption on (on or only) or off.
    pub encrypt: bool,
    /// Encrypted nodes only.
    pub only: bool,
    /// Serving recent records.
    pub serve: bool,
    /// Pushing this node's own leaves.
    pub push: bool,
    /// Passing on others' leaves.
    pub relay: bool,
    /// Answering DHT lookups for others.
    pub lookups: bool,
}

/// A field that does not read; its catalogue key says how it should look.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Wrong {
    /// K is not a number in range.
    Watch,
    /// Neighbours is not a number in range.
    Neighbours,
    /// The windows of past rounds are not a number in range.
    History,
    /// The listen address is not IP:PORT.
    Listen,
    /// A seed is not IP:PORT.
    Seeds,
    /// A mainline node is not HOST:PORT.
    Mainline,
    /// A meeting point is not HOST:PORT.
    Meets,
    /// A direct address is not `[IDENTITY@]IP:PORT`.
    Direct,
}

/// The range K may take: a small device's watch to far past a desktop's.
pub const WATCH_RANGE: (usize, usize) = (n333_engine::WATCH_SMALL / 3, 100_000);
/// The range of neighbours.
pub const NEIGHBOURS_RANGE: (usize, usize) = (1, 64);
/// The range of windows of past rounds: some 70 years at most.
pub const HISTORY_RANGE: (usize, usize) = (0, n333_engine::HISTORY_STANDARD as usize);

fn lines(v: &[String]) -> String {
    v.join("\n")
}

fn split(text: &str) -> Vec<String> {
    text.lines().map(str::trim).filter(|l| !l.is_empty()).map(str::to_string).collect()
}

fn host_port(l: &str) -> bool {
    l.rsplit_once(':').is_some_and(|(h, p)| !h.is_empty() && !h.contains(' ') && p.parse::<u16>().is_ok())
}

fn number(text: &str, (low, high): (usize, usize)) -> Option<usize> {
    text.trim().parse().ok().filter(|n| (low..=high).contains(n))
}

impl Wrong {
    /// The value it is the field of.
    #[must_use]
    pub const fn key(self) -> &'static str {
        match self {
            Self::Watch => "set.watch",
            Self::Neighbours => "set.neighbours",
            Self::History => "set.history",
            Self::Listen => "set.listen",
            Self::Seeds => "set.seeds",
            Self::Mainline => "set.mainline_nodes",
            Self::Meets => "set.meet",
            Self::Direct => "set.direct",
        }
    }

    /// What its field should look like, for one that takes addresses: each in its own form.
    #[must_use]
    pub const fn form(self) -> &'static str {
        match self {
            Self::Listen => "set.bad_listen",
            Self::Mainline | Self::Meets => "set.bad_host",
            Self::Direct => "set.bad_direct",
            _ => "set.bad_address",
        }
    }
}

impl Draft {
    /// The fields as `s` and the contacts file's text `contacts` say.
    #[must_use]
    pub fn of(s: &Settings, contacts: &str) -> Self {
        Self {
            watch: s.watch.to_string(),
            neighbours: s.neighbours.to_string(),
            history: s.history.to_string(),
            listen: s.listen.clone().unwrap_or_default(),
            nearby: s.nearby,
            seeds: lines(&s.seeds),
            mainline_dht: s.mainline_dht,
            mainline: lines(&s.mainline),
            meets: lines(&s.meets),
            default_sources: s.default_sources,
            contacts: s.contacts.clone().unwrap_or_default(),
            direct: split(contacts).join("\n"),
            encrypt: s.encrypt != Encrypt::Off,
            only: s.encrypt == Encrypt::Only,
            serve: s.serve,
            push: s.push,
            relay: s.relay,
            lookups: s.lookups,
        }
    }

    /// Each field that does not read.
    #[must_use]
    pub fn wrong(&self) -> Vec<Wrong> {
        let mut out = Vec::new();
        let all = |text: &str, ok: &dyn Fn(&str) -> bool| split(text).iter().all(|l| ok(l));
        let ip_port = |l: &str| l.parse::<SocketAddr>().is_ok();
        let checks: [(bool, Wrong); 8] = [
            (number(&self.watch, WATCH_RANGE).is_some(), Wrong::Watch),
            (number(&self.neighbours, NEIGHBOURS_RANGE).is_some(), Wrong::Neighbours),
            // A larger number set by hand is left as it is.
            (self.history.trim().parse::<u32>().is_ok(), Wrong::History),
            (self.listen.trim().is_empty() || ip_port(self.listen.trim()), Wrong::Listen),
            (all(&self.seeds, &ip_port), Wrong::Seeds),
            (all(&self.mainline, &host_port), Wrong::Mainline),
            (all(&self.meets, &host_port), Wrong::Meets),
            (all(&self.direct, &|l: &str| ip_port(l.rsplit_once('@').map_or(l, |(_, a)| a))), Wrong::Direct),
        ];
        for (ok, w) in checks {
            if !ok {
                out.push(w);
            }
        }
        out
    }

    /// The settings to save: `base` with these fields, and the contacts file's
    /// text. A contacts list without a file goes to `<home>/contacts`. `None`
    /// while a field does not read.
    #[must_use]
    pub fn to_settings(&self, base: &Settings, home: &Path) -> Option<(Settings, String)> {
        if !self.wrong().is_empty() {
            return None;
        }
        let mut s = base.clone();
        s.watch = number(&self.watch, WATCH_RANGE)?;
        s.neighbours = number(&self.neighbours, NEIGHBOURS_RANGE)?;
        s.history = self.history.trim().parse().ok()?;
        s.listen = Some(self.listen.trim().to_string()).filter(|l| !l.is_empty());
        (s.nearby, s.mainline_dht, s.default_sources, s.serve) = (self.nearby, self.mainline_dht, self.default_sources, self.serve);
        (s.push, s.relay, s.lookups) = (self.push, self.relay, self.lookups);
        (s.seeds, s.mainline, s.meets) = (split(&self.seeds), split(&self.mainline), split(&self.meets));
        let direct = split(&self.direct);
        s.contacts = Some(self.contacts.trim().to_string()).filter(|c| !c.is_empty());
        if s.contacts.is_none() && !direct.is_empty() {
            s.contacts = Some(home.join("contacts").display().to_string());
        }
        s.encrypt = match (self.encrypt, self.only) {
            (false, _) => Encrypt::Off,
            (true, false) => Encrypt::On,
            (true, true) => Encrypt::Only,
        };
        let text = direct.iter().map(|l| format!("{l}\n")).collect();
        Some((s, text))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_draft_saves_what_it_shows() {
        let base = Settings::default();
        let mut d = Draft::of(&base, "");
        assert!(d.wrong().is_empty());
        (d.watch, d.listen, d.seeds, d.direct, d.only) = ("500".into(), "10.33.0.10:3333".into(), "10.33.0.2:3333\n\n".into(), "10.33.0.3:3333".into(), true);
        let (s, contacts) = d.to_settings(&base, Path::new("/h")).unwrap_or_default();
        assert_eq!((s.watch, s.listen.as_deref(), s.seeds.len(), s.encrypt), (500, Some("10.33.0.10:3333"), 1, Encrypt::Only));
        let file = Path::new("/h").join("contacts").display().to_string();
        assert_eq!((s.contacts.as_deref(), contacts.as_str()), (Some(file.as_str()), "10.33.0.3:3333\n"));
        assert_eq!(Draft::of(&s, &contacts).to_settings(&s, Path::new("/h")).map(|(s2, _)| s2 == s), Some(true), "round trip");
        // The way the node connects is chosen in the Connection card, and stays.
        let locked = Settings { vpn: n333_run_std::vpn::Choice::parse("wg0 10.2.0.2"), ..s.clone() };
        let mut d = Draft::of(&locked, &contacts);
        d.relay = !d.relay;
        assert_eq!(d.to_settings(&locked, Path::new("/h")).map(|(s2, _)| s2.vpn), Some(locked.vpn));
    }

    #[test]
    fn a_field_that_does_not_read_is_named() {
        let mut d = Draft::of(&Settings::default(), "");
        (d.watch, d.listen, d.meets, d.direct) = ("lots".into(), "here".into(), "meet.example".into(), "ID@nowhere".into());
        assert_eq!(d.wrong(), [Wrong::Watch, Wrong::Listen, Wrong::Meets, Wrong::Direct]);
        assert!(d.to_settings(&Settings::default(), Path::new("/h")).is_none());
    }
}
