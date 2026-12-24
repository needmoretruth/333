//! What the user chose (spec/messages.md 9 and 10): the file `settings` in the
//! module's folder, one choice a line, as the local API's `set` says them.

use n333_wire::Identity;
use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Write as _;
use std::io;
use std::path::{Path, PathBuf};

/// How a name stands with the user.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) enum Known {
    /// Nothing decided: its first letters are kept apart.
    #[default]
    Not,
    /// Accepted, or written to.
    Accepted,
    /// What it writes is dropped.
    Blocked,
}

impl Known {
    pub(crate) const fn word(self) -> &'static str {
        match self {
            Self::Not => "-",
            Self::Accepted => "accepted",
            Self::Blocked => "blocked",
        }
    }
}

/// One name the user decided something about.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct Named {
    pub known: Known,
    /// What the user calls it.
    pub word: Option<String>,
}

/// What a plugin may do (section 10).
pub(crate) const RIGHTS: [&str; 4] = ["own", "read", "send", "names"];

/// The choices.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Settings {
    /// Only believers' letters and posts are shown.
    pub believers: bool,
    /// The least work a first letter needs.
    pub work: u8,
    pub receipts: bool,
    /// Bytes of disk for what is carried.
    pub room: u64,
    /// Bytes a day, both ways.
    pub traffic: u64,
    pub names: BTreeMap<Identity, Named>,
    pub plugins: BTreeMap<String, BTreeSet<String>>,
}

const MB: u64 = 1_000_000;

impl Default for Settings {
    fn default() -> Self {
        Self { believers: false, work: 0, receipts: true, room: 256 * MB, traffic: 2000 * MB, names: BTreeMap::new(), plugins: BTreeMap::new() }
    }
}

/// Whether `word` may be what the user calls a name, or a plugin's name.
pub(crate) fn is_word(word: &str) -> bool {
    (1..=32).contains(&word.chars().count()) && !word.contains(char::is_whitespace) && word != "-" && Identity::parse(word).is_none()
}

impl Settings {
    fn file(dir: &Path) -> PathBuf {
        dir.join("settings")
    }

    pub(crate) fn load(dir: &Path) -> Self {
        let mut s = Self::default();
        for line in std::fs::read_to_string(Self::file(dir)).unwrap_or_default().lines() {
            let mut w = line.split(' ');
            match (w.next(), w.next(), w.next(), w.next()) {
                (Some("name"), Some(id), Some(known), word) => {
                    let Some(id) = Identity::parse(id) else { continue };
                    let known = [Known::Accepted, Known::Blocked].into_iter().find(|k| k.word() == known).unwrap_or_default();
                    s.names.insert(id, Named { known, word: word.filter(|w| is_word(w)).map(str::to_string) });
                }
                (Some("allow"), Some(plugin), ..) => s.allow(plugin, &line.split(' ').skip(2).collect::<Vec<_>>()),
                (Some(key), Some(value), None, None) => drop(s.set(key, value)),
                _ => {}
            }
        }
        s
    }

    pub(crate) fn save(&self, dir: &Path) -> io::Result<()> {
        let mut out = format!(
            "show {}\nwork {}\nreceipts {}\nroom {}\ntraffic {}\n",
            if self.believers { "believers" } else { "all" },
            self.work,
            if self.receipts { "on" } else { "off" },
            self.room / MB,
            self.traffic / MB,
        );
        for (id, n) in &self.names {
            let _ = writeln!(out, "name {} {}{}", id.text(), n.known.word(), n.word.as_ref().map_or(String::new(), |w| format!(" {w}")));
        }
        for (plugin, rights) in &self.plugins {
            let _ = writeln!(out, "allow {plugin} {}", rights.iter().map(String::as_str).collect::<Vec<_>>().join(" "));
        }
        n333_modkit::installed::replace(&Self::file(dir), out.as_bytes())
    }

    /// One choice by its words; `Err` says what is taken.
    pub(crate) fn set(&mut self, key: &str, value: &str) -> Result<(), &'static str> {
        let megabytes = |least: u64| value.parse::<u64>().ok().filter(|n| (least..=1_000_000).contains(n)).map(|n| n * MB);
        match (key, value) {
            ("show", "all") => self.believers = false,
            ("show", "believers") => self.believers = true,
            ("show", _) => return Err("show: all or believers"),
            ("receipts", "on") => self.receipts = true,
            ("receipts", "off") => self.receipts = false,
            ("receipts", _) => return Err("receipts: on or off"),
            ("work", w) => self.work = w.parse().ok().filter(|w| *w <= WORK_MOST).ok_or("work: 0 to 20")?,
            ("room", _) => self.room = megabytes(4).ok_or("room: megabytes, 4 or more")?,
            ("traffic", _) => self.traffic = megabytes(10).ok_or("traffic: megabytes a day, 10 or more")?,
            _ => return Err("there is show, receipts, work, room and traffic"),
        }
        Ok(())
    }

    /// What plugin may do from now on; with no word, nothing.
    pub(crate) fn allow(&mut self, plugin: &str, rights: &[&str]) {
        let rights: BTreeSet<String> = rights.iter().filter(|r| RIGHTS.contains(r)).map(ToString::to_string).collect();
        if rights.is_empty() {
            self.plugins.remove(plugin);
        } else {
            self.plugins.insert(plugin.to_string(), rights);
        }
    }

    pub(crate) fn known(&self, id: &Identity) -> Known {
        self.names.get(id).map_or(Known::Not, |n| n.known)
    }

    pub(crate) fn decide(&mut self, id: Identity, known: Known) {
        let n = self.names.entry(id).or_default();
        n.known = known;
        if *n == Named::default() {
            self.names.remove(&id);
        }
    }

    /// Calls `id` `word`; a word means one name at a time.
    pub(crate) fn call(&mut self, id: Identity, word: &str) {
        for n in self.names.values_mut().filter(|n| n.word.as_deref() == Some(word)) {
            n.word = None;
        }
        self.names.entry(id).or_default().word = Some(word.to_string());
    }

    /// The name meant by a 333 name or by what the user calls it.
    pub(crate) fn meant(&self, text: &str) -> Option<Identity> {
        Identity::parse(text).or_else(|| self.names.iter().find(|(_, n)| n.word.as_deref() == Some(text)).map(|(id, _)| *id))
    }
}

/// The most work this program ever does for one item: some minutes of one core.
pub(crate) const WORK_MOST: u8 = 20;

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;

    #[test]
    fn choices_are_kept() {
        let dir = std::env::temp_dir().join(format!("n333-mail-set-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let (a, b) = (Identity([0x33; 32]), Identity([0x34; 32]));
        let mut s = Settings::default();
        s.set("show", "believers").unwrap();
        s.set("room", "12").unwrap();
        assert!(s.set("work", "21").is_err() && s.set("room", "1").is_err() && s.set("colour", "red").is_err());
        s.decide(a, Known::Accepted);
        s.call(a, "엄마");
        s.call(b, "엄마");
        s.decide(b, Known::Blocked);
        s.allow("anon", &["own", "read", "everything"]);
        s.save(&dir).unwrap();
        let back = Settings::load(&dir);
        assert_eq!(back, s);
        assert_eq!((back.meant("엄마"), back.meant(&a.text()), back.known(&b)), (Some(b), Some(a), Known::Blocked));
        assert_eq!(back.plugins.get("anon").map(BTreeSet::len), Some(2));
        let mut s = back;
        s.allow("anon", &[]);
        assert!(s.plugins.is_empty());
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
