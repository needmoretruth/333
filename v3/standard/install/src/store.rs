//! What was installed, kept where only root writes (`/var/lib/333-standard`), and
//! the one way a new installer gets there.
//!
//! - `next/`: the installer being put in. Its bytes are the ones that passed the
//!   check, written from memory: the user's own file is read once and never again.
//! - `current/`: the one the running version came from.
//! - `previous/`: the one before, which `back` puts in.
//! - `seen`: when the newest list ever taken was made, so an older release that is
//!   signed too cannot be passed off as an update.
//!
//! The system's installer runs in between. Cut short there, `next/` or `previous/`
//! holds the version that then runs, and the next run puts the folders right; what
//! the system's installer left half done, the same installer finishes.

use crate::{Trouble, at};
use n333_modkit::copy::{List, SIG_NAME, TEXT_NAME};
use n333_modkit::keyset::KeySet;
use n333_modkit::update::{Kind, Refused, Release};
use std::fs::{File, OpenOptions};
use std::io::Write;
use std::path::{Path, PathBuf};

/// This computer's app, and where its installers are kept.
pub(crate) struct Machine<'a> {
    /// The folder only root writes.
    pub store: &'a Path,
    /// The version installed.
    pub version: &'a str,
    pub kind: Kind,
    pub target: &'a str,
    pub keys: &'a KeySet,
}

/// What runs an installer, and what tells whether a version works once it is in.
pub(crate) struct Hands<'a> {
    pub install: &'a mut dyn FnMut(&Path) -> Result<(), Trouble>,
    pub works: &'a mut dyn FnMut(&str) -> bool,
    /// Whether the system says that this version is installed, and no other.
    pub whole: &'a mut dyn FnMut(&str) -> bool,
}

/// Writes a file nobody but its owner can change, from the moment it exists: who
/// started this chose its umask, and a file open to all for an instant is one
/// somebody can keep open.
pub(crate) fn write(path: &Path, bytes: &[u8]) -> Result<(), Trouble> {
    let _ = std::fs::remove_file(path);
    let mut o = OpenOptions::new();
    o.write(true).create_new(true);
    #[cfg(unix)]
    std::os::unix::fs::OpenOptionsExt::mode(&mut o, 0o644);
    let mut f = o.open(path).map_err(at(path))?;
    f.write_all(bytes).and_then(|()| f.sync_all()).map_err(at(path))
}

fn folder(path: &Path) -> Result<(), Trouble> {
    #[cfg_attr(not(unix), allow(unused_mut, reason = "only Unix has modes"))]
    let mut b = std::fs::DirBuilder::new();
    #[cfg(unix)]
    std::os::unix::fs::DirBuilderExt::mode(&mut b, 0o755);
    b.create(path).map_err(at(path))
}

/// Takes the folder at `path` away, if it is there.
fn clear(path: &Path) -> Result<(), Trouble> {
    match std::fs::remove_dir_all(path) {
        Err(e) if e.kind() != std::io::ErrorKind::NotFound => Err(at(path)(e)),
        _ => Ok(()),
    }
}

/// Puts the folder `from` in the place of `to`.
fn take_place(from: &Path, to: &Path) -> Result<(), Trouble> {
    clear(to)?;
    std::fs::rename(from, to).map_err(at(to))
}

impl Machine<'_> {
    fn place(&self, name: &str) -> PathBuf {
        self.store.join(name)
    }

    /// The version of the installer in the folder `name`.
    fn version_in(&self, name: &str) -> Option<String> {
        let text = std::fs::read_to_string(self.place(name).join(TEXT_NAME)).ok()?;
        List::parse(&text).map(|l| l.version)
    }

    /// One run at a time, on folders in order.
    pub(crate) fn hold(&self) -> Result<File, Trouble> {
        if !self.store.is_dir() {
            folder(self.store)?;
        }
        let path = self.place("lock");
        let mut o = OpenOptions::new();
        o.write(true).create(true).truncate(false);
        #[cfg(unix)]
        std::os::unix::fs::OpenOptionsExt::mode(&mut o, 0o600);
        let lock = o.open(&path).map_err(at(&path))?;
        lock.try_lock().map_err(|_| Trouble::Busy)?;
        // A run cut short after the system's installer did its part.
        let is_here = |name: &str| self.version_in(name).as_deref() == Some(self.version);
        if is_here("next") {
            if self.place("current").is_dir() {
                take_place(&self.place("current"), &self.place("previous"))?;
            }
            take_place(&self.place("next"), &self.place("current"))?;
        } else if is_here("previous") && !is_here("current") {
            take_place(&self.place("previous"), &self.place("current"))?;
        }
        clear(&self.place("next"))?;
        Ok(lock)
    }

    fn seen(&self) -> u64 {
        std::fs::read_to_string(self.place("seen")).ok().and_then(|t| t.trim().parse().ok()).unwrap_or(0)
    }

    fn see(&self, issued: u64) -> Result<(), Trouble> {
        let (seen, new) = (self.place("seen"), self.place("seen.new"));
        write(&new, format!("{}\n", issued.max(self.seen())).as_bytes())?;
        std::fs::rename(&new, &seen).map_err(at(&seen))
    }

    /// The release in the folder `dir`, signed and with an installer for here.
    fn release(&self, dir: &Path) -> Result<Release, Trouble> {
        Ok(Release::read(dir, self.kind, self.target, self.keys)?)
    }

    /// Writes the checked `bytes` of `r` into the folder `name`; the installer's path.
    fn lay(&self, name: &str, r: &Release, bytes: &[u8]) -> Result<PathBuf, Trouble> {
        let dir = self.place(name);
        clear(&dir)?;
        folder(&dir)?;
        let file = dir.join(r.name());
        write(&file, bytes)?;
        write(&dir.join(SIG_NAME), &r.signed[1])?;
        // Last: a folder without its list holds nothing.
        write(&dir.join(TEXT_NAME), &r.signed[0])?;
        Ok(file)
    }

    /// The installer kept in the folder `name`, checked again before it runs.
    fn stored(&self, name: &str) -> Result<(Release, PathBuf), Trouble> {
        let dir = self.place(name);
        let r = self.release(&dir)?;
        r.installer(&dir)?;
        let file = dir.join(r.name());
        Ok((r, file))
    }

    /// Keeps the installer of the running version from `old`, unless it is here.
    fn keep(&self, old: Option<&Path>) {
        let here = self.version_in("current").as_deref() == Some(self.version);
        if let Some(dir) = old.filter(|_| !here)
            && let Ok(r) = self.release(dir)
            && r.list.version == self.version
            && let Ok(bytes) = r.installer(dir)
        {
            let _ = self.lay("current", &r, &bytes);
        }
    }

    /// Installs the newer version in the folder `new`; its version. `old`: a folder
    /// with the installer of the running version, to go back to.
    ///
    /// # Errors
    /// When anything about the files is wrong, nothing ran; when the system's
    /// installer or the new version failed, the version before is there.
    pub(crate) fn put(&self, new: &Path, old: Option<&Path>, hands: &mut Hands<'_>) -> Result<String, Trouble> {
        let _held = self.hold()?;
        let r = self.release(new)?;
        // The version that runs already goes in again only where it is half in: a
        // computer that went off left some of its files, or two versions listed.
        let again = r.list.version == self.version && r.list.issued >= self.seen() && !((hands.whole)(self.version) && (hands.works)(self.version));
        if !again {
            r.forward(self.version, self.seen())?;
        }
        let file = self.lay("next", &r, &r.installer(new)?)?;
        self.keep(old);
        self.see(r.list.issued)?;
        let version = r.list.version.clone();
        let done = (hands.install)(&file);
        if done.is_ok() && (hands.works)(&version) {
            // The same version again is no version to go back to.
            if self.version_in("current").is_some_and(|v| v != version) {
                take_place(&self.place("current"), &self.place("previous"))?;
            }
            take_place(&self.place("next"), &self.place("current"))?;
            return Ok(version);
        }
        // Half in, or in and not running: the one before goes in again.
        if (done.is_ok() || !(hands.works)(self.version))
            && let Ok((_, file)) = self.stored("current")
        {
            let _ = (hands.install)(&file);
        }
        clear(&self.place("next"))?;
        Err(done.err().unwrap_or(Trouble::Unfit(version)))
    }

    /// Puts the version before back; its version.
    ///
    /// # Errors
    /// When none is kept, or the system's installer failed.
    pub(crate) fn back(&self, hands: &mut Hands<'_>) -> Result<String, Trouble> {
        let _held = self.hold()?;
        let (r, file) = self.stored("previous").map_err(|_| Trouble::NoPrevious)?;
        let version = r.list.version;
        if !n333_modkit::manifest::newer(self.version, &version) {
            return Err(Trouble::NoPrevious);
        }
        (hands.install)(&file)?;
        if !(hands.works)(&version) {
            return Err(Trouble::Refused(Refused::Files(format!("{version} does not run"))));
        }
        take_place(&self.place("previous"), &self.place("current"))?;
        Ok(version)
    }
}

#[cfg(test)]
mod tests;
