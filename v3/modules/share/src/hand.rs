//! Handing 333 on: writing what somebody else needs into a folder or a drive.

use crate::copy::Copy;
use crate::say::{Out, Trouble, at};
use crate::tree::Tree;
use crate::what::{What, is_program};
use crate::write::Given;
use crate::{Share, room};
use n333_modkit::manifest::newer;
use std::path::{Path, PathBuf};

/// The size of the file or folder at `p`.
fn size_at(p: &Path) -> u64 {
    let Ok(m) = std::fs::symlink_metadata(p) else { return 0 };
    if m.is_dir() { std::fs::read_dir(p).into_iter().flatten().flatten().map(|e| size_at(&e.path())).sum() } else { m.len() }
}

/// Says where it was written.
fn said(out: Out, given: &Given) {
    let (word, text) = match given {
        Given::Made(_) => ("gave", "Written"),
        Given::There(_) => ("there", "The same was there already"),
    };
    let p = given.path();
    out.say(
        &format!("{word} {}", p.display()),
        &format!("{text}: {}\nWhoever you give it to opens START-HERE.html in it. Your name, keys and settings are not in it.", p.display()),
    );
    out.say(&format!("size {}", size_at(p)), "");
}

/// Says the number of a program that was handed on.
fn number(out: Out, name: &str, sha: &str) {
    out.say(&format!("number {name} {sha}"), &format!("{name}\n  {sha}"));
}

impl Share {
    /// The folder to write into, when it is one that may be written into.
    fn place(&self, into: &Path) -> Result<PathBuf, Trouble> {
        if !into.is_dir() {
            return Err(Trouble::NoFolder(into.to_path_buf()));
        }
        let place = n333_modkit::os::resolved(into);
        if place.starts_with(n333_modkit::os::resolved(&self.home)) { Err(Trouble::Inside(place)) } else { Ok(place) }
    }

    /// Writes `what` into `into`, bringing first what is not here.
    pub(crate) fn export(&self, what: What, into: &Path, zip: bool) -> Result<(), Trouble> {
        let place = self.place(into)?;
        if what == What::Same {
            let mut tree = self.here().ok_or(Trouble::NoApp)?;
            return self.send(&mut tree, &place, zip);
        }
        let _held = self.hold()?;
        let lacks = |s: &Self| s.known().first_mut().is_none_or(|c| s.lack(c, what).1 > 0);
        let brought = if lacks(self) {
            self.out.say("phase get", "");
            // With no internet, what is here already does.
            self.via(None).and_then(|via| if what == What::All { self.get_all(via).map(drop) } else { self.get_part(what, via).map(drop) })
        } else {
            Ok(())
        };
        let mut known = self.known();
        let newest = known.first().map(|c| c.list.version.clone());
        let whole = known.iter_mut().position(|c| c.sizes(what).1 == 0).and_then(|i| known.get_mut(i));
        let app = self.kept_app(what);
        let old = match (whole, app) {
            // An app somebody gave stands in where no installer is here.
            (Some(c), app) if app.as_ref().is_none_or(|(v, _)| !newer(v, &c.list.version)) => {
                let version = c.list.version.clone();
                self.send_copy(c, what, &place, zip)?;
                version
            }
            (_, Some((version, file))) => {
                self.send_kept(&file, &place, zip)?;
                version
            }
            (_, None) => return Err(brought.err().unwrap_or(Trouble::None)),
        };
        if brought.is_err() && newest.is_some_and(|n| n != old) {
            self.out.say(&format!("older {old}"), &format!("That is 333 {old}, kept here. The newest could not be downloaded."));
        }
        Ok(())
    }

    /// The whole kept copy, as this command always gave it.
    pub(crate) fn give(&self, into: &Path, zip: bool) -> Result<(), Trouble> {
        let mut copy = self.kept()?;
        let place = self.place(into)?;
        self.send_copy(&mut copy, What::All, &place, zip)
    }

    fn send_copy(&self, copy: &mut Copy, what: What, place: &Path, zip: bool) -> Result<(), Trouble> {
        room(place, copy.sizes(what).0)?;
        self.out.say("phase write", "");
        let given = copy.write(what, place, zip, &self.keys, self.out)?;
        said(self.out, &given);
        self.out.say("proof signed", "");
        for f in copy.files_of(what).iter().filter(|f| is_program(&f.path) && !f.path.contains(n333_modkit::PROGRAM_PREFIX)) {
            number(self.out, f.path.rsplit('/').next().unwrap_or_default(), &f.sha256());
        }
        Ok(())
    }

    fn send(&self, tree: &mut Tree, place: &Path, zip: bool) -> Result<(), Trouble> {
        room(place, tree.size())?;
        self.out.say("phase write", "");
        let list = self.app_list(&tree.version);
        let sent = tree.write(place, zip, list.as_ref(), &self.keys, self.out)?;
        said(self.out, &sent.given);
        self.out.say(
            if sent.proven { "proof signed" } else { "proof open" },
            if sent.proven { "" } else { "This computer has not seen the signed list of these files yet. Whoever gets it can check it once they are online." },
        );
        for (name, sha) in &sent.numbers {
            number(self.out, name, sha);
        }
        Ok(())
    }

    /// The newest app given to this computer that answers `what`.
    fn kept_app(&self, what: What) -> Option<(String, PathBuf)> {
        let apps = std::fs::read_dir(self.apps_dir()).ok()?.flatten();
        let mut found: Vec<(String, PathBuf)> = apps
            .filter_map(|e| {
                let name = e.file_name().to_string_lossy().into_owned();
                // As `Tree::name` writes it: 333-VERSION-app-OS-ARCH.zip.
                let mut parts = name.strip_prefix("333-")?.strip_suffix(".zip")?.splitn(4, '-');
                let (version, kind, os) = (parts.next()?, parts.next()?, parts.next()?);
                let answers = if kind == "nano" { What::Nano } else { What::of(os)? };
                (answers == what).then(|| (version.to_string(), e.path()))
            })
            .collect();
        found.sort_by(|a, b| if newer(&a.0, &b.0) { std::cmp::Ordering::Less } else { std::cmp::Ordering::Greater });
        found.into_iter().next()
    }

    /// An app kept as a zip file, checked again on its way out.
    fn send_kept(&self, file: &Path, place: &Path, zip: bool) -> Result<(), Trouble> {
        let mut r = crate::take::examine(self, file)?;
        r.trouble(file).map_or(Ok(()), Err)?;
        let a = r.apps.first_mut().ok_or(Trouble::None)?;
        self.send(&mut a.tree, place, zip)
    }

    /// Keeps the app `tree`, checked, to hand on.
    pub(crate) fn keep_app(&self, tree: &mut Tree) -> Result<(), Trouble> {
        let dir = self.apps_dir();
        std::fs::create_dir_all(&dir).map_err(at(&dir))?;
        room(&dir, tree.size())?;
        let list = self.app_list(&tree.version);
        // The one of an older version is not needed any longer.
        let tail = format!("{}.zip", tree.name().split_once(&tree.version).map(|(_, t)| t.to_string()).unwrap_or_default());
        tree.write(&dir, true, list.as_ref(), &self.keys, self.out)?;
        let now = format!("{}.zip", tree.name());
        for e in std::fs::read_dir(&dir).into_iter().flatten().flatten() {
            let n = e.file_name().to_string_lossy().into_owned();
            if n.ends_with(&tail) && n != now {
                let _ = std::fs::remove_file(e.path());
            }
        }
        Ok(())
    }
}
