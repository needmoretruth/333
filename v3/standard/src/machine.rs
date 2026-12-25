//! What 333 takes of this computer: the memory of the window, the node and each
//! module, and what of the disk is whose; and the files that can go because
//! nothing of the user's is in them ([`Spare`]).
//!
//! Measured on a thread of its own when the window asks ([`measure`]), never by
//! itself. Sizes are rounded to a tenth of a megabyte: a window that shows them
//! is drawn again when they changed to the eye, not every second.

use crate::link::Snapshot;
use crate::status::Status;
use n333_modkit::manifest::newer;
use n333_modkit::{Registry, TRANSPORTS, update};
use std::collections::{BTreeMap, HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::Duration;
use sysinfo::{Disks, ProcessRefreshKind, ProcessesToUpdate, System};

/// What the disk is used for, in the order the window lists equal ones.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Part {
    /// The installed app: its window, node, modules and what they need.
    App,
    /// The names of this home, their backups and their own prayers.
    Own,
    /// What the node keeps of other names (its journal).
    Others,
    /// The archive.
    Archive,
    /// Letters, this node's and those it carries.
    Letters,
    /// Installers kept to hand on.
    Share,
    /// Newer versions, and those kept to go back to.
    Updates,
    /// The modules' programs in this home.
    Modules,
    /// The plugins.
    Plugins,
    /// What the node and the modules wrote of their work.
    Logs,
    /// Settings, Tor's files and the rest.
    Rest,
}

impl Part {
    /// Every part.
    pub const ALL: [Self; 11] =
        [Self::App, Self::Own, Self::Others, Self::Archive, Self::Letters, Self::Share, Self::Updates, Self::Modules, Self::Plugins, Self::Logs, Self::Rest];

    /// Its catalogue key; the sentence under it is `<key>.about`.
    #[must_use]
    pub const fn key(self) -> &'static str {
        match self {
            Self::App => "machine.disk.app",
            Self::Own => "machine.disk.own",
            Self::Others => "machine.disk.others",
            Self::Archive => "machine.disk.archive",
            Self::Letters => "machine.disk.letters",
            Self::Share => "machine.disk.share",
            Self::Updates => "machine.disk.updates",
            Self::Modules => "machine.disk.modules",
            Self::Plugins => "machine.disk.plugins",
            Self::Logs => "machine.disk.logs",
            Self::Rest => "machine.disk.rest",
        }
    }

    /// What the file at `path`, from the home on, is for.
    fn of(path: &Path) -> Self {
        let words: Vec<String> = path.iter().map(|w| w.to_string_lossy().into_owned()).collect();
        let words: Vec<&str> = words.iter().map(String::as_str).collect();
        // A name put away is laid out as a home of its own (`crate::away`).
        let words = match words.as_slice() {
            ["names", _, rest @ ..] if !rest.is_empty() => rest,
            w => w,
        };
        match words {
            ["identities" | "prayers" | "backup" | "naming" | "offline" | "computers" | "removed-nodes", ..] | ["modules", "offline", ..] => Self::Own,
            ["journal", ..] => Self::Others,
            ["archive", ..] | ["modules", "archive", ..] => Self::Archive,
            ["modules", "mail", ..] => Self::Letters,
            ["modules", "share", ..] => Self::Share,
            ["modules", "update" | "staged" | "previous" | ".download", ..] => Self::Updates,
            ["plugins", ..] => Self::Plugins,
            ["log" | "log.old"] => Self::Logs,
            ["modules", file] if file.ends_with(".log") || file.ends_with(".log.old") => Self::Logs,
            ["modules", file] if file.starts_with(n333_modkit::PROGRAM_PREFIX) => Self::Modules,
            _ => Self::Rest,
        }
    }
}

/// Files that can go: 333 does without them, and nothing of the user's is in them.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Spare {
    /// The version of each module before its last update.
    Modules,
    /// The installer of the version before this one.
    Version,
    /// The older half of each log.
    Logs,
    /// What a download cut short left.
    Downloads,
}

impl Spare {
    /// Every kind.
    pub const ALL: [Self; 4] = [Self::Modules, Self::Version, Self::Logs, Self::Downloads];

    /// Its catalogue key; what goes with it is `<key>.about`.
    #[must_use]
    pub const fn key(self) -> &'static str {
        match self {
            Self::Modules => "machine.spare.modules",
            Self::Version => "machine.spare.version",
            Self::Logs => "machine.spare.logs",
            Self::Downloads => "machine.spare.downloads",
        }
    }

    /// The files and folders of this kind in `home`, run by the app `version`.
    fn files(self, home: &Path, version: &str) -> Vec<PathBuf> {
        let reg = Registry::of_home(home);
        match self {
            // A Tor module stays: a home that keeps to Tor could not fetch it again.
            Self::Modules => {
                let prev = reg.previous();
                let kept = prev.modules().unwrap_or_default();
                kept.iter().filter(|m| !TRANSPORTS.contains(&m.name.as_str())).map(|m| prev.program(&m.name)).filter(|p| p.is_file()).collect()
            }
            Self::Version => update::kept(home).into_iter().filter(|v| newer(version, v)).map(|v| update::version_dir(home, &v)).collect(),
            // Only the file nobody writes to any more.
            Self::Logs => {
                let modules = std::fs::read_dir(&reg.dir).into_iter().flatten().flatten().map(|e| e.path());
                let old = |p: &PathBuf| p.is_file() && p.file_name().is_some_and(|n| n.to_string_lossy().ends_with("log.old"));
                modules.chain([home.join("log.old")]).filter(old).collect()
            }
            // One written to within the hour may still be coming in.
            Self::Downloads => {
                let dir = reg.dir.join(".download");
                let of = |d: &Path| std::fs::read_dir(d).into_iter().flatten().flatten().map(|e| e.path()).collect::<Vec<_>>();
                of(&dir).into_iter().filter(|p| idle(p) > Duration::from_secs(3600)).collect()
            }
        }
    }

    /// Deletes them.
    ///
    /// # Errors
    /// When one could not be deleted; the others are.
    pub fn clear(self, home: &Path, version: &str) -> std::io::Result<()> {
        let mut out = Ok(());
        for p in self.files(home, version) {
            let gone = if p.is_dir() { std::fs::remove_dir_all(&p) } else { std::fs::remove_file(&p) };
            // The list of the kept versions names only what is there.
            if self == Self::Modules
                && gone.is_ok()
                && let Some(name) = p.file_stem().and_then(|n| n.to_str()?.strip_prefix(n333_modkit::PROGRAM_PREFIX))
            {
                let _ = Registry::of_home(home).previous().forget(name);
            }
            out = out.and(gone);
        }
        out
    }
}

/// How long ago `path` was last written.
fn idle(path: &Path) -> Duration {
    std::fs::metadata(path).and_then(|m| m.modified()).ok().and_then(|t| t.elapsed().ok()).unwrap_or_default()
}

/// What 333 takes of this computer now.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Machine {
    /// The memory of the window and what it started, in bytes.
    pub app: u64,
    /// The node's; `None` while it does not run, or does not say which it is.
    pub node: Option<u64>,
    /// Each running module's, by name.
    pub modules: Vec<(String, u64)>,
    /// All the memory this computer has.
    pub memory: u64,
    /// The disk by what it is for, the most first; nothing that takes none.
    pub disk: Vec<(Part, u64)>,
    /// What is free on the home's disk, when the system says.
    pub free: Option<u64>,
    /// What can go, and how much.
    pub spare: Vec<(Spare, u64)>,
}

impl Machine {
    /// The memory of all of it.
    #[must_use]
    pub fn uses(&self) -> u64 {
        self.app + self.node.unwrap_or(0) + self.modules.iter().map(|m| m.1).sum::<u64>()
    }

    /// The disk of all of it.
    #[must_use]
    pub fn fills(&self) -> u64 {
        self.disk.iter().map(|d| d.1).sum()
    }
}

/// `n` to a tenth of a megabyte; less than that as it is, to a kilobyte.
const fn rounded(n: u64) -> u64 {
    const TENTH: u64 = 1024 * 1024 / 10;
    if n < TENTH { n.next_multiple_of(1024) } else { (n + TENTH / 2) / TENTH * TENTH }
}

/// The memory of each process of `roots`, with those of its children that are no
/// root themselves. `all`: each process, the one that started it, its memory.
fn grouped(all: &HashMap<u32, (Option<u32>, u64)>, roots: &[u32]) -> Vec<u64> {
    let mut out = vec![0; roots.len()];
    for (pid, (_, memory)) in all {
        let (mut at, mut seen) = (Some(*pid), HashSet::new());
        while let Some(p) = at.filter(|p| seen.insert(*p)) {
            if let Some(sum) = roots.iter().position(|r| *r == p).and_then(|i| out.get_mut(i)) {
                *sum += memory;
                break;
            }
            at = all.get(&p).and_then(|(up, _)| *up);
        }
    }
    out
}

/// The files under `dir`, each with its size; links are not followed.
fn walk(dir: &Path, each: &mut dyn FnMut(&Path, u64)) {
    for e in std::fs::read_dir(dir).into_iter().flatten().flatten() {
        let Ok(kind) = e.file_type() else { continue };
        if kind.is_dir() {
            walk(&e.path(), each);
        } else if kind.is_file()
            && let Ok(m) = e.metadata()
        {
            each(&e.path(), m.len());
        }
    }
}

fn size(path: &Path) -> u64 {
    let mut sum = std::fs::metadata(path).ok().filter(std::fs::Metadata::is_file).map_or(0, |m| m.len());
    walk(path, &mut |_, n| sum += n);
    sum
}

/// What is free where `path` is.
fn free(path: &Path) -> Option<u64> {
    let path = n333_modkit::os::resolved(path);
    let disks = Disks::new_with_refreshed_list();
    let on = disks.list().iter().filter(|d| path.starts_with(d.mount_point()));
    on.max_by_key(|d| d.mount_point().as_os_str().len()).map(|d| d.available_space()).filter(|f| *f > 0)
}

/// Kinds of files, each with its bytes.
type Sizes<T> = Vec<(T, u64)>;

/// Measures the disk of `home`, run by the app `version` whose node is `nano`.
fn disk(home: &Path, nano: &Path, version: &str) -> (Sizes<Part>, Sizes<Spare>) {
    let mut parts: BTreeMap<Part, u64> = BTreeMap::new();
    walk(home, &mut |path, n| *parts.entry(Part::of(path.strip_prefix(home).unwrap_or(path))).or_default() += n);
    if let Some(app) = n333_modkit::app::App::of(nano) {
        let all: u64 = app.pieces(&n333_modkit::target_here()).iter().filter_map(|p| std::fs::metadata(&p.from).ok()).map(|m| m.len()).sum();
        *parts.entry(Part::App).or_default() += all;
    }
    let mut parts: Vec<(Part, u64)> = parts.into_iter().filter(|(_, n)| *n > 0).map(|(p, n)| (p, rounded(n))).collect();
    parts.sort_by_key(|(p, n)| (*p == Part::Rest, std::cmp::Reverse(*n), *p));
    let spare = Spare::ALL.map(|s| (s, rounded(s.files(home, version).iter().map(|f| size(f)).sum())));
    (parts, spare.into_iter().filter(|(_, n)| *n > 0).collect())
}

/// Measures all of it; `status` is what the node last said.
#[must_use]
pub fn look(home: &Path, nano: &Path, version: &str, status: Option<&Status>) -> Machine {
    let mut system = System::new();
    system.refresh_memory();
    system.refresh_processes_specifics(ProcessesToUpdate::All, true, ProcessRefreshKind::nothing().with_memory().without_tasks());
    let all = system.processes().iter().map(|(pid, p)| (pid.as_u32(), (p.parent().map(sysinfo::Pid::as_u32), p.memory()))).collect();
    let named = status.map(|s| s.modules.iter().filter_map(|m| Some((m.name.clone(), m.pid?))).collect::<Vec<_>>()).unwrap_or_default();
    let node = status.and_then(|s| s.process);
    let mut roots = vec![std::process::id()];
    roots.extend(node);
    roots.extend(named.iter().map(|m| m.1));
    let mut uses = grouped(&all, &roots).into_iter().map(rounded);
    let app = uses.next().unwrap_or(0);
    let node = node.and_then(|_| uses.next()).filter(|n| *n > 0);
    let modules = named.into_iter().map(|m| m.0).zip(uses).filter(|(_, n)| *n > 0).collect();
    let (disk, spare) = disk(home, nano, version);
    // To a whole gigabyte: what other programs write is not 333's to show.
    let free = free(home).map(|f| f / (1 << 30) * (1 << 30)).filter(|f| *f > 0);
    Machine { app, node, modules, memory: system.total_memory(), disk, free, spare }
}

/// What the window asks of this computer.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Ask {
    /// Measure it.
    Look,
    /// Delete these files, then measure.
    Clear(Spare),
}

/// Does what was asked on a thread of its own, one at a time, and leaves the
/// measure in the snapshot.
pub fn start(ask: Ask, home: PathBuf, nano: PathBuf, shared: &Arc<Mutex<Snapshot>>, done: Arc<dyn Fn() + Send + Sync>) {
    static BUSY: Mutex<()> = Mutex::new(());
    let shared = Arc::clone(shared);
    std::thread::spawn(move || {
        // A look asked for while another runs is answered by that one.
        let held = match ask {
            Ask::Look => BUSY.try_lock().ok(),
            Ask::Clear(_) => Some(BUSY.lock().unwrap_or_else(PoisonError::into_inner)),
        };
        if held.is_none() {
            return;
        }
        let version = env!("CARGO_PKG_VERSION");
        let trouble = match ask {
            Ask::Clear(s) => s.clear(&home, version).err().map(|e| e.to_string()),
            Ask::Look => None,
        };
        let status = shared.lock().unwrap_or_else(PoisonError::into_inner).status.clone();
        let now = look(&home, &nano, version, status.as_ref());
        let mut s = shared.lock().unwrap_or_else(PoisonError::into_inner);
        if trouble.is_some() {
            s.problem = trouble;
        }
        s.machine = Some(Arc::new(now));
        drop(s);
        done();
    });
}

#[cfg(test)]
#[allow(clippy::unwrap_used, reason = "tests")]
mod tests {
    use super::*;

    fn lay(root: &Path, files: &[(&str, usize)]) {
        for (f, n) in files {
            let p = root.join(f);
            std::fs::create_dir_all(p.parent().unwrap()).unwrap();
            std::fs::write(p, vec![b'x'; *n]).unwrap();
        }
    }

    #[test]
    fn a_child_is_counted_with_the_nearest_of_the_ones_asked_for() {
        // The window (1) started the node (2), which runs a module (3) with a bridge
        // program (4); 5 is somebody else's, 6 and 7 started each other.
        let all =
            HashMap::from([(1, (None, 100)), (2, (Some(1), 20)), (3, (Some(2), 7)), (4, (Some(3), 3)), (5, (None, 999)), (6, (Some(7), 1)), (7, (Some(6), 1))]);
        assert_eq!(grouped(&all, &[1, 2, 3]), [100, 20, 10]);
        assert_eq!(grouped(&all, &[1]), [130]);
    }

    #[test]
    fn each_file_of_a_home_has_its_part() {
        let of = |p: &str| Part::of(Path::new(p));
        assert_eq!((of("identities/0/seed"), of("prayers"), of("journal/a")), (Part::Own, Part::Own, Part::Others));
        assert_eq!((of("archive/x/y"), of("modules/mail/in"), of("log.old")), (Part::Archive, Part::Letters, Part::Logs));
        assert_eq!((of("modules/arti.log"), of("modules/arti.log.old")), (Part::Logs, Part::Logs));
        assert_eq!((of("modules/333-mod-arti"), of("modules/previous/333-mod-arti")), (Part::Modules, Part::Updates));
        assert_eq!((of("modules/arti/state/dir"), of("settings")), (Part::Rest, Part::Rest));
        // A name put away keeps its own prayers and what it held of others.
        assert_eq!((of("names/17/journal/a"), of("names/17/identities/0")), (Part::Others, Part::Own));
    }

    #[test]
    fn what_can_go_goes_and_the_rest_stays() {
        let home = std::env::temp_dir().join(format!("n333-machine-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&home);
        let mb = 1_500_000;
        lay(&home, &[("log", mb), ("log.old", mb), ("modules/meet.log.old", mb), ("identities/0", 10), ("journal/a", mb), ("modules/.download/x", mb)]);
        let sum = |m: &[(Spare, u64)], s: Spare| m.iter().find(|x| x.0 == s).map_or(0, |x| x.1);
        let (parts, spare) = disk(&home, Path::new("/nowhere/333-nano"), "1.0.0");
        assert_eq!(parts.first().map(|p| p.0), Some(Part::Logs), "{parts:?}");
        assert!(sum(&spare, Spare::Logs) > 2_800_000, "{spare:?}");
        assert_eq!(sum(&spare, Spare::Downloads), 0, "it may still be coming in");
        for s in Spare::ALL {
            s.clear(&home, "1.0.0").unwrap();
        }
        let left = |p: &str| home.join(p).exists();
        assert!(left("log") && left("identities/0") && left("journal/a") && left("modules/.download/x"));
        assert!(!left("log.old") && !left("modules/meet.log.old"));
        assert!(disk(&home, Path::new("/nowhere/333-nano"), "1.0.0").1.is_empty());
        let _ = std::fs::remove_dir_all(&home);
    }

    #[test]
    fn this_process_is_measured() {
        let m = look(Path::new("/nowhere"), Path::new("/nowhere/333-nano"), "1.0.0", None);
        assert!(m.app > 1_000_000 && m.memory > m.app && m.node.is_none(), "{m:?}");
    }
}
