//! Emptying a home: what 333 made in it goes, what a person put there stays, and
//! nothing outside it is touched (`333-nano reset all`, and `uninstall data`).
//!
//! Every name is told apart by the list below ([`belongs`]): a file whose name 333 never
//! gives is somebody's own, is left and is said to be. A link is removed itself and never
//! followed. A folder that is no home, or that holds the user's own folder, is refused.
//!
//! The file `clearing` in the home is written first and goes last. Whoever finds it, a
//! node or the window, goes on emptying the home before anything else, so a computer
//! that went off in the middle never runs half a home:
//!
//! ```text
//! clearing 1
//! backup /home/sun/333-backups/333ab....txt     one line for each backup that goes with it
//! ```

use n333_modkit::{PROGRAM_PREFIX, kept, os, valid_name, way};
use std::collections::BTreeSet;
use std::fs;
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

/// The file in a home that is being emptied.
pub const MARK: &str = "clearing";
const FIRST_LINE: &str = "clearing 1";
/// How long a file still in use is tried again: Windows keeps one of a program that
/// just ended for a moment.
const BUSY: Duration = Duration::from_secs(8);

/// Why a home is not emptied.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Fault {
    /// There is no such folder.
    Nothing,
    /// The folder is not one 333 made, or holds the user's own folder.
    NotAHome(PathBuf),
    /// This could not be read or removed, and why.
    Stuck(PathBuf, String),
}

/// What is in a home.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Found {
    /// What 333 made, in the order it goes: files, links and whole folders.
    pub ours: Vec<PathBuf>,
    /// The folders those were in, the innermost first: each goes once it is empty.
    pub folders: Vec<PathBuf>,
    /// What 333 did not make, and stays.
    pub left: Vec<PathBuf>,
    /// The bytes of what goes.
    pub size: u64,
}

/// What an entry of a home is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum What {
    /// A file (a socket, a pipe) of 333.
    File,
    /// A folder of 333 with all that is in it.
    Whole,
    /// A folder of 333 a person may have put something in.
    In(Folder),
    /// Not of 333.
    Other,
}

/// A folder looked into name by name.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Folder {
    Home,
    Identities,
    Journal,
    Archive,
    Modules,
    Plugins,
    Names,
    Removed,
}

fn digits(s: &str) -> bool {
    !s.is_empty() && s.bytes().all(|b| b.is_ascii_digit())
}

/// `name` without the endings a file has while it is written.
fn settled(name: &str) -> &str {
    [".new", ".next", ".tmp", ".part"].iter().find_map(|e| name.strip_suffix(e)).unwrap_or(name)
}

/// What the entry `name` of a folder is; `known` has the modules of this home.
#[allow(clippy::too_many_lines, reason = "one arm for each folder")]
fn belongs(folder: Folder, name: &str, known: &BTreeSet<String>) -> What {
    let file = |ours: bool| if ours { What::File } else { What::Other };
    let base = settled(name);
    match folder {
        Folder::Home => match name {
            "identities" => What::In(Folder::Identities),
            "journal" => What::In(Folder::Journal),
            "archive" => What::In(Folder::Archive),
            "modules" => What::In(Folder::Modules),
            "plugins" => What::In(Folder::Plugins),
            "names" => What::In(Folder::Names),
            "removed-nodes" => What::In(Folder::Removed),
            // What an archive offers others, and the one before while a new one is put there.
            "snapshot" => What::Whole,
            _ if ["snapshot.new-", "snapshot.old-"].iter().any(|p| name.strip_prefix(p).is_some_and(digits)) => What::Whole,
            _ => file(
                ["settings", "backup", "way", "kill-switch", "prayers", "contacts", "log", "look-opening", MARK].contains(&base)
                    || ["log.old", "control.sock", "naming", "naming.stop", "standard"].contains(&name)
                    || name.starts_with("standard-")
                    || ["standard.out", "standard.err"].contains(&name)
                    || (name.starts_with("333-nano") && name.ends_with(".task.xml")),
            ),
        },
        Folder::Identities => file(
            [".bridges-new", ".bridges", ".new"].iter().find_map(|e| name.strip_suffix(e)).is_none_or(digits) && name.starts_with(|c: char| c.is_ascii_digit()),
        ),
        Folder::Journal => {
            let log = |s: &str| {
                ["inception", "address", "batch", "equivocation", "rotation", "crossing"].contains(&s) || s.strip_prefix("leaves-").is_some_and(digits)
            };
            if name == "values" { What::Whole } else { file(base.strip_suffix(".log").is_some_and(log)) }
        }
        Folder::Archive => {
            let part = |s: &str| {
                ["chain", "documents", "identities", "values"].contains(&s) || ["on-", "half-", "open-"].iter().any(|p| s.strip_prefix(p).is_some_and(digits))
            };
            match name {
                "snapshot" | "taking" | "incoming" => What::Whole,
                _ => file(["manifest", "uploaded", "offer", "s3-key"].contains(&base) || base.strip_suffix(".zst").is_some_and(part)),
            }
        }
        Folder::Modules => match name {
            "previous" | "staged" | ".download" => What::Whole,
            _ if ["installed", "sources", "seen", "off"].contains(&base) || name.starts_with(PROGRAM_PREFIX) => What::File,
            _ if known.contains(name) => What::Whole,
            _ => file([".log.old", ".log"].iter().find_map(|e| name.strip_suffix(e)).is_some_and(valid_name)),
        },
        Folder::Plugins => match name {
            "file" | "open" | "data" | "offers" | "look" | "before" => What::Whole,
            _ => file(["list.toml", "record.toml", "updates.toml", "told.toml", "opening", "lock", "key"].contains(&base)),
        },
        Folder::Names => match name {
            _ if name.split('-').all(digits) => What::In(Folder::Home),
            "unmade" => What::In(Folder::Home),
            _ => file(["moving", "before"].contains(&base)),
        },
        Folder::Removed => file(name.strip_suffix(".bridges").unwrap_or(name).starts_with("333")),
    }
}

/// The modules whose folder in `modules/` is 333's: every one 333 ships, and those
/// this home added.
fn modules(dir: &Path) -> BTreeSet<String> {
    let mut all: BTreeSet<String> = ["archive", "arti", "esp32", "mail", "meet", "share", "tor", "update"].map(String::from).into();
    for list in ["installed", "off"] {
        let text = fs::read_to_string(dir.join(list)).unwrap_or_default();
        all.extend(text.lines().filter_map(|l| l.split(' ').nth(1)).filter(|n| valid_name(n)).map(String::from));
    }
    // One that was removed left its log or its earlier program.
    for e in fs::read_dir(dir).into_iter().flatten().flatten() {
        let name = e.file_name().to_string_lossy().into_owned();
        let stem = name.strip_prefix(PROGRAM_PREFIX).and_then(|n| n.split('-').next()).or_else(|| name.strip_suffix(".log"));
        all.extend(stem.filter(|n| valid_name(n)).map(String::from));
    }
    all
}

/// The bytes of `path` and all in it, no link followed.
fn size(path: &Path) -> u64 {
    match fs::symlink_metadata(path) {
        Ok(m) if m.is_dir() => fs::read_dir(path).into_iter().flatten().flatten().map(|e| size(&e.path())).sum(),
        Ok(m) if m.is_file() => m.len(),
        _ => 0,
    }
}

fn stuck(path: &Path) -> impl Fn(io::Error) -> Fault + '_ {
    move |e| Fault::Stuck(path.to_path_buf(), e.to_string())
}

fn walk(folder: Folder, dir: &Path, found: &mut Found) -> Result<(), Fault> {
    let known = if folder == Folder::Modules { modules(dir) } else { BTreeSet::new() };
    let mut all: Vec<PathBuf> = fs::read_dir(dir).map_err(stuck(dir))?.flatten().map(|e| e.path()).collect();
    // Folders first: what `modules/installed` names is known by it as long as it is
    // there. How the home connects goes last, so half a home never reads as one that
    // goes directly.
    let name = |p: &Path| p.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
    let last = |p: &Path| match name(p).as_str() {
        MARK => 4,
        way::FILE | way::KILL_SWITCH => 3,
        "settings" => 2,
        _ => 1,
    };
    let is_dir = |p: &Path| fs::symlink_metadata(p).is_ok_and(|m| m.is_dir());
    all.sort_by_cached_key(|p| (if is_dir(p) { 0 } else { last(p) }, p.clone()));
    for path in all {
        let what = belongs(folder, &name(&path), &known);
        // Gone since: the window and the node may both go on emptying one home.
        let Ok(m) = fs::symlink_metadata(&path) else { continue };
        if what != What::Other && m.is_symlink() {
            // The link is 333's by its name; where it leads is somebody's own.
            found.left.extend(fs::canonicalize(&path).map(os::plain));
            found.ours.push(path);
            continue;
        }
        match what {
            What::File if !m.is_dir() => found.ours.push(path),
            What::Whole if m.is_dir() => found.ours.push(path),
            What::In(f) if m.is_dir() => {
                walk(f, &path, found)?;
                found.folders.push(path);
            }
            _ => found.left.push(path),
        }
    }
    Ok(())
}

/// Whether `dir` has something only a home has.
fn marked(dir: &Path) -> bool {
    let first = |file: &str, word: &str| fs::read_to_string(dir.join(file)).is_ok_and(|t| t.lines().any(|l| l.split(' ').next() == Some(word)));
    let numbered = || fs::read_dir(dir.join("identities")).is_ok_and(|mut r| r.any(|e| e.is_ok_and(|e| digits(&e.file_name().to_string_lossy()))));
    first(MARK, "clearing") || first("settings", "net") || numbered() || way::recorded(dir) || dir.join("standard-window").is_file()
}

/// The home at `home` with its links resolved, when it is one to empty.
fn checked(home: &Path) -> Result<PathBuf, Fault> {
    let not = || Fault::NotAHome(home.to_path_buf());
    if !home.is_absolute() {
        return Err(not());
    }
    let real = match fs::canonicalize(home) {
        Ok(p) => p,
        Err(e) if e.kind() == io::ErrorKind::NotFound => return Err(Fault::Nothing),
        Err(e) => return Err(stuck(home)(e)),
    };
    let own = [os::user_home(), kept::dir()].into_iter().flatten().filter_map(|p| fs::canonicalize(p).ok());
    if !real.is_dir() || real.parent().is_none() || own.into_iter().any(|p| p.starts_with(&real)) || !marked(&real) {
        return Err(not());
    }
    Ok(os::plain(real))
}

/// What emptying `home` takes and leaves. Changes nothing.
///
/// # Errors
/// When it is no home, or cannot be read.
pub fn look(home: &Path) -> Result<Found, Fault> {
    let real = checked(home)?;
    let mut found = Found::default();
    walk(Folder::Home, &real, &mut found)?;
    found.size = found.ours.iter().map(|p| size(p)).sum();
    Ok(found)
}

/// Whether `home` was being emptied when that was cut short.
#[must_use]
pub fn pending(home: &Path) -> bool {
    fs::symlink_metadata(home.join(MARK)).is_ok()
}

/// The backups the mark of `home` names.
fn named(home: &Path) -> Vec<PathBuf> {
    let text = fs::read_to_string(home.join(MARK)).unwrap_or_default();
    text.lines().filter_map(|l| l.strip_prefix("backup ")).map(PathBuf::from).collect()
}

/// Whether `file` is a backup 333 saved: a small file in its folder that holds one.
fn a_backup(file: &Path) -> bool {
    let there = kept::dir().and_then(|d| fs::canonicalize(d).ok()).is_some_and(|d| file.parent().and_then(|p| fs::canonicalize(p).ok()) == Some(d));
    there && fs::symlink_metadata(file).is_ok_and(|m| m.is_file() && m.len() <= 4096) && fs::read_to_string(file).is_ok_and(|t| t.contains("333backup1"))
}

/// Removes `path`: a whole folder, or a file or link itself.
fn remove(path: &Path) -> Result<(), Fault> {
    let until = Instant::now() + BUSY;
    loop {
        let done = match fs::symlink_metadata(path) {
            Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(()),
            Err(e) => Err(e),
            Ok(m) if m.is_dir() => fs::remove_dir_all(path),
            // Windows removes a link to a folder as a folder.
            Ok(m) => fs::remove_file(path).or_else(|e| if m.is_symlink() { fs::remove_dir(path) } else { Err(e) }),
        };
        match done {
            Ok(()) => return Ok(()),
            Err(_) if cfg!(windows) && Instant::now() < until => std::thread::sleep(Duration::from_millis(200)),
            Err(e) => return Err(stuck(path)(e)),
        }
    }
}

/// Empties `home`, and removes these `backups` of its names with it; what was left in it.
/// Its node is to be stopped before. Cut short, or stopped by an error, it is gone on with
/// by [`resume`].
///
/// # Errors
/// When it is no home, or something in it cannot be removed: the rest is gone then.
pub fn clear(home: &Path, backups: &[PathBuf]) -> Result<Vec<PathBuf>, Fault> {
    let real = checked(home)?;
    let mark = real.join(MARK);
    let mut text = format!("{FIRST_LINE}\n");
    for b in backups.iter().filter(|b| a_backup(b)) {
        text.push_str(&format!("backup {}\n", b.display()));
    }
    let next = real.join(format!("{MARK}.new"));
    let mut f = fs::File::create(&next).map_err(stuck(&next))?;
    f.write_all(text.as_bytes()).and_then(|()| f.sync_all()).map_err(stuck(&next))?;
    drop(f);
    fs::rename(&next, &mark).map_err(stuck(&mark))?;
    resume(home)
}

/// Goes on emptying a home where that was cut short; what was left in it.
///
/// # Errors
/// As [`clear`].
pub fn resume(home: &Path) -> Result<Vec<PathBuf>, Fault> {
    let real = checked(home)?;
    let mark = real.join(MARK);
    let mut found = Found::default();
    walk(Folder::Home, &real, &mut found)?;
    let mut failed = None;
    for path in found.ours.iter().filter(|p| **p != mark) {
        if let Err(e) = remove(path) {
            failed.get_or_insert(e);
        }
    }
    for backup in named(&real).iter().filter(|b| a_backup(b)) {
        if let Err(e) = remove(backup) {
            failed.get_or_insert(e);
        }
    }
    for folder in &found.folders {
        let _ = fs::remove_dir(folder);
    }
    if let Some(e) = failed {
        return Err(e);
    }
    if let Some(d) = kept::dir().filter(|_| !named(&real).is_empty()) {
        // Only when it was the last.
        let _ = fs::remove_dir(d);
    }
    remove(&mark)?;
    // The folder itself, unless its user made it a link to somewhere of their own.
    if fs::symlink_metadata(home).is_ok_and(|m| m.is_dir()) {
        let _ = fs::remove_dir(home);
    }
    found.left.retain(|p| fs::symlink_metadata(p).is_ok());
    Ok(found.left)
}

#[cfg(test)]
#[path = "clear_tests.rs"]
mod tests;
