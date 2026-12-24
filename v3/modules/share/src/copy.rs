//! A copy of 333 as it lies somewhere (a folder, or one zip file), whole or some
//! of it, and writing another one out of it.
//!
//! Only the files the signed list names are ever read, checked or written, each
//! checked against its three digests on the way. So whatever else lies in a folder
//! somebody was given, and whatever this computer holds, stays where it is, and
//! the tenth copy is the first one.

use crate::bag::Bag;
use crate::beside::Others;
use crate::guide;
use crate::say::{Out, Trouble};
use crate::what::{What, is_program};
use crate::write::{Given, How, Sheaf, free_name};
use n333_modkit::copy::{File as Entry, List, MAX_SIG, MAX_TEXT, SIG_NAME, TEXT_NAME};
use n333_modkit::keyset::KeySet;
use std::collections::{BTreeMap, BTreeSet};
use std::io;
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime};

/// Files of a copy this program carries itself, so a part of a copy has them
/// too: the licence every copy of the programs goes with.
const CARRIED: [(&str, &[u8]); 2] = [("LICENSE", LICENSE), ("NOTICE", NOTICE)];
pub(crate) const LICENSE: &[u8] = include_bytes!("../../../../LICENSE");
pub(crate) const NOTICE: &[u8] = include_bytes!("../../../../NOTICE");

/// A copy whose list the release keys signed. Its files are not checked yet, and
/// some may not be there.
pub(crate) struct Copy {
    pub(crate) list: List,
    /// The list and its signatures, byte for byte.
    text: Vec<u8>,
    sig: Vec<u8>,
    /// Where its files are, each with the folder they lie in, with its `/`.
    places: Vec<(Bag, String)>,
}

/// What a copy turned out to hold.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct Found {
    /// Files as they were released.
    pub(crate) good: Vec<Entry>,
    /// Files with a released name and other bytes.
    pub(crate) changed: Vec<String>,
    pub(crate) missing: Vec<String>,
    /// What lies among them and is not 333's.
    pub(crate) others: Others,
}

impl Found {
    /// Whether every file of the copy is there as released.
    pub(crate) const fn whole(&self) -> bool {
        self.changed.is_empty() && self.missing.is_empty()
    }

    /// Whether it holds anything to install or run.
    pub(crate) fn of_use(&self) -> bool {
        self.good.iter().any(|f| is_program(&f.path))
    }
}

/// The folder at `path` that holds a copy's list: itself, or the one folder in
/// it named after a release (what somebody given a drive points at).
fn folder(path: &Path) -> Option<PathBuf> {
    let holds = |p: &Path| p.join(TEXT_NAME).is_file();
    if holds(path) {
        return Some(path.to_path_buf());
    }
    let mut inside: Vec<PathBuf> = std::fs::read_dir(path)
        .ok()?
        .flatten()
        .filter(|e| e.file_name().to_string_lossy().starts_with("333-"))
        .map(|e| e.path())
        .filter(|p| holds(p))
        .collect();
    inside.sort();
    inside.pop()
}

/// Whether `path` is one of the pages that lead whoever is handed a copy.
fn is_guide(path: &str) -> bool {
    path.starts_with("START-HERE")
}

impl Copy {
    /// The list `text` alone, with no file of it.
    pub(crate) fn of_list(text: Vec<u8>, sig: Vec<u8>, keys: &KeySet) -> Option<Self> {
        Some(Self { list: List::signed(&text, &sig, keys)?, text, sig, places: Vec::new() })
    }

    /// The copy at `path`: a folder that is one or holds one, or a zip file.
    ///
    /// # Errors
    /// When there is none, or `keys` did not sign its list.
    pub(crate) fn open(path: &Path, keys: &KeySet) -> Result<Self, Trouble> {
        let none = || Trouble::NotACopy(path.to_path_buf());
        let (mut bag, dir) = if path.is_dir() {
            (Bag::Folder(folder(path).ok_or_else(none)?), String::new())
        } else {
            let mut bag = Bag::open(path)?;
            let Bag::Zip(z) = &mut bag else { return Err(none()) };
            let holds = |n: &str| n.strip_suffix(TEXT_NAME).is_some_and(|d| d.is_empty() || d.matches('/').count() == 1);
            let name = z.file_names().flatten().find(|n| holds(n)).map(std::borrow::Cow::into_owned);
            let dir = name.as_deref().and_then(|n| n.strip_suffix(TEXT_NAME)).ok_or_else(none)?.to_string();
            (bag, dir)
        };
        let mut read = |name: &str, max| bag.read(&format!("{dir}{name}"), max).map_err(|_| none());
        let (text, sig) = (read(TEXT_NAME, MAX_TEXT)?, read(SIG_NAME, MAX_SIG)?);
        let mut copy = Self::of_list(text, sig, keys).ok_or_else(|| Trouble::Unsigned(path.to_path_buf()))?;
        copy.places.push((bag, dir));
        Ok(copy)
    }

    /// The copy whose list is `{dir}333-copy.txt` in what lies at `path`.
    ///
    /// # Errors
    /// As [`Self::open`].
    pub(crate) fn open_in(path: &Path, dir: &str, keys: &KeySet) -> Result<Self, Trouble> {
        let mut bag = Bag::open(path)?;
        let mut read = |name: &str, max| bag.read(&format!("{dir}{name}"), max).map_err(|_| Trouble::Unsigned(path.to_path_buf()));
        let (text, sig) = (read(TEXT_NAME, MAX_TEXT)?, read(SIG_NAME, MAX_SIG)?);
        let mut copy = Self::of_list(text, sig, keys).ok_or_else(|| Trouble::Unsigned(path.to_path_buf()))?;
        copy.places.push((bag, dir.to_string()));
        Ok(copy)
    }

    /// Whether `other` is a copy of the same release, by its list.
    pub(crate) fn same_list(&self, other: &Self) -> bool {
        self.text == other.text
    }

    /// Reads files from where `other`, a copy of the same release, has them too.
    pub(crate) fn join(&mut self, other: Self) {
        self.places.extend(other.places);
    }

    /// Reads the files `at` (their place in the copy, their place in the bag) from
    /// what lies at `path`, before anywhere else.
    pub(crate) fn lay(&mut self, path: &Path, at: BTreeMap<String, String>) {
        if let Ok(b) = Bag::open(path) {
            self.places.insert(0, (Bag::Laid(Box::new(b), at), String::new()));
        }
    }

    /// The list and its signatures as they were signed.
    pub(crate) fn signed(&self) -> [(&'static str, &[u8]); 2] {
        [(TEXT_NAME, &self.text), (SIG_NAME, &self.sig)]
    }

    /// The bytes of `f`, which are the released ones.
    pub(crate) fn read(&mut self, f: &Entry) -> Result<Vec<u8>, Trouble> {
        let mut there = false;
        for (bag, dir) in &mut self.places {
            match bag.read(&format!("{dir}{}", f.path), f.size) {
                Ok(b) if f.matches(&b) => return Ok(b),
                Err(e) if e.kind() == io::ErrorKind::NotFound => {}
                _ => there = true,
            }
        }
        match CARRIED.iter().find(|(n, b)| *n == f.path && f.matches(b)) {
            Some((_, b)) => Ok(b.to_vec()),
            None if there => Err(Trouble::Changed(f.path.clone())),
            None => Err(Trouble::Missing(f.path.clone())),
        }
    }

    /// Whether `f` is here, by its size alone.
    pub(crate) fn has(&mut self, f: &Entry) -> bool {
        CARRIED.iter().any(|(n, b)| *n == f.path && f.matches(b))
            || self.places.iter_mut().any(|(bag, dir)| bag.size(&format!("{dir}{}", f.path)) == Some(f.size))
    }

    /// Its files that `what` is made of.
    pub(crate) fn files_of(&self, what: What) -> Vec<Entry> {
        self.list.files.iter().filter(|f| what.holds(&f.path)).cloned().collect()
    }

    /// How many bytes `what` holds, and how many of them are not here.
    pub(crate) fn sizes(&mut self, what: What) -> (u64, u64) {
        let files = self.files_of(what);
        let sum = |of: &[&Entry]| of.iter().map(|f| f.size).sum();
        let lack: Vec<&Entry> = files.iter().filter(|f| !self.has(f)).collect();
        (sum(&files.iter().collect::<Vec<_>>()), sum(&lack))
    }

    /// Reads every file there and says what each is.
    pub(crate) fn look(&mut self, out: Out) -> Found {
        let (files, total) = (self.list.files.clone(), self.list.size());
        let mut found = Found { others: self.others(), ..Found::default() };
        let mut done = 0;
        for f in files {
            done += f.size;
            match self.read(&f) {
                Ok(_) => found.good.push(f),
                Err(Trouble::Missing(p)) => found.missing.push(p),
                Err(_) => found.changed.push(f.path),
            }
            out.at(done, total);
        }
        // A part of a copy has a guide of its own, which is no released file.
        if !found.missing.is_empty() {
            found.changed.retain(|p| !is_guide(p));
        }
        found
    }

    /// What lies in it beside 333's own files (what desktops and drives leave by
    /// themselves aside).
    pub(crate) fn others(&mut self) -> Others {
        let known: BTreeSet<&str> = self.list.files.iter().map(|f| f.path.as_str()).chain([TEXT_NAME, SIG_NAME]).collect();
        let mut out = Others::default();
        for (bag, dir) in &mut self.places {
            for n in bag.names() {
                // What lies outside the copy's folder is unpacked beside it.
                let inside = n.path.strip_prefix(dir.as_str());
                if !inside.is_some_and(|p| n.plain && known.contains(p)) {
                    out.add(inside.unwrap_or(&n.path).to_string(), n.plain);
                }
            }
        }
        out.planted.sort();
        out.own.sort();
        out
    }

    /// When its files say they were made: the list's time, on every computer.
    fn time(&self) -> SystemTime {
        SystemTime::UNIX_EPOCH + Duration::from_secs(self.list.issued)
    }

    /// What `what` of it is called.
    pub(crate) fn name(&self, what: What) -> String {
        if what == What::All { self.list.folder() } else { format!("{}-{}", self.list.folder(), what.word()) }
    }

    /// Writes `what` of it into `into`, as a folder or as one zip file, and
    /// returns where. A name already taken is left alone: the same there is
    /// enough, anything else gets a neighbour with a number.
    ///
    /// # Errors
    /// When a file is not the released one, or cannot be written; what was
    /// written so far is taken away again.
    pub(crate) fn write(&mut self, what: What, into: &Path, zip: bool, keys: &KeySet, out: Out) -> Result<Given, Trouble> {
        let name = self.name(what);
        let given = free_name(into, &name, zip, |p| self.is_at(p, what, keys));
        if let Given::Made(target) = &given {
            let mut sheaf = Sheaf::new(into, &name, zip, self.time())?;
            self.fill(&mut sheaf, what, zip, out)?;
            sheaf.finish(target)?;
        }
        Ok(given)
    }

    /// Writes the whole copy into the zip file `path`, replacing what is there:
    /// the copy this computer keeps.
    ///
    /// # Errors
    /// As [`Self::write`].
    pub(crate) fn keep_at(&mut self, path: &Path, out: Out) -> Result<(), Trouble> {
        let mut sheaf = Sheaf::file(path.parent().unwrap_or(Path::new(".")), "unfinished.zip", &self.list.folder(), self.time())?;
        self.fill(&mut sheaf, What::All, true, out)?;
        sheaf.finish(path)
    }

    fn fill(&mut self, sheaf: &mut Sheaf, what: What, list_first: bool, out: Out) -> Result<(), Trouble> {
        let mut files = self.files_of(what);
        if what != What::All {
            files.extend(self.list.files.iter().filter(|f| CARRIED.iter().any(|(n, b)| *n == f.path && f.matches(b))).cloned());
        }
        let total = files.iter().map(|f| f.size).sum();
        // In a zip file the list comes first: a reader finds what the file is
        // without reading it all. In a folder it comes last: one cut short is not
        // a copy by any reader's eye.
        if list_first {
            for (n, b) in self.signed() {
                sheaf.put(n, b, How::default())?;
            }
        }
        if what != What::All {
            for (n, page) in guide::pages(&self.list.version, guide::Page::Part(what)) {
                sheaf.put(n, page.as_bytes(), How::default())?;
            }
        }
        let mut done = 0;
        for f in &files {
            let bytes = self.read(f)?;
            sheaf.put(&f.path, &bytes, How { runs: runs(&f.path), deflate: false })?;
            done += f.size;
            out.at(done, total);
        }
        if !list_first {
            for (n, b) in self.signed().into_iter().rev() {
                sheaf.put(n, b, How::default())?;
            }
        }
        Ok(())
    }

    /// Whether `path` is `what` of this very copy, whole.
    fn is_at(&self, path: &Path, what: What, keys: &KeySet) -> bool {
        Self::open(path, keys).is_ok_and(|mut c| c.same_list(self) && c.others().planted.is_empty() && self.files_of(what).iter().all(|f| c.read(f).is_ok()))
    }
}

/// Whether a person may run the file at `path` of a copy as it lies there.
fn runs(path: &str) -> bool {
    path.starts_with("nano/") && is_program(path)
}
