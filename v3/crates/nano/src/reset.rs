//! `333-nano reset settings` and `reset all`: the settings back to how they are at
//! first, or all of 333 on this computer back to how it was before its first name.
//!
//! Without `yes` each says what goes and what stays, by name and size, and changes
//! nothing; `--lines` says the same as lines for the window. What goes and what stays is
//! `n333_run_std::reset` and `n333_run_std::clear`.

use crate::catalog::say;
use crate::keep::{self, Behind};
use crate::{io_error, life};
use n333_modkit::kept::Place;
use n333_run_std::clear::{self, Fault, Found};
use n333_run_std::{Home, reset};
use std::path::{Path, PathBuf};

/// The words after a command that takes things away.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct Words {
    pub yes: bool,
    /// For the window: each fact on a line of its own.
    pub lines: bool,
    /// The backups go too.
    pub backups: bool,
    /// The home goes too (`uninstall`).
    pub data: bool,
}

impl Words {
    /// Reads `words`, each at most once and of `known` alone.
    pub(crate) fn of(words: &[&str], known: &[&str]) -> Option<Self> {
        let mut w = Self::default();
        for word in words {
            let slot = match *word {
                "--lines" => &mut w.lines,
                "yes" => &mut w.yes,
                "backups" if known.contains(word) => &mut w.backups,
                "data" if known.contains(word) => &mut w.data,
                _ => return None,
            };
            if std::mem::replace(slot, true) {
                return None;
            }
        }
        Some(w)
    }

    /// `why` as the window reads it, else in words.
    pub(crate) fn trouble(self, code: &str, about: &str, words: String) -> String {
        if self.lines { format!("trouble {code} {}", about.replace(['\n', '\r'], " ")).trim_end().to_string() } else { words }
    }
}

pub(crate) fn command(home: &Home, words: &[&str]) -> Result<String, String> {
    let usage = || say("usage", &[]);
    match words {
        ["settings", rest @ ..] => settings(home, Words::of(rest, &[]).ok_or_else(usage)?),
        ["all", rest @ ..] => all(home, Words::of(rest, &["backups"]).ok_or_else(usage)?),
        _ => Err(usage()),
    }
}

/// Goes on emptying a home where that was cut short.
pub(crate) fn go_on(home: &Home) -> Result<(), String> {
    if !clear::pending(&home.dir) {
        return Ok(());
    }
    clear::resume(&home.dir).map(|_| n333_modkit::errln!("{}", say("reset.gone_on", &[]))).map_err(|e| fault(Words::default(), &e))
}

/// Why nothing was emptied, or what stands in the way.
pub(crate) fn fault(w: Words, e: &Fault) -> String {
    match e {
        Fault::Nothing => w.trouble("nothing", "", say("reset.nothing", &[])),
        Fault::NotAHome(p) => w.trouble("not-a-home", &p.display().to_string(), say("reset.not_a_home", &[&p.display().to_string()])),
        Fault::Stuck(p, why) => {
            let p = p.display().to_string();
            w.trouble("stuck", &format!("{p}: {why}"), say("reset.stuck", &[&p, why]))
        }
    }
}

/// `bytes` as 333 Standard writes a size: the binary scale, one decimal (`12.4MB`).
pub(crate) fn size(bytes: u64) -> String {
    let (mut whole, mut rest, mut unit) = (bytes, 0, "B");
    for next in ["KB", "MB", "GB", "TB"] {
        if whole < 1024 {
            break;
        }
        (rest, whole, unit) = (whole % 1024 * 10 / 1024, whole / 1024, next);
    }
    if unit == "B" { format!("{whole}B") } else { format!("{whole}.{rest}{unit}") }
}

/// Windows of what its node saw that the app of this home keeps at first.
fn history(home: &Home) -> u32 {
    if home.dir.join("standard-bundled").is_file() { n333_engine::HISTORY_STANDARD } else { 0 }
}

fn settings(home: &Home, w: Words) -> Result<String, String> {
    let file = home.dir.join("settings");
    if !file.is_file() {
        return Err(w.trouble("nothing", "", say("reset.nothing", &[])));
    }
    let error = |e: std::io::Error| w.trouble("stuck", &format!("{}: {e}", file.display()), io_error(&file, &e));
    let changes = reset::changes(home, history(home)).map_err(error)?;
    // The window's own choices: its language, its brightness, its look.
    let window = home.dir.join("standard");
    if !w.yes {
        if w.lines {
            return Ok(changes.iter().map(|c| format!("change {}\t{}\t{}", c.key, c.now, c.first)).collect::<Vec<_>>().join("\n"));
        }
        if changes.is_empty() && !window.is_file() {
            return Ok(say("reset.settings.same", &[]));
        }
        let shown = |v: &str| if v.is_empty() { say("reset.settings.none", &[]) } else { v.to_string() };
        let mut list: Vec<String> = changes.iter().map(|c| format!("  {}: {} -> {}", c.key, shown(&c.now), shown(&c.first))).collect();
        list.extend(window.is_file().then(|| format!("  {}", say("reset.settings.window", &[]))));
        return Ok(say("reset.settings.ask", &[&list.join("\n")]));
    }
    life::paused(home, || {
        reset::settings(home, history(home)).map_err(error)?;
        let _ = std::fs::remove_file(&window);
        Ok(say("reset.settings.done", &[]))
    })
}

/// What emptying `home` comes to, before it is done.
pub(crate) struct Plan {
    pub found: Found,
    pub names: Vec<Behind>,
}

impl Plan {
    pub(crate) fn of(home: &Home) -> Result<Self, Fault> {
        let mut found = clear::look(&home.dir)?;
        // The history of 333 its user put on another disk is not in the home.
        found.left.extend(outside(home));
        Ok(Self { found, names: keep::behind(home) })
    }

    /// For the window: `folder BYTES PATH`, `name PLACE NAME[ FILE]` and `left PATH`.
    pub(crate) fn lines(&self, home: &Home) -> Vec<String> {
        let mut out = vec![format!("folder {} {}", self.found.size, home.dir.display())];
        for n in &self.names {
            let at = n.files.first().map(|f| format!(" {}", f.display())).unwrap_or_default();
            out.push(format!("name {} {}{at}", n.place.word(), n.name));
        }
        out.extend(self.found.left.iter().map(|p| format!("left {}", p.display())));
        out
    }

    /// The names, each with where its backup is and what becomes of it.
    pub(crate) fn told(&self, w: Words) -> String {
        let one = |n: &Behind| {
            let files: Vec<String> = n.files.iter().map(|f| f.display().to_string()).collect();
            match (n.place, w.backups) {
                (Place::Nowhere, _) => say("reset.name.lost", &[&n.name]),
                (_, true) => say("reset.name.with", &[&n.name]),
                (Place::Computer, false) => say("reset.name.kept", &[&n.name, &files.join(", ")]),
                (Place::Folder, false) => say("reset.name.out", &[&n.name]),
            }
        };
        self.names.iter().map(|n| format!("{}\n", one(n))).collect()
    }

    pub(crate) fn left(&self) -> String {
        self.found.left.iter().map(|p| format!("{}\n", say("reset.left", &[&p.display().to_string()]))).collect()
    }

    /// The files of the backups, when those go too.
    pub(crate) fn backups(&self, w: Words) -> Vec<PathBuf> {
        if w.backups { self.names.iter().flat_map(|n| n.files.clone()).collect() } else { Vec::new() }
    }
}

/// The folder outside the home where its archive keeps the history of 333.
fn outside(home: &Home) -> Option<PathBuf> {
    let dir = home.settings().ok()?.module("archive").into_iter().find(|(k, _)| k == "dir").map(|(_, v)| PathBuf::from(v))?;
    (dir.is_dir() && !dir.starts_with(&home.dir)).then_some(dir)
}

/// Whether a window of 333 Standard is open on `home`: it would write into the home
/// again. The window that asks lets go of it before.
pub(crate) fn window_open(home: &Path) -> bool {
    let held = |f: std::fs::File| matches!(f.try_lock(), Err(std::fs::TryLockError::WouldBlock));
    std::fs::File::open(home.join("standard-window")).is_ok_and(held)
}

fn all(home: &Home, w: Words) -> Result<String, String> {
    let plan = Plan::of(home).map_err(|e| fault(w, &e))?;
    if !w.yes {
        if w.lines {
            return Ok(plan.lines(home).join("\n"));
        }
        let folder = say("reset.folder", &[&home.dir.display().to_string(), &size(plan.found.size)]);
        return Ok(say("reset.all.ask", &[&(plan.told(w) + &folder + "\n" + &plan.left())]));
    }
    if window_open(&home.dir) {
        return Err(w.trouble("window", "", say("reset.window", &[])));
    }
    keep_backups(&plan, w)?;
    stop(home, w)?;
    let left = empty(home, &plan, w)?;
    if w.lines {
        return Ok(left.iter().map(|p| format!("left {}", p.display())).collect::<Vec<_>>().join("\n"));
    }
    Ok(say("reset.all.done", &[]) + "\n" + &shown_left(&left))
}

/// Before anything goes, a backup kept in the home alone is put beside the others.
pub(crate) fn keep_backups(plan: &Plan, w: Words) -> Result<(), String> {
    if w.backups {
        return Ok(());
    }
    plan.names.iter().try_for_each(|n| keep::take_out(n).map_err(|e| w.trouble("backup", &e, say("reset.backup_stuck", &[&e]))))
}

/// Stops the node of `home`; nothing is taken from under one that goes on.
pub(crate) fn stop(home: &Home, w: Words) -> Result<bool, String> {
    let stuck = |e: String| w.trouble("node", &e, say("reset.node", &[&e]));
    let (ran, _) = life::end(home).map_err(stuck)?;
    if life::ask(home, "status").is_some() {
        return Err(stuck(home.dir.display().to_string()));
    }
    Ok(ran)
}

/// Empties `home` as `plan` said; what stays.
pub(crate) fn empty(home: &Home, plan: &Plan, w: Words) -> Result<Vec<PathBuf>, String> {
    let mut left = clear::clear(&home.dir, &plan.backups(w)).map_err(|e| fault(w, &e))?;
    left.extend(plan.found.left.iter().filter(|p| !left.contains(p) && p.exists()).cloned().collect::<Vec<_>>());
    Ok(left)
}

pub(crate) fn shown_left(left: &[PathBuf]) -> String {
    left.iter().map(|p| say("reset.left", &[&p.display().to_string()])).collect::<Vec<_>>().join("\n")
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;
    use n333_crypto::Backup;
    use n333_engine::Local;

    fn home(tag: &str) -> Home {
        let dir = std::env::temp_dir().join(format!("n333-nano-reset-{tag}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        Home::new(std::fs::canonicalize(dir).unwrap())
    }

    /// Makes a name in `home` whose backup is kept in the home itself; the name.
    fn name(home: &Home, seed: u8, place: Place) -> String {
        let backup = Backup::from_bytes([seed; 32]);
        let suite = n333_engine::Switch::suite_at(None, 0);
        let (local, _) = Local::unnamed_from(&backup, 0, 4, suite).named(Some(0)).unwrap();
        home.save_settings(&n333_run_std::Settings::default()).unwrap();
        home.save_identity(local.seed(), &local.inception, local.roots()).unwrap();
        n333_modkit::kept::write(&home.dir, place, &crate::recover::shown(&backup)).unwrap();
        local.id.text()
    }

    #[test]
    fn the_words_are_read_whatever_their_order_and_once() {
        let of = |w: &[&str]| Words::of(w, &["backups"]);
        assert_eq!(of(&["yes", "backups"]), of(&["backups", "yes"]));
        assert_eq!(of(&[]), Some(Words::default()));
        assert!([&["yes", "yes"][..], &["data"], &["please"], &["Yes"]].iter().all(|w| of(w).is_none()));
    }

    #[test]
    fn nothing_goes_before_yes_and_each_name_says_where_its_backup_is() {
        let h = home("plan");
        let (own, away) = (name(&h, 1, Place::Folder), Home::new(h.dir.join("names/1766000000")));
        let other = name(&away, 2, Place::Nowhere);
        std::fs::write(h.dir.join("letter.txt"), "mine").unwrap();
        let said = command(&h, &["all"]).unwrap();
        assert!([&own, &other, "letter.txt"].iter().all(|w| said.contains(*w)), "{said}");
        let lines = command(&h, &["all", "--lines"]).unwrap();
        assert!(lines.contains(&format!("name folder {own}\nname none {other}\nleft {}", h.dir.join("letter.txt").display())), "{lines}");
        assert_eq!(h.identities().unwrap().len(), 1);
        std::fs::remove_dir_all(&h.dir).unwrap();
    }

    #[test]
    fn a_folder_that_is_no_home_or_not_there_is_left_alone() {
        let h = home("wrong");
        std::fs::write(h.dir.join("log"), "mine").unwrap();
        assert_eq!(command(&h, &["all", "--lines", "yes"]), Err(format!("trouble not-a-home {}", h.dir.display())));
        assert!(h.dir.join("log").is_file());
        std::fs::remove_dir_all(&h.dir).unwrap();
        assert_eq!(command(&h, &["all", "--lines", "yes"]), Err("trouble nothing".into()));
        assert!(!h.dir.exists(), "asking makes no home");
    }

    #[test]
    fn a_size_is_said_as_people_say_it() {
        assert_eq!([0, 1023, 1024, 13_000_000, 1_100_000_000].map(size), ["0B", "1023B", "1.0KB", "12.3MB", "1.0GB"]);
    }
}
