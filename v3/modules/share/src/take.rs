//! 333 somebody handed over: finding it among whatever else lies there, checking
//! it, and keeping it to hand on. Files that are not 333's are named and left where
//! they are; a released file with other bytes is never kept.

use crate::Share;
use crate::bag::{Bag, Name};
use crate::beside::{self, Others};
use crate::copy::{Copy, Found};
use crate::say::{Out, Trouble, at};
use crate::tree::{Tree, list_in};
use crate::what::What;
use n333_modkit::copy::{APP_SIG_NAME, APP_TEXT_NAME, SIG_NAME, TEXT_NAME};
use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

/// The most names said of files that are not 333's.
const NAMED: usize = 5;

/// A release, or some of one, found there.
pub(crate) struct Release {
    pub(crate) copy: Copy,
    pub(crate) found: Found,
    /// The kinds of computer it holds all of.
    pub(crate) what: Vec<What>,
}

/// An app found there as it was installed.
pub(crate) struct Installed {
    pub(crate) tree: Tree,
}

/// What lies at a path somebody was given.
#[derive(Default)]
pub(crate) struct Report {
    pub(crate) copies: Vec<Release>,
    pub(crate) apps: Vec<Installed>,
    /// Released files with other bytes.
    pub(crate) changed: Vec<String>,
    /// 333 that no list here can tell.
    pub(crate) unproven: Vec<String>,
    /// An app of a release that has no signed list of it.
    pub(crate) unlisted: Vec<String>,
    /// Lists somebody else signed, or nobody.
    pub(crate) unsigned: Vec<PathBuf>,
    /// What is not 333's.
    pub(crate) others: Others,
}

/// The words of `what`, for a line.
pub(crate) fn words(what: &[What]) -> String {
    what.iter().map(|w| w.word()).collect::<Vec<_>>().join(" ")
}

impl Report {
    /// Says what was found beside what is genuine.
    pub(crate) fn say(&self, out: Out) {
        for p in self.changed.iter().take(NAMED) {
            out.say(&format!("changed {p}"), &format!("Not the file 333 released, and left out. Do not open it: {p}"));
        }
        for p in self.unproven.iter().take(NAMED) {
            out.say(&format!("unproven {p}"), &format!("Could not be checked yet, and left out: {p}"));
        }
        for p in self.unlisted.iter().take(NAMED) {
            out.say(&format!("unlisted {p}"), &format!("Of a 333 before 0.333.2, which has no list to check it with. Left out: {p}"));
        }
        for p in self.others.planted.iter().take(NAMED) {
            out.say(&format!("planted {p}"), &format!("Not part of 333, though it lies among its files. Left out, do not open it: {p}"));
        }
        let own = self.others.own.len();
        if own > 0 {
            let first: Vec<&str> = self.others.own.iter().take(NAMED).map(String::as_str).collect();
            out.say(
                &format!("own {own} {}", first.first().copied().unwrap_or_default()),
                &format!("{own} other files there are not 333's and were left alone: {}", first.join(", ")),
            );
        }
    }

    /// Why there is nothing genuine at `path`.
    pub(crate) fn trouble(&self, path: &Path) -> Option<Trouble> {
        if !self.copies.is_empty() || !self.apps.is_empty() {
            return None;
        }
        let first = |v: &[String]| v.first().cloned();
        Some(match (first(&self.changed), self.unsigned.first(), first(&self.unproven)) {
            (Some(p), _, _) => Trouble::Changed(p),
            (_, Some(p), _) => Trouble::Unsigned(p.clone()),
            (_, _, Some(p)) => Trouble::Unproven(p),
            _ if !self.unlisted.is_empty() => Trouble::NoList(first(&self.unlisted).unwrap_or_default()),
            _ => Trouble::NotACopy(path.to_path_buf()),
        })
    }
}

/// The part of `path` before its last name, with its `/`.
fn dir_of(path: &str) -> &str {
    path.rfind('/').and_then(|i| path.get(..=i)).unwrap_or_default()
}

fn last(path: &str) -> &str {
    path.rsplit('/').next().unwrap_or_default()
}

/// Looks for 333 in what lies at `path`, and in zip files of 333 in it.
///
/// # Errors
/// When there is nothing to look at.
pub(crate) fn examine(share: &Share, path: &Path) -> Result<Report, Trouble> {
    let mut r = Report::default();
    let names = Bag::open(path)?.names();
    one(share, path, &names, &mut r);
    if path.is_dir() {
        for n in names.iter().filter(|n| n.plain && last(&n.path).starts_with("333") && n.path.ends_with(".zip")) {
            let file = path.join(&n.path);
            if let Ok(mut b) = Bag::open(&file)
                && !matches!(b, Bag::One(_))
            {
                let inside = b.names();
                one(share, &file, &inside, &mut r);
                r.others.planted.retain(|p| *p != n.path);
            }
        }
    }
    r.others.planted.sort();
    r.others.own.sort();
    Ok(r)
}

/// Looks at one folder, zip file or file.
#[allow(clippy::too_many_lines, reason = "one pass over one place, each step taking what the last left")]
fn one(share: &Share, path: &Path, names: &[Name], r: &mut Report) {
    let mut used: BTreeSet<String> = BTreeSet::new();
    // Folders 333's files lie in: nobody else's belong there.
    let mut ours: Vec<String> = Vec::new();
    for n in names.iter().filter(|n| n.plain && last(&n.path) == TEXT_NAME) {
        let dir = dir_of(&n.path).to_string();
        let mut copy = match Copy::open_in(path, &dir, &share.keys) {
            Ok(c) => c,
            Err(_) => {
                r.unsigned.push(path.to_path_buf());
                used.extend(names.iter().filter(|n| n.path.starts_with(&dir)).map(|n| n.path.clone()));
                continue;
            }
        };
        let found = copy.look(share.out);
        used.extend(copy.list.files.iter().map(|f| f.path.as_str()).chain([TEXT_NAME, SIG_NAME]).map(|p| format!("{dir}{p}")));
        r.changed.extend(found.changed.iter().cloned());
        ours.push(dir);
        if found.of_use() {
            let what = What::PARTS.into_iter().filter(|w| {
                let mut files = copy.files_of(*w);
                files.retain(|f| f.path != "THIRD-PARTY.md");
                !files.is_empty() && files.iter().all(|f| found.good.contains(f))
            });
            let what = what.collect();
            r.copies.push(Release { copy, found, what });
        }
    }
    let program = |n: &Name, stem: &str| n.plain && last(&n.path).trim_end_matches(".exe") == stem;
    let standard: Vec<&Name> = names.iter().filter(|n| program(n, "333-standard")).collect();
    let nano = names.iter().filter(|n| program(n, "333-nano")).filter(|n| !standard.iter().any(|s| dir_of(&s.path) == dir_of(&n.path)));
    for n in standard.iter().copied().chain(nano).filter(|n| !used.contains(&n.path)).collect::<Vec<_>>() {
        let Some(mut tree) = Tree::given(path, names, &n.path) else { continue };
        let root = tree.in_bag("");
        // The app lies in a folder of what was handed on, the pages beside it.
        let top = if tree.node { root.clone() } else { dir_of(root.trim_end_matches('/')).to_string() };
        used.extend(tree.files.iter().map(|(p, _)| tree.in_bag(p)));
        used.extend(crate::guide::NAMES.iter().copied().chain([APP_TEXT_NAME, APP_SIG_NAME, "LICENSE", "NOTICE"]).map(|p| format!("{top}{p}")));
        ours.push(root);
        let mut listed = true;
        if let Some(l) = list_in(path, &top, &share.keys) {
            // A list that came with it is one more this computer knows.
            let dir = share.lists_dir().join(&l.list.version);
            if std::fs::create_dir_all(&dir).is_ok() {
                let _ = n333_modkit::installed::replace(&dir.join(APP_TEXT_NAME), &l.text);
                let _ = n333_modkit::installed::replace(&dir.join(APP_SIG_NAME), &l.sig);
            }
        } else if !tree.node
            && share.app_list(&tree.version).is_none()
            && let Ok(via) = share.via(None)
        {
            listed = share.learn(&tree.version, via);
        }
        let list = share.app_list(&tree.version);
        let (changed, proven) = tree.look(list.as_ref(), &share.keys);
        if !changed.is_empty() {
            r.changed.extend(changed.iter().map(|p| tree.in_bag(p)));
        } else if proven {
            r.apps.push(Installed { tree });
        } else {
            // Named as the person has it: the file itself, or the folder it lies in.
            let whole = path.file_name().filter(|_| !path.is_dir()).map(|f| f.to_string_lossy().into_owned());
            let name = whole.unwrap_or_else(|| dir_of(&n.path).trim_end_matches('/').to_string());
            if listed { &mut r.unproven } else { &mut r.unlisted }.push(if name.is_empty() { n.path.clone() } else { name });
        }
    }
    alone(share, path, names, &ours, &mut used, r);
    for n in names.iter().filter(|n| !used.contains(&n.path)) {
        let inside = ours.iter().filter(|d| n.path.starts_with(d.as_str())).max_by_key(|d| d.len());
        match inside {
            Some(d) if !d.is_empty() || ours.len() == 1 => r.others.add(n.path.get(d.len()..).unwrap_or_default().to_string(), n.plain),
            _ if beside::poses(last(&n.path)) => r.others.planted.push(n.path.clone()),
            _ => r.others.own.push(n.path.clone()),
        }
    }
}

/// Released files lying there with no list beside them: an installer somebody
/// sent by itself. One in a folder of `ours` that its list does not name is
/// somebody else's.
fn alone(share: &Share, path: &Path, names: &[Name], ours: &[String], used: &mut BTreeSet<String>, r: &mut Report) {
    // One zip file is handed over as one thing: whatever lies beside 333 in it was put there.
    let whole = !path.is_dir() && !ours.is_empty();
    let loose: Vec<&Name> = names
        .iter()
        .filter(|n| n.plain && !used.contains(&n.path) && !(whole || ours.iter().any(|d| n.path.starts_with(d.as_str()))))
        .filter(|n| {
            let l = last(&n.path);
            l.starts_with("333-") && [".exe", ".dmg", ".deb", ".rpm", ".pkg.tar.zst", "-linux", "-macos", "-windows"].iter().any(|e| l.ends_with(e))
        })
        .collect();
    if loose.is_empty() {
        return;
    }
    let mut known = share.known();
    let named = |known: &[Copy], n: &Name| known.iter().any(|c| c.list.files.iter().any(|f| last(&f.path) == last(&n.path) && f.size == n.size));
    if !loose.iter().all(|n| named(&known, n))
        && let Ok(via) = share.via(None)
        && share.look(via, true).is_ok()
    {
        known = share.known();
    }
    let Ok(mut bag) = Bag::open(path) else { return };
    let released: BTreeSet<String> = known.iter().flat_map(|c| &c.list.files).map(|f| last(&f.path).to_string()).collect();
    for c in known {
        let mut good = Vec::new();
        for n in &loose {
            let entry = c.list.files.iter().find(|f| crate::what::is_program(&f.path) && last(&f.path) == last(&n.path) && f.size == n.size);
            if let Some(f) = entry.filter(|_| !used.contains(&n.path))
                && bag.read(&n.path, f.size).is_ok_and(|b| f.matches(&b))
            {
                used.insert(n.path.clone());
                good.push((f.clone(), n.path.clone()));
            }
        }
        if !good.is_empty() {
            let what = What::PARTS.into_iter().filter(|w| good.iter().any(|(f, _)| w.holds(&f.path))).collect();
            let mut copy = c;
            copy.lay(path, good.iter().map(|(f, p)| (f.path.clone(), p.clone())).collect());
            let found = Found { good: good.into_iter().map(|(f, _)| f).collect(), missing: vec![String::new()], ..Found::default() };
            r.copies.push(Release { copy, found, what });
        }
    }
    for n in loose {
        if used.insert(n.path.clone()) {
            // Its name is a released file's, and its bytes are not.
            if released.contains(last(&n.path)) { &mut r.changed } else { &mut r.unproven }.push(n.path.clone());
        }
    }
}

impl Share {
    /// Keeps what is genuine of what lies at `from`.
    pub(crate) fn take(&self, from: &Path) -> Result<(), Trouble> {
        let _held = self.hold()?;
        let mut r = examine(self, from)?;
        r.say(self.out);
        r.trouble(from).map_or(Ok(()), Err)?;
        let mut had = None;
        for c in &mut r.copies {
            let version = c.copy.list.version.clone();
            if self.keep_release(c)? {
                let what = if c.found.whole() { "all".into() } else { words(&c.what) };
                self.out.say(
                    &format!("took {version} {what}"),
                    &format!("Checked against 333's release keys, and kept: 333 {version} ({what}). Hand it on: 333-nano share export WHAT FOLDER"),
                );
            } else {
                had = Some(version);
            }
        }
        for a in &mut r.apps {
            let version = a.tree.version.clone();
            if self.apps_dir().join(format!("{}.zip", a.tree.name())).is_file() {
                had = Some(version);
                continue;
            }
            let word = if a.tree.node { What::Nano } else { What::of_target(&a.tree.target).unwrap_or(What::Linux) }.word();
            self.keep_app(&mut a.tree)?;
            self.out.say(
                &format!("took {version} {word}"),
                &format!("Checked against 333's release keys, and kept: 333 {version} for {}. Hand it on: 333-nano share export {word} FOLDER", a.tree.target),
            );
        }
        if let Some(have) = had {
            self.out.say(&format!("newer {have}"), &format!("333 {have} is genuine, and this computer already keeps it or a newer one."));
        }
        Ok(())
    }

    /// Keeps a release's files that are not here in as new a version; whether
    /// any were.
    fn keep_release(&self, c: &mut Release) -> Result<bool, Trouble> {
        let issued = c.copy.list.issued;
        if c.found.whole() {
            if self.kept().is_ok_and(|k| k.list.issued >= issued) {
                return Ok(false);
            }
            crate::room(&self.dir, c.copy.list.size())?;
            c.copy.keep_at(&self.kept_file(), self.out)?;
            self.tidy(issued, What::All);
            return Ok(true);
        }
        let mut known: Vec<Copy> = self.known().into_iter().filter(|k| k.list.issued >= issued).collect();
        let lack: Vec<_> = c.found.good.iter().filter(|f| !known.iter_mut().any(|k| k.same_list(&c.copy) && k.has(f))).cloned().collect();
        let newer_has = !c.what.is_empty() && c.what.iter().all(|w| known.iter_mut().any(|k| k.sizes(*w).1 == 0));
        if lack.is_empty() || newer_has {
            return Ok(false);
        }
        crate::room(&self.dir, lack.iter().map(|f| f.size).sum())?;
        let to = self.begin_part(&c.copy)?;
        for f in lack {
            let (at_last, bytes) = (to.join(&f.path), c.copy.read(&f)?);
            if let Some(d) = at_last.parent() {
                std::fs::create_dir_all(d).map_err(at(d))?;
            }
            n333_modkit::installed::replace(&at_last, &bytes).map_err(at(&at_last))?;
        }
        for w in &c.what {
            self.tidy(issued, *w);
        }
        Ok(true)
    }
}
