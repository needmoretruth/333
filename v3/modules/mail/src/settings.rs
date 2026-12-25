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
    /// What the user calls it: words with one space between them.
    pub word: Option<String>,
}

/// What a plugin may do (section 10).
pub(crate) const RIGHTS: [&str; 4] = ["own", "read", "send", "names"];

/// The choices.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Settings {
    /// Only believers' letters and posts are shown.
    pub believers: bool,
    /// The least work a first letter needs; 0 asks nothing, however many come.
    pub work: u8,
    pub receipts: bool,
    /// What the notice of a new letter says, by a word of [`TELL`].
    pub tell: &'static str,
    /// Bytes of disk for what is carried.
    pub room: u64,
    /// Bytes a day, both ways.
    pub traffic: u64,
    pub names: BTreeMap<Identity, Named>,
    /// The name each of them moved to (spec/stable.md 12.9): kept here, since the
    /// node lets go of what it no longer watches.
    pub moved: BTreeMap<Identity, Identity>,
    pub plugins: BTreeMap<String, BTreeSet<String>>,
}

/// What a notice says: nothing was chosen yet and there is none, none, that one came,
/// who wrote it, and how it begins.
pub(crate) const TELL: [&str; 5] = ["ask", "off", "came", "name", "words"];

const MB: u64 = 1_000_000;

impl Default for Settings {
    fn default() -> Self {
        Self {
            believers: false,
            work: crate::core::USUAL,
            receipts: true,
            tell: "ask",
            room: 256 * MB,
            traffic: 2000 * MB,
            names: BTreeMap::new(),
            moved: BTreeMap::new(),
            plugins: BTreeMap::new(),
        }
    }
}

/// Whether `word` may be what the user calls a name, or a plugin's name.
pub(crate) fn is_word(word: &str) -> bool {
    (1..=32).contains(&word.chars().count())
        && word.split(' ').all(|w| !w.is_empty() && !w.contains(char::is_whitespace))
        && word != "-"
        && Identity::parse(word).is_none()
}

impl Settings {
    fn file(dir: &Path) -> PathBuf {
        dir.join("settings")
    }

    pub(crate) fn load(dir: &Path) -> Self {
        let mut s = Self::default();
        for line in std::fs::read_to_string(Self::file(dir)).unwrap_or_default().lines() {
            let mut w = line.splitn(4, ' ');
            match (w.next(), w.next(), w.next(), w.next()) {
                (Some("name"), Some(id), Some(known), word) => {
                    let Some(id) = Identity::parse(id) else { continue };
                    let known = [Known::Accepted, Known::Blocked].into_iter().find(|k| k.word() == known).unwrap_or_default();
                    s.names.insert(id, Named { known, word: word.filter(|w| is_word(w)).map(str::to_string) });
                }
                (Some("moved"), Some(old), Some(new), None) => {
                    if let (Some(old), Some(new)) = (Identity::parse(old), Identity::parse(new)) {
                        s.moved.insert(old, new);
                    }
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
            "show {}\nwork {}\nreceipts {}\ntell {}\nroom {}\ntraffic {}\n",
            if self.believers { "believers" } else { "all" },
            self.work,
            if self.receipts { "on" } else { "off" },
            self.tell,
            self.room / MB,
            self.traffic / MB,
        );
        for (id, n) in &self.names {
            let _ = writeln!(out, "name {} {}{}", id.text(), n.known.word(), n.word.as_ref().map_or(String::new(), |w| format!(" {w}")));
        }
        for (old, new) in &self.moved {
            let _ = writeln!(out, "moved {} {}", old.text(), new.text());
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
            ("tell", w) => self.tell = TELL.into_iter().find(|t| *t == w).ok_or("tell: ask, off, came, name or words")?,
            ("work", w) => self.work = w.parse().ok().filter(|w| *w <= WORK_MOST).ok_or("work: 0 to 20")?,
            ("room", _) => self.room = megabytes(4).ok_or("room: megabytes, 4 or more")?,
            ("traffic", _) => self.traffic = megabytes(10).ok_or("traffic: megabytes a day, 10 or more")?,
            _ => return Err("there is show, receipts, tell, work, room and traffic"),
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

    /// The name `id` goes by now.
    pub(crate) fn now(&self, id: &Identity) -> Identity {
        let mut at = *id;
        // As many moves as it takes, but never around in a ring.
        for _ in 0..=self.moved.len() {
            let Some(next) = self.moved.get(&at) else { break };
            at = *next;
        }
        at
    }

    /// Takes in that `old` goes by `new` now: what the user decided of it and
    /// calls it goes over, where nothing else was said of the new name; a name
    /// that is blocked stays blocked. Whether that is news.
    pub(crate) fn moves(&mut self, old: Identity, new: Identity) -> bool {
        if old == new || self.now(&new) == self.now(&old) {
            return false;
        }
        let was = self.names.get(&old).cloned().unwrap_or_default();
        self.moved.insert(old, new);
        let is = self.names.entry(new).or_default();
        is.known = match (was.known, is.known) {
            (Known::Blocked, _) => Known::Blocked,
            (known, Known::Not) => known,
            (_, known) => known,
        };
        if is.word.is_none() {
            is.word = was.word;
            if let Some(n) = self.names.get_mut(&old) {
                n.word = None;
            }
        }
        self.names.retain(|_, n| *n != Named::default());
        true
    }

    pub(crate) fn known(&self, id: &Identity) -> Known {
        self.names.get(&self.now(id)).map_or(Known::Not, |n| n.known)
    }

    /// Decides of `id`, and so of every name it had.
    pub(crate) fn decide(&mut self, id: Identity, known: Known) {
        let now = self.now(&id);
        let had: Vec<Identity> = self.moved.keys().filter(|old| self.now(old) == now).copied().collect();
        for id in had.into_iter().chain([now]) {
            self.names.entry(id).or_default().known = known;
        }
        self.names.retain(|_, n| *n != Named::default());
    }

    /// Calls `id` `word`; a word means one name at a time.
    /// With no word it is called by its name again.
    pub(crate) fn call(&mut self, id: Identity, word: Option<String>) {
        let id = self.now(&id);
        for n in self.names.values_mut().filter(|n| word.is_some() && n.word == word) {
            n.word = None;
        }
        self.names.entry(id).or_default().word = word;
        self.names.retain(|_, n| *n != Named::default());
    }

    /// The name meant by a 333 name or by what the user calls it, whose spaces are
    /// written `_` where more words follow.
    pub(crate) fn meant(&self, text: &str) -> Option<Identity> {
        Identity::typed(text)
            .ok()
            .or_else(|| self.names.iter().find(|(_, n)| n.word.as_deref().is_some_and(|w| w == text || w.replace(' ', "_") == text)).map(|(id, _)| *id))
    }
}

/// The most work this program ever does for one item: some minutes of one core.
pub(crate) const WORK_MOST: u8 = 20;

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;

    #[test]
    fn what_was_decided_of_a_name_goes_where_it_moves() {
        let [a, b, c, d] = [0x31, 0x32, 0x33, 0x34].map(|n| Identity([n; 32]));
        let mut s = Settings::default();
        s.decide(a, Known::Accepted);
        s.call(a, Some("엄마".into()));
        assert!(s.moves(a, b) && !s.moves(a, b) && s.moves(b, c) && !s.moves(c, a), "each once, and never back into a ring");
        assert_eq!((s.now(&a), s.meant("엄마"), s.known(&c), s.known(&a)), (c, Some(c), Known::Accepted, Known::Accepted));
        // Blocked under its new name, it is under the old ones: letters signed by them still come.
        s.decide(c, Known::Blocked);
        assert!([a, b, c].iter().all(|n| s.known(n) == Known::Blocked));
        assert!(s.moves(c, d) && s.known(&d) == Known::Blocked, "a new name is no way around it");
        s.call(a, Some("옛날 이름".into()));
        assert_eq!(s.meant("옛날_이름"), Some(d));
        let dir = std::env::temp_dir().join(format!("n333-mail-moved-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        s.save(&dir).unwrap();
        assert_eq!(Settings::load(&dir), s);
        std::fs::remove_dir_all(&dir).unwrap();
    }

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
        s.call(a, Some("엄마".into()));
        s.call(b, Some("엄마".into()));
        s.call(a, Some("옆집 형".into()));
        s.decide(b, Known::Blocked);
        s.allow("anon", &["own", "read", "everything"]);
        s.save(&dir).unwrap();
        let back = Settings::load(&dir);
        assert_eq!(back, s);
        assert_eq!((back.meant("옆집 형"), back.meant("옆집_형"), is_word("a  b"), is_word("a\tb")), (Some(a), Some(a), false, false));
        assert_eq!((back.meant("엄마"), back.meant(&a.text()), back.known(&b)), (Some(b), Some(a), Known::Blocked));
        assert_eq!(back.plugins.get("anon").map(BTreeSet::len), Some(2));
        let mut s = back;
        s.allow("anon", &[]);
        assert!(s.plugins.is_empty());
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
