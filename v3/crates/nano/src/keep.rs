//! Keeping the backup of the home's identity so its owner can see it again
//! (`333-nano backup`), where the owner chooses: a file of its own on this
//! computer (the default), the node's folder, or nowhere (spec/stable.md 4.1).
//!
//! The file is `333-backups/NAME.txt` in the user's home folder, for that user
//! to read only, the same on every system (`n333_modkit::kept`). It is not in
//! the node's folder, so somebody who copies that folder has a node of the name
//! and not the backup that moves or retires it, and deleting the folder leaves
//! what `restore` needs. Where it cannot be written, the default is the node's
//! folder: a backup its owner can find again is what keeps a name from being
//! lost.
//!
//! One backup stands behind every node of an identity and every name a move or
//! a crossing gives it, so what is kept stays right through `rotate`,
//! `restore` and `retire`. The files are looked through by what is in them, so
//! one the user renamed, or another node of the name wrote, is found too.

use crate::catalog::say;
use crate::recover::{ask_line, shown};
use crate::{io_error, recover};
use n333_crypto::{Backup, SecretKey};
use n333_engine::Sought;
use n333_modkit::kept::{self, Place};
use n333_modkit::os;
use n333_run_std::{Home, open};
use n333_wire::{Identity, Inception, NameFault, parse_backup};
use std::path::{Path, PathBuf};

/// The end of the file name of a retired name's backup, which `restore` cannot
/// run again and is not offered.
const RETIRED: &str = "-retired";

/// More than a file of a backup holds; anything longer is something else.
const LONGEST: u64 = 4096;

/// What keeps a home's backup.
pub(crate) struct Keeper<'a> {
    pub home: &'a Home,
    /// The folder of the files outside the home, or why there is none.
    pub dir: Result<PathBuf, String>,
}

/// Whether this program runs in a container, whose files outside a mounted
/// folder go with it.
fn in_container() -> bool {
    ["/.dockerenv", "/run/.containerenv"].iter().any(|p| Path::new(p).exists())
        || ["container", "KUBERNETES_SERVICE_HOST"].iter().any(|v| std::env::var_os(v).is_some())
}

/// The folder a backup of `home` is saved in. The lab has none: its homes are
/// thrown away, and it runs on people's computers.
fn outside(home: &Home) -> Result<PathBuf, String> {
    let dir = kept::dir().filter(|_| !cfg!(feature = "lab")).ok_or_else(|| say("backup.why_no_home", &[]))?;
    // A node's folder in the user's home folder lasts as long as that does.
    let beside = dir.parent().is_some_and(|h| os::resolved(&home.dir).starts_with(os::resolved(h)));
    if in_container() && !beside { Err(say("backup.why_container", &[])) } else { Ok(dir) }
}

fn same(a: &Backup, b: &Backup) -> bool {
    a.as_bytes() == b.as_bytes()
}

fn read(text: &str) -> Option<Backup> {
    parse_backup(text).map(Backup::from_bytes)
}

fn text_of(path: &Path) -> Option<String> {
    std::fs::metadata(path).ok().filter(|m| m.is_file() && m.len() <= LONGEST)?;
    std::fs::read_to_string(path).ok()
}

/// The backup in the file at `path`: the line that starts with `333backup1`,
/// whatever its owner wrote around it.
fn saved(path: &Path) -> Option<Backup> {
    let text = text_of(path)?;
    read(text.get(text.find("333backup1")?..)?.lines().next()?)
}

fn stem(path: &Path) -> &str {
    path.file_stem().and_then(|s| s.to_str()).unwrap_or_default()
}

/// The name whose backup the file at `path` is: what the file is called, or
/// what it says when its owner called it something else. A backup whose name is
/// nowhere to read is called what its file is, so that it is offered too.
fn name_of(path: &Path) -> String {
    let name = |w: &str| Identity::parse(w).map(|i| i.text());
    name(stem(path)).or_else(|| text_of(path)?.split_whitespace().find_map(|w| name(w.trim_end_matches('.')))).unwrap_or_else(|| stem(path).into())
}

fn fits(b: &Backup, inc: &Inception) -> bool {
    Sought::of(b).owner(inc).is_some()
}

impl<'a> Keeper<'a> {
    pub(crate) fn of(home: &'a Home) -> Self {
        Self { home, dir: outside(home) }
    }

    /// Every backup saved on this computer, by path.
    fn files(&self) -> Vec<(PathBuf, Backup)> {
        let Some(all) = self.dir.as_ref().ok().and_then(|d| std::fs::read_dir(d).ok()) else { return Vec::new() };
        let mut found: Vec<_> = all.flatten().map(|e| e.path()).filter_map(|p| saved(&p).map(|b| (p, b))).collect();
        found.sort_by(|a, b| a.0.cmp(&b.0));
        found
    }

    fn record(&self, place: Place, line: &str) -> Result<(), String> {
        kept::write(&self.home.dir, place, line).map_err(|e| io_error(&self.home.dir.join(kept::FILE), &e))
    }

    /// The backup this home keeps, when it is the one behind `inc`.
    pub(crate) fn fitting(&self, inc: &Inception) -> Option<Backup> {
        let (place, line) = kept::read(&self.home.dir)?;
        match place {
            Place::Nowhere => None,
            Place::Folder => read(&line).filter(|b| fits(b, inc)),
            Place::Computer => saved(Path::new(&line)).filter(|b| fits(b, inc)).or_else(|| {
                // Renamed, or on a computer where the user is called otherwise.
                let (at, b) = self.files().into_iter().find(|(_, b)| fits(b, inc))?;
                let _ = self.record(Place::Computer, &at.to_string_lossy());
                Some(b)
            }),
        }
    }

    /// Keeps `backup`, of the identity named `name`, where `want` says; with
    /// nothing said, in a file of its own, or in the folder where that cannot
    /// be written. Only then does it leave where it was. Returns where it is
    /// now and, where the file was passed over unasked, why.
    pub(crate) fn keep(&self, backup: &Backup, name: &str, want: Option<Place>) -> Result<(Place, Option<String>), String> {
        let was = kept::read(&self.home.dir);
        let (mut place, mut why, mut file) = (want.unwrap_or(Place::Computer), None, None);
        if place == Place::Computer {
            match self.file(backup, name) {
                Ok(at) => file = Some(at),
                Err(e) if want.is_none() => (place, why) = (Place::Folder, Some(e)),
                Err(e) => return Err(say("backup.no_file", &[&e])),
            }
        }
        let line = match place {
            Place::Computer => file.as_deref().unwrap_or(Path::new("")).to_string_lossy().into_owned(),
            Place::Folder => shown(backup),
            Place::Nowhere => String::new(),
        };
        self.record(place, &line)?;
        if let Some((Place::Computer, old)) = &was {
            // A file that will not go is still there, and the home says so.
            self.erase(backup, Some(Path::new(old)), file.as_deref()).inspect_err(|_| {
                let _ = self.record(Place::Computer, old);
            })?;
        } else if place == Place::Nowhere {
            self.erase(backup, None, None)?;
        }
        Ok((place, why))
    }

    /// Writes the backup to its own file; one there already is not written over.
    fn file(&self, backup: &Backup, name: &str) -> Result<PathBuf, String> {
        let dir = self.dir.clone()?;
        let at = dir.join(format!("{name}.txt"));
        match saved(&at) {
            Some(b) if same(&b, backup) => return Ok(at),
            Some(_) => return Err(say("backup.taken", &[&at.display().to_string()])),
            None => {}
        }
        if !dir.is_dir() {
            std::fs::create_dir(&dir).map_err(|e| io_error(&dir, &e))?;
        }
        os::make_private_dir(&dir)
            .and_then(|()| kept::save(&at, &say("backup.file", &[&shown(backup), name.trim_end_matches(RETIRED)])))
            .map_err(|e| io_error(&at, &e))?;
        Ok(at)
    }

    /// Removes every file that holds `backup`, `old` among them, but `but`; and
    /// the folder with the last.
    fn erase(&self, backup: &Backup, old: Option<&Path>, but: Option<&Path>) -> Result<(), String> {
        let old = old.and_then(|p| saved(p).map(|b| (p.to_path_buf(), b)));
        for (at, b) in self.files().into_iter().chain(old) {
            if same(&b, backup) && Some(at.as_path()) != but && at.exists() {
                std::fs::remove_file(&at).map_err(|e| io_error(&at, &e))?;
            }
        }
        if let Ok(d) = &self.dir {
            let _ = std::fs::remove_dir(d);
        }
        Ok(())
    }

    /// The names whose backup is saved on this computer, each with its file and
    /// once, the one saved last first. A retired one runs nowhere again.
    pub(crate) fn names(&self) -> Vec<(String, PathBuf, Backup)> {
        let mut names: Vec<(String, PathBuf, Backup)> = Vec::new();
        for (p, b) in self.files().into_iter().filter(|(p, _)| !stem(p).ends_with(RETIRED)) {
            let name = name_of(&p);
            if names.iter().all(|(m, _, c)| *m != name && !same(c, &b)) {
                names.push((name, p, b));
            }
        }
        names.sort_by_key(|(_, p, _)| std::cmp::Reverse(std::fs::metadata(p).and_then(|m| m.modified()).ok()));
        names
    }

    /// The files called after a name, or begun as a backup, that hold no backup
    /// that can be read.
    fn damaged(&self) -> Vec<(String, PathBuf)> {
        let Some(all) = self.dir.as_ref().ok().and_then(|d| std::fs::read_dir(d).ok()) else { return Vec::new() };
        let files = all.flatten().map(|e| e.path()).filter(|p| p.extension().is_some_and(|e| e == "txt") && saved(p).is_none());
        let mut found: Vec<_> = files
            .filter(|p| Identity::parse(stem(p)).is_some() || text_of(p).is_some_and(|t| t.contains("333backup1")))
            .map(|p| (stem(&p).to_string(), p))
            .collect();
        found.sort();
        found
    }

    /// `backup list`: the names `restore` takes, a line each, then what is
    /// wrong with the files that hold none.
    fn list(&self) -> String {
        let names = self.names().into_iter().map(|(n, ..)| n);
        let damaged = self.damaged().into_iter().map(|(n, p)| say("backup.damaged", &[&n, &p.display().to_string()]));
        names.chain(damaged).collect::<Vec<_>>().join("\n")
    }

    /// Asks for the backup `restore` runs on: the backup itself, or a name
    /// whose backup is saved on this computer.
    pub(crate) fn ask(&self) -> Result<Backup, String> {
        let names = self.names();
        let list: Vec<&str> = names.iter().map(|(n, ..)| n.as_str()).collect();
        let typed = ask_line(&if list.is_empty() { say("backup.ask", &[]) } else { say("backup.ask_or_name", &[&list.join("\n  ")]) })?;
        if let Some((_, at, b)) = names.into_iter().find(|(n, ..)| n == typed.trim() || Identity::typed(&typed).is_ok_and(|t| t.text() == *n)) {
            // From here on this home's: kept elsewhere, it leaves this file.
            self.record(Place::Computer, &at.to_string_lossy())?;
            return Ok(b);
        }
        // A backup starts with 333 too, and has its own letters behind that.
        let backup = typed.split_whitespace().collect::<String>().to_lowercase().starts_with("333b");
        read(&typed).ok_or_else(|| match Identity::typed(&typed) {
            Ok(name) => say("backup.not_saved", &[&name.text()]),
            Err(e @ (NameFault::Letter(_) | NameFault::Length(_))) if !backup => crate::name_fault(e),
            Err(_) => say("backup.bad", &[]),
        })
    }

    /// Keeps the backup of an identity just made or restored and says where;
    /// never an error, as the name is made whether it is kept or not.
    pub(crate) fn settle(&self, backup: &Backup, name: &str, want: Option<Place>) -> String {
        match self.keep(backup, name, want) {
            Ok((_, None)) => self.told(),
            Ok((_, Some(e))) => say("backup.in_folder_instead", &[&e]),
            Err(e) => say("backup.not_kept", &[&e]),
        }
    }

    /// Files the kept backup under the name a move gave the identity.
    pub(crate) fn renamed(&self, backup: &Backup, name: &str) {
        if let Some((Place::Computer, _)) = kept::read(&self.home.dir) {
            let _ = self.keep(backup, name, Some(Place::Computer));
        }
    }

    /// `backup [list | keep [PLACE]]`.
    pub(crate) fn command(&self, words: &[&str]) -> Result<String, String> {
        if words == ["list"] {
            return Ok(self.list());
        }
        let stored = self.home.stored().map_err(|e| io_error(&self.home.dir, &e))?;
        let first = stored.first().ok_or_else(|| say("no_identity", &[]))?;
        let inc = open(self.home).map_err(|e| io_error(&self.home.dir, &e))?.newest_document(&first.inception);
        let id = inc.identity().text();
        let own = inc.recovery.is_none() && SecretKey::derive(&first.seed, 1).public().commitment() == inc.next;
        if own {
            return Err(say("backup.legacy", &[&id]));
        }
        let held = self.fitting(&inc);
        match words {
            [] => match (held, kept::read(&self.home.dir)) {
                (Some(b), _) => Ok(say("backup.show", &[&shown(&b)]) + "\n" + &self.told() + &ended(first)),
                (None, Some((Place::Computer, at))) => Err(say("backup.gone", &[&at])),
                _ => Err(say("backup.none_here", &[&id])),
            },
            ["keep"] => self.move_to(held, &inc, &filed(&id, recover::retired(first)), None),
            ["keep", to] => self.move_to(held, &inc, &filed(&id, recover::retired(first)), Some(Place::parse(to).ok_or_else(|| say("backup.places", &[]))?)),
            ["keep", ..] => Err(say("backup.places", &[])),
            _ => Err(say("usage", &[])),
        }
    }

    /// `backup keep`: the backup this home has (`held`), or the one its owner
    /// types, goes where `want` says, in a file called `name`.
    fn move_to(&self, held: Option<Backup>, inc: &Inception, name: &str, want: Option<Place>) -> Result<String, String> {
        let last = held.is_some();
        // Kept already and nowhere else asked for: where it is.
        if last && want.is_none() {
            return Ok(self.told());
        }
        let backup = match held {
            Some(b) => b,
            None if want == Some(Place::Nowhere) => return self.record(Place::Nowhere, "").map(|()| self.told()),
            None => {
                let b = read(&ask_line(&say("backup.ask", &[]))?).ok_or_else(|| say("backup.bad", &[]))?;
                if fits(&b, inc) { b } else { return Err(say("backup.other", &[&inc.identity().text()])) }
            }
        };
        Ok(match self.keep(&backup, name, want)? {
            // The last time this computer can show it.
            (Place::Nowhere, _) if last => say("backup.show", &[&shown(&backup)]) + "\n" + &self.told(),
            (_, Some(e)) => say("backup.in_folder_instead", &[&e]),
            _ => self.told(),
        })
    }

    /// Where the backup is, in one sentence.
    fn told(&self) -> String {
        match kept::read(&self.home.dir) {
            Some((Place::Computer, at)) => say("backup.in_computer", &[&at]),
            Some((Place::Folder, _)) => say("backup.in_folder", &[]),
            _ => say("backup.in_none", &[]),
        }
    }
}

/// A name of a home, and where the backup behind it is on this computer.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Behind {
    pub name: String,
    /// The home it is in: the home itself, or the folder of a name put away in it.
    pub dir: PathBuf,
    pub place: Place,
    /// Every file that holds it.
    pub files: Vec<PathBuf>,
}

/// The names of `home` and of those put away in it, each with its backup.
pub(crate) fn behind(home: &Home) -> Vec<Behind> {
    let away = std::fs::read_dir(home.dir.join("names")).into_iter().flatten().flatten().map(|e| e.path());
    let mut away: Vec<PathBuf> = away.filter(|p| p.join("identities").is_dir()).collect();
    away.sort();
    std::iter::once(home.dir.clone()).chain(away).filter_map(|dir| backed(&Home::new(dir))).collect()
}

fn backed(home: &Home) -> Option<Behind> {
    let first = home.stored().ok()?.into_iter().next()?;
    let inc = open(home).map_or(first.inception, |e| e.newest_document(&first.inception));
    let keeper = Keeper::of(home);
    let kept = kept::read(&home.dir);
    let inside = matches!(&kept, Some((Place::Folder, line)) if read(line).is_some_and(|b| fits(&b, &inc)));
    let named = kept.filter(|(p, _)| *p == Place::Computer).and_then(|(_, at)| saved(Path::new(&at)).map(|b| (PathBuf::from(at), b)));
    let mut files: Vec<PathBuf> = keeper.files().into_iter().chain(named).filter(|(_, b)| fits(b, &inc)).map(|(p, _)| p).collect();
    files.sort();
    files.dedup();
    let place = match (files.is_empty(), inside) {
        (false, _) => Place::Computer,
        (true, true) => Place::Folder,
        (true, false) => Place::Nowhere,
    };
    Some(Behind { name: inc.identity().text(), dir: home.dir.clone(), place, files })
}

/// Before the home is emptied: a backup kept in it alone goes to a file of its own.
pub(crate) fn take_out(b: &Behind) -> Result<(), String> {
    if b.place != Place::Folder {
        return Ok(());
    }
    let home = Home::new(b.dir.clone());
    let keeper = Keeper::of(&home);
    let retired = home.stored().ok().and_then(|s| s.first().map(recover::retired)).unwrap_or_default();
    match kept::read(&b.dir).and_then(|(_, line)| read(&line)) {
        Some(backup) => keeper.keep(&backup, &filed(&b.name, retired), Some(Place::Computer)).map(|_| ()),
        None => Ok(()),
    }
}

/// What the file of the backup of `id` is called.
pub(crate) fn filed(id: &str, retired: bool) -> String {
    format!("{id}{}", if retired { RETIRED } else { "" })
}

fn ended(s: &n333_run_std::Stored) -> String {
    if recover::retired(s) { format!("\n{}", say("backup.retired", &[])) } else { String::new() }
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;
    use n333_engine::Local;
    use std::fs;

    /// A computer of its own with the identity of backup `n`: a folder for the
    /// node and one for the user's backups.
    struct Computer {
        root: PathBuf,
        home: Home,
        b: Backup,
        inc: Inception,
    }

    impl Computer {
        fn new(n: u8) -> Self {
            let root = std::env::temp_dir().join(format!("n333-keep-{n}-{}", std::process::id()));
            let _ = fs::remove_dir_all(&root);
            let home = Home::new(root.join("node"));
            fs::create_dir_all(&home.dir).unwrap();
            let b = Backup::from_bytes([n; 32]);
            let (l, _) = Local::create_from(&b, 3, 4, n333_crypto::Suite::One).unwrap();
            home.save_identity(l.seed(), &l.inception, l.roots()).unwrap();
            Self { root, home, b, inc: l.inception }
        }

        fn dir(&self) -> PathBuf {
            self.root.join(kept::DIR)
        }

        fn keeper(&self) -> Keeper<'_> {
            Keeper { home: &self.home, dir: Ok(self.dir()) }
        }

        fn id(&self) -> String {
            self.inc.identity().text()
        }

        /// Whether the node's folder holds the backup's text.
        fn in_folder(&self) -> bool {
            let mut files = fs::read_dir(&self.home.dir).unwrap().flatten();
            files.any(|e| fs::read_to_string(e.path()).is_ok_and(|t| t.contains(&shown(&self.b))))
        }
    }

    impl Drop for Computer {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.root);
        }
    }

    #[test]
    fn it_is_saved_outside_the_nodes_folder_and_outlives_it() {
        let c = Computer::new(71);
        let k = c.keeper();
        assert_eq!(k.keep(&c.b, &c.id(), None), Ok((Place::Computer, None)));
        let at = c.dir().join(format!("{}.txt", c.id()));
        assert!(same(&saved(&at).unwrap(), &c.b) && !c.in_folder());
        assert_eq!(kept::place(&c.home.dir), Some((Place::Computer, Some(at.clone()))));
        #[cfg(unix)]
        for (p, mode) in [(&at, 0o600), (&c.dir(), 0o700)] {
            assert_eq!(std::os::unix::fs::PermissionsExt::mode(&fs::metadata(p).unwrap().permissions()) & 0o777, mode);
        }
        assert!(k.command(&[]).unwrap().starts_with(&format!("Your backup: {}", shown(&c.b))));
        // Somebody with a copy of the node's folder on a computer of their own.
        fs::rename(c.dir(), c.root.join("away")).unwrap();
        assert!(k.fitting(&c.inc).is_none() && k.command(&[]).unwrap_err().contains("no longer"));
        fs::rename(c.root.join("away"), c.dir()).unwrap();
        // The folder is lost; the name is still offered to `restore`.
        fs::remove_dir_all(&c.home.dir).unwrap();
        assert_eq!(k.command(&["list"]).unwrap(), c.id());
        // Called something else by its owner, it is still that name's.
        fs::rename(&at, c.dir().join("mine.txt")).unwrap();
        assert_eq!(k.command(&["list"]).unwrap(), c.id());
        // A file that names it in no way that reads is offered as it is called.
        fs::write(c.dir().join("mine.txt"), shown(&c.b)).unwrap();
        assert_eq!(k.command(&["list"]).unwrap(), "mine");
        // Broken, it is said to be, and not offered.
        fs::remove_file(c.dir().join("mine.txt")).unwrap();
        fs::write(&at, "333backup1 qqqq").unwrap();
        let said = k.command(&["list"]).unwrap();
        assert!(k.names().is_empty() && said.starts_with("The saved") && said.contains(&c.id()) && said.contains(&at.display().to_string()), "{said}");
    }

    #[test]
    fn a_backup_filed_under_another_name_is_found_and_filed_under_its_own_when_asked() {
        let c = Computer::new(78);
        let k = c.keeper();
        k.keep(&c.b, &c.id(), None).unwrap();
        let (at, other) = (c.dir().join(format!("{}.txt", c.id())), c.dir().join("another name.txt"));
        fs::write(&other, shown(&c.b)).unwrap();
        fs::remove_file(&at).unwrap();
        assert!(k.command(&[]).unwrap().contains(&other.display().to_string()));
        assert!(k.command(&["keep", "computer"]).unwrap().contains(&at.display().to_string()));
        assert!(same(&saved(&at).unwrap(), &c.b) && !other.exists());
    }

    #[test]
    fn a_retired_names_backup_stays_and_is_not_offered() {
        let c = Computer::new(77);
        let k = c.keeper();
        k.keep(&c.b, &c.id(), None).unwrap();
        k.renamed(&c.b, &filed(&c.id(), true));
        assert!(same(&k.fitting(&c.inc).unwrap(), &c.b) && k.files().len() == 1);
        assert_eq!(k.command(&["list"]).unwrap(), "");
    }

    #[test]
    fn where_no_file_can_be_written_it_goes_to_the_folder_and_says_so() {
        let c = Computer::new(72);
        // A file where the folder would be, and no folder at all.
        fs::write(c.dir(), "").unwrap();
        for dir in [Ok(c.dir()), Err("none".to_string())] {
            let k = Keeper { home: &c.home, dir };
            let (place, why) = k.keep(&c.b, &c.id(), None).unwrap();
            assert!(place == Place::Folder && why.is_some());
            assert!(c.in_folder() && k.fitting(&c.inc).is_some());
            // Asked for by name, nothing else is done instead.
            assert!(k.keep(&c.b, &c.id(), Some(Place::Computer)).is_err());
            assert!(k.fitting(&c.inc).is_some());
        }
    }

    #[test]
    fn it_moves_between_the_places_and_leaves_the_old_one() {
        let c = Computer::new(73);
        let k = c.keeper();
        k.keep(&c.b, &c.id(), Some(Place::Folder)).unwrap();
        assert!(!c.dir().exists());
        k.command(&["keep", "computer"]).unwrap();
        assert!(!c.in_folder() && k.files().len() == 1);
        k.command(&["keep", "folder"]).unwrap();
        assert!(c.in_folder() && !c.dir().exists());
        k.command(&["keep", "computer"]).unwrap();
        // A copy its owner made in the folder goes with it; another file stays.
        fs::copy(c.dir().join(format!("{}.txt", c.id())), c.dir().join("mine.txt")).unwrap();
        fs::write(c.dir().join("notes.txt"), "mine").unwrap();
        // The last time it is shown.
        let last = k.command(&["keep", "none"]).unwrap();
        assert!(last.contains(&shown(&c.b)) && last.contains("Write it down"));
        assert!(k.files().is_empty() && !c.in_folder() && c.dir().join("notes.txt").exists());
        assert!(k.command(&[]).unwrap_err().contains("does not have the backup"));
    }

    #[test]
    fn several_names_have_a_file_each_and_none_is_written_over() {
        let (c, d) = (Computer::new(74), Computer::new(75));
        let (k, l) = (c.keeper(), Keeper { home: &d.home, dir: Ok(c.dir()) });
        k.keep(&c.b, &c.id(), None).unwrap();
        l.keep(&d.b, &d.id(), None).unwrap();
        assert!(same(&k.fitting(&c.inc).unwrap(), &c.b) && same(&l.fitting(&d.inc).unwrap(), &d.b));
        assert_eq!(k.names().len(), 2);
        assert!(l.keep(&d.b, &c.id(), Some(Place::Computer)).unwrap_err().contains("another backup"));
        assert!(same(&k.fitting(&c.inc).unwrap(), &c.b));
        // A move gave one of them a new name; the backup is the same.
        let moved = n333_wire::Identity([7; 32]).text();
        k.renamed(&c.b, &moved);
        let names: Vec<String> = k.names().into_iter().map(|(n, ..)| n).collect();
        assert!(names.contains(&moved) && names.contains(&d.id()) && names.len() == 2);
        k.keep(&c.b, &moved, Some(Place::Nowhere)).unwrap();
        assert_eq!(k.command(&["list"]).unwrap(), d.id());
    }

    #[test]
    fn a_file_the_user_renamed_is_found_and_another_names_is_not_taken() {
        let c = Computer::new(76);
        let k = c.keeper();
        let other = n333_wire::Identity([9; 32]).text();
        k.keep(&Backup::from_bytes([9; 32]), &other, None).unwrap();
        assert!(k.fitting(&c.inc).is_none());
        k.keep(&c.b, &c.id(), None).unwrap();
        let mine = c.dir().join("my name.txt");
        fs::rename(c.dir().join(format!("{}.txt", c.id())), &mine).unwrap();
        assert!(same(&k.fitting(&c.inc).unwrap(), &c.b));
        assert_eq!(kept::place(&c.home.dir), Some((Place::Computer, Some(mine))));
        // What is not this home's stays when this home's goes.
        k.keep(&c.b, &c.id(), Some(Place::Nowhere)).unwrap();
        assert_eq!(k.command(&["list"]).unwrap(), other);
    }
}
