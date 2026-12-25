//! Files signed as this home's name, and names whose keys are on a computer without
//! the internet (spec/offline.md): what the window asks of the module `offline`, whose
//! command does all of it (`333-nano offline --lines ...`), and what it answers.

use crate::catalog::{say, tr};
use crate::jobs::{Job, Secret, Step};
use crate::link::Snapshot;
use std::path::Path;

/// The module.
pub const MODULE: &str = "offline";

/// The job that says what a file is.
pub const LOOK: &str = "offline-look";
/// The job that does what a file is for, or signs one.
pub const DO: &str = "offline-do";
/// The job that makes a file of prayers.
pub const MAKE: &str = "offline-prayers";
/// The job that makes a request.
pub const ASK: &str = "offline-ask";
/// The job that lists the names prayed for here from a file.
pub const LIST: &str = "offline-list";
/// The job that stops praying for one.
pub const DROP: &str = "offline-drop";
/// The job that takes the backup off this computer.
pub const FORGET: &str = "offline-forget";

/// Days before prayers end that the window says so where everyone looks.
pub const EARLY: u64 = 30;

/// `333-nano offline --lines <words>` as a job of kind `kind`; `line` is what it reads.
#[must_use]
pub fn job(kind: &str, words: &[&str], line: Option<Secret>) -> Job {
    let words = [MODULE, "--lines"].iter().chain(words).map(|w| (*w).to_string()).collect();
    Job { kind: kind.into(), steps: vec![Step::Nano(words)], after: Vec::new(), env: Vec::new(), input: line, held: false }
}

/// Whether `job` is one of this module's commands.
#[must_use]
pub fn is_ours(job: &Job) -> bool {
    matches!(job.steps.first(), Some(Step::Nano(words)) if words.first().is_some_and(|w| w == MODULE))
}

/// What the module said: a `key value` a line.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Said(Vec<(String, String)>);

impl Said {
    /// Reads the lines of `text`.
    #[must_use]
    pub fn read(text: &str) -> Self {
        let line = |l: &str| l.split_once(' ').map_or_else(|| (l.to_string(), String::new()), |(k, v)| (k.to_string(), v.to_string()));
        Self(text.lines().filter(|l| !l.is_empty()).map(line).collect())
    }

    /// The first value of `key`.
    #[must_use]
    pub fn get(&self, key: &str) -> Option<&str> {
        self.0.iter().find(|(k, _)| k == key).map(|(_, v)| v.as_str())
    }

    /// Every value of `key`.
    pub fn all<'a>(&'a self, key: &'a str) -> impl Iterator<Item = &'a str> {
        self.0.iter().filter(move |(k, _)| k == key).map(|(_, v)| v.as_str())
    }

    /// The first value of `key` as a number.
    #[must_use]
    pub fn number(&self, key: &str) -> Option<u64> {
        self.get(key)?.parse().ok()
    }

    /// The word of what went wrong and what it is about.
    #[must_use]
    pub fn trouble(&self) -> Option<(&str, &str)> {
        self.all("trouble").last().map(|t| t.split_once(' ').unwrap_or((t, "")))
    }

    /// How many of the signatures are made, and of how many.
    #[must_use]
    pub fn step(&self) -> Option<(u64, u64)> {
        let (done, all) = self.all("step").last()?.split_once(' ')?;
        Some((done.parse().ok()?, all.parse().ok()?))
    }

    /// The names prayed for from a file.
    #[must_use]
    pub fn kits(&self) -> Vec<Kit> {
        self.all("prayers").filter_map(|l| Kit::read(l.split(' '))).collect()
    }
}

/// A name whose prayers this computer has from a file.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Kit {
    /// The name.
    pub name: String,
    /// What it stands at, in the module's word.
    pub state: String,
    /// When its last prayer is (unix seconds).
    pub until: u64,
}

impl Kit {
    fn read<'a>(mut words: impl Iterator<Item = &'a str>) -> Option<Self> {
        Some(Self { name: words.next()?.into(), state: words.next()?.into(), until: words.next()?.parse().ok()? })
    }

    /// Whole days left.
    #[must_use]
    pub const fn left(&self, now: u64) -> u64 {
        self.until.saturating_sub(now) / 86_400
    }

    /// Whether its user has to bring a new file by now or soon.
    #[must_use]
    pub fn wants(&self, now: u64) -> bool {
        matches!(self.state.as_str(), "over" | "key" | "moved" | "bad" | "ahead") || self.state != "ended" && self.left(now) < EARLY
    }
}

/// Whether a file of prayers lies in the home at `home`: without one nothing is asked.
#[must_use]
pub fn holds(home: &Path) -> bool {
    std::fs::read_dir(home.join("modules").join(MODULE).join("kits")).is_ok_and(|mut d| d.next().is_some())
}

/// The names prayed for here from a file, as the running module says; `None` while it
/// does not run.
#[must_use]
pub fn beside(snap: &Snapshot) -> Option<Vec<Kit>> {
    let m = snap.status.as_ref()?.module(MODULE).filter(|m| m.ready)?;
    Some(m.values.iter().filter(|(k, _)| k == "kit").filter_map(|(_, v)| Kit::read(v.split(' '))).collect())
}

/// `--prayers`, which the module starts when prayers from a file end soon: a notice of
/// the system about the ones that end first.
pub fn tell(nano: &Path, home: &Path) {
    let Ok(done) = crate::jobs::nano(nano, home, &[MODULE, "--lines", "list"], &[], None, false, "standard-prayers") else { return };
    let kits = Said::read(&String::from_utf8_lossy(&done.stdout)).kits();
    let now = n333_run_std::unix_now();
    let Some(k) = kits.iter().filter(|k| k.wants(now)).min_by_key(|k| k.until) else { return };
    let lang = crate::prefs::Prefs::load(&crate::prefs::Prefs::path(home)).lang;
    let (title, body) = ends(lang, k, now);
    crate::update::notice(home, &title, &body, Some("offline"));
}

/// That the prayers of `k` end, or ended, and what to do.
#[must_use]
pub fn ends(lang: crate::catalog::Lang, k: &Kit, now: u64) -> (String, String) {
    let title = match (k.state.as_str(), k.left(now)) {
        ("over", _) => tr(lang, "apart.over").to_string(),
        ("key" | "moved" | "bad" | "ahead", _) => tr(lang, "apart.useless").to_string(),
        (_, 0) => tr(lang, "apart.today").to_string(),
        (_, 1) => tr(lang, "apart.tomorrow").to_string(),
        (_, days) => say(lang, "apart.soon", &[&days.to_string()]),
    };
    (title, say(lang, "apart.bring_more", &[&crate::screen::home::short(&k.name)]))
}

#[cfg(test)]
#[allow(clippy::indexing_slicing)]
mod tests {
    use super::*;

    #[test]
    fn what_the_module_says_reads() {
        let s = Said::read("step 1 9\nstep 2 9\nkind prayers\nprayers 333aa praying 1798156800\nprayers 333bb over 5\noffline\ntrouble over 7\n");
        assert_eq!((s.step(), s.get("kind"), s.get("offline"), s.trouble()), (Some((2, 9)), Some("prayers"), Some(""), Some(("over", "7"))));
        let kits = s.kits();
        assert_eq!((kits.len(), kits[0].state.as_str(), kits[0].until), (2, "praying", 1_798_156_800));
        assert_eq!(kits[0].left(1_798_156_800 - 3 * 86_400), 3);
        assert!(!kits[0].wants(1_798_156_800 - 40 * 86_400) && kits[0].wants(1_798_156_800 - 3 * 86_400) && kits[1].wants(0));
    }

    #[test]
    fn a_running_module_says_its_names() {
        let mut snap = Snapshot::default();
        assert_eq!(beside(&snap), None);
        let text = "module offline running 0 1 7\nmodule-value offline kit 333aa praying 9 3\nmodule-value offline kit 333bb waiting 9 3\n";
        snap.status = Some(crate::status::Status::parse(text));
        if let Some(kits) = beside(&snap) {
            let kit = |name: &str, state: &str| Kit { name: name.into(), state: state.into(), until: 9 };
            assert_eq!(kits, [kit("333aa", "praying"), kit("333bb", "waiting")]);
        }
    }
}
