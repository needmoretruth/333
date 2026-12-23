//! A copy of 333 as it lies somewhere (a folder, or one zip file), and writing
//! another one out of it.
//!
//! Only the files the signed list names are ever read, checked or written, each
//! checked against its three digests on the way. So whatever else lies in a folder
//! somebody was given, and whatever this computer holds, stays where it is, and
//! the tenth copy is the first one.

use crate::beside::{self, Others};
use crate::say::{Out, Trouble, at};
use n333_modkit::copy::{File as Entry, List, MAX_SIG, MAX_TEXT, SIG_NAME, TEXT_NAME};
use n333_modkit::keyset::KeySet;
use std::collections::BTreeSet;
use std::fs::{File, OpenOptions};
use std::io::{self, Read, Seek, SeekFrom, Write};
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime};
use zip::write::SimpleFileOptions;
use zip::{CompressionMethod, ZipArchive, ZipWriter};

/// Where the bytes of a copy are.
enum Place {
    Folder(PathBuf),
    /// The archive and the folder its files lie in, with its `/`.
    Zip(Box<ZipArchive<File>>, String),
}

/// A copy whose list the release keys signed. Its files are not checked yet.
pub(crate) struct Copy {
    pub(crate) list: List,
    /// The list and its signatures, byte for byte.
    text: Vec<u8>,
    sig: Vec<u8>,
    place: Place,
}

/// Reads at most `max` bytes.
fn read_up_to(r: impl Read, max: u64) -> io::Result<Vec<u8>> {
    let mut out = Vec::new();
    r.take(max.saturating_add(1)).read_to_end(&mut out)?;
    if u64::try_from(out.len()).is_ok_and(|n| n <= max) { Ok(out) } else { Err(io::Error::other("larger than it may be")) }
}

fn from_zip(z: &mut ZipArchive<File>, name: &str, max: u64) -> io::Result<Vec<u8>> {
    match z.by_name(name) {
        Ok(f) => read_up_to(f, max),
        Err(zip::result::ZipError::FileNotFound) => Err(io::ErrorKind::NotFound.into()),
        Err(e) => Err(io::Error::other(e)),
    }
}

/// The first bytes of a file.
fn head_of(r: impl Read) -> io::Result<Vec<u8>> {
    let mut out = Vec::new();
    r.take(4).read_to_end(&mut out)?;
    Ok(out)
}

/// How many files the end of the zip file `f` says it holds. The reader keeps
/// one file of each name, while another program may unpack the other one.
fn said_to_hold(f: &mut File) -> io::Result<usize> {
    const END: &[u8] = b"PK\x05\x06";
    let size = f.metadata()?.len();
    f.seek(SeekFrom::Start(size.saturating_sub(22 + 65_535)))?;
    let mut tail = Vec::new();
    f.read_to_end(&mut tail)?;
    f.rewind()?;
    let at = tail.windows(END.len()).rposition(|w| w == END).ok_or(io::ErrorKind::InvalidData)?;
    match tail.get(at + 10..at + 12) {
        Some(&[a, b]) => Ok(usize::from(u16::from_le_bytes([a, b]))),
        _ => Err(io::ErrorKind::InvalidData.into()),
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

impl Copy {
    /// The copy at `path`: a folder that is one or holds one, or a zip file.
    ///
    /// # Errors
    /// When there is none, or `keys` did not sign its list.
    pub(crate) fn open(path: &Path, keys: &KeySet) -> Result<Self, Trouble> {
        let none = || Trouble::NotACopy(path.to_path_buf());
        let (text, sig, place) = if path.is_dir() {
            let dir = folder(path).ok_or_else(none)?;
            let read = |name: &str, max| File::open(dir.join(name)).and_then(|f| read_up_to(f, max)).map_err(|_| none());
            (read(TEXT_NAME, MAX_TEXT)?, read(SIG_NAME, MAX_SIG)?, Place::Folder(dir))
        } else {
            let mut file = File::open(path).map_err(|e| if e.kind() == std::io::ErrorKind::NotFound { none() } else { at(path)(e) })?;
            let said = said_to_hold(&mut file).map_err(|_| none())?;
            let mut z = ZipArchive::new(file).map_err(|_| none())?;
            if z.len() != said {
                return Err(none());
            }
            let holds = |n: &str| n.strip_suffix(TEXT_NAME).is_some_and(|d| d.is_empty() || d.matches('/').count() == 1);
            let name = z.file_names().flatten().find(|n| holds(n)).map(std::borrow::Cow::into_owned);
            let dir = name.as_deref().and_then(|n| n.strip_suffix(TEXT_NAME)).ok_or_else(none)?.to_string();
            let mut read = |name: &str, max| from_zip(&mut z, &format!("{dir}{name}"), max).map_err(|_| none());
            (read(TEXT_NAME, MAX_TEXT)?, read(SIG_NAME, MAX_SIG)?, Place::Zip(Box::new(z), dir))
        };
        let list = List::signed(&text, &sig, keys).ok_or_else(|| Trouble::Unsigned(path.to_path_buf()))?;
        Ok(Self { list, text, sig, place })
    }

    /// The bytes of `f`, which are the released ones.
    fn read(&mut self, f: &Entry) -> Result<Vec<u8>, Trouble> {
        let got = match &mut self.place {
            Place::Folder(dir) => File::open(dir.join(&f.path)).and_then(|r| read_up_to(r, f.size)),
            Place::Zip(z, dir) => from_zip(z, &format!("{dir}{}", f.path), f.size),
        };
        match got {
            Ok(b) if f.matches(&b) => Ok(b),
            Err(e) if e.kind() == io::ErrorKind::NotFound => Err(Trouble::Missing(f.path.clone())),
            _ => Err(Trouble::Changed(f.path.clone())),
        }
    }

    /// Checks every file, and that nothing was slipped in among them.
    ///
    /// # Errors
    /// The first file that is missing, not the released one, or not 333's.
    pub(crate) fn check(&mut self, out: Out) -> Result<(), Trouble> {
        self.unmixed()?;
        let (files, total) = (self.list.files.clone(), self.list.size());
        let mut done = 0;
        for f in &files {
            self.read(f)?;
            done += f.size;
            out.at(done, total);
        }
        Ok(())
    }

    /// What lies in it beside 333's own files (what desktops and drives leave by
    /// themselves aside).
    pub(crate) fn others(&mut self) -> Others {
        let known: BTreeSet<&str> = self.list.files.iter().map(|f| f.path.as_str()).chain([TEXT_NAME, SIG_NAME]).collect();
        let mut out = Others::default();
        match &mut self.place {
            Place::Folder(root) => {
                let mut todo = vec![(root.clone(), String::new())];
                while let Some((dir, at)) = todo.pop() {
                    for e in std::fs::read_dir(&dir).into_iter().flatten().flatten() {
                        let name = e.file_name().to_string_lossy().into_owned();
                        let path = format!("{at}{name}");
                        // Of the entry itself: a link is never followed.
                        let kind = e.file_type().ok();
                        if kind.is_some_and(|t| t.is_dir()) {
                            if !(at.is_empty() && beside::of_the_drive(&name)) {
                                todo.push((e.path(), format!("{path}/")));
                            }
                        } else if !known.contains(path.as_str()) {
                            let head = || File::open(e.path()).and_then(head_of).unwrap_or_default();
                            out.add(path, kind.is_some_and(|t| t.is_file()), head);
                        }
                    }
                }
            }
            Place::Zip(z, root) => {
                let names: Vec<String> = z.file_names().flatten().map(std::borrow::Cow::into_owned).filter(|n| !n.ends_with('/')).collect();
                for name in names {
                    // What lies outside the copy's folder is unpacked beside it.
                    let path = name.strip_prefix(root.as_str()).unwrap_or(&name).to_string();
                    if name.starts_with(root.as_str()) && known.contains(path.as_str()) {
                        continue;
                    }
                    let head = || z.by_name(&name).map_err(io::Error::other).and_then(head_of).unwrap_or_default();
                    out.add(path, true, head);
                }
            }
        }
        out.planted.sort();
        out.own.sort();
        out
    }

    /// Refuses a copy with something in it that a person could take for 333's.
    ///
    /// # Errors
    /// The first such file.
    pub(crate) fn unmixed(&mut self) -> Result<(), Trouble> {
        self.others().planted.into_iter().next().map_or(Ok(()), |p| Err(Trouble::Extra(p)))
    }

    /// When its files say they were made: the list's time, on every computer.
    fn time(&self) -> SystemTime {
        SystemTime::UNIX_EPOCH + Duration::from_secs(self.list.issued)
    }

    /// Writes it as a folder in `into` and returns where. A name already taken
    /// is left alone: the same copy there is enough, anything else gets a
    /// neighbour with a number.
    ///
    /// # Errors
    /// When a file is not the released one, or cannot be written; what was
    /// written so far is taken away again.
    pub(crate) fn write_folder(&mut self, into: &Path, keys: &KeySet, out: Out) -> Result<Given, Trouble> {
        let name = self.list.folder();
        let target = match free_name(into, &name, "", |p| self.is_at(p, keys)) {
            Free::There(p) => return Ok(Given::There(p)),
            Free::At(p) => p,
        };
        let mut part = Part::folder(into, &format!("{name}-unfinished"))?;
        let (files, total, time) = (self.list.files.clone(), self.list.size(), self.time());
        let mut done = 0;
        for f in &files {
            let bytes = self.read(f)?;
            part.write(&f.path, &bytes, time)?;
            done += f.size;
            out.at(done, total);
        }
        // The list last: a folder cut short is not a copy by any reader's eye.
        part.write(SIG_NAME, &self.sig, time)?;
        part.write(TEXT_NAME, &self.text, time)?;
        part.finish(&target)?;
        Ok(Given::Made(target))
    }

    /// Writes it as one zip file in `into`, as [`Self::write_folder`] does.
    ///
    /// # Errors
    /// As [`Self::write_folder`].
    pub(crate) fn write_zip(&mut self, into: &Path, keys: &KeySet, out: Out) -> Result<Given, Trouble> {
        let name = self.list.folder();
        let target = match free_name(into, &name, ".zip", |p| self.is_at(p, keys)) {
            Free::There(p) => return Ok(Given::There(p)),
            Free::At(p) => p,
        };
        let mut part = Part::file(into, &format!("{name}-unfinished.zip"))?;
        self.zip_into(&mut part, out)?;
        part.finish(&target)?;
        Ok(Given::Made(target))
    }

    /// Writes the zip into `path`, replacing what is there: the copy this
    /// computer keeps.
    ///
    /// # Errors
    /// As [`Self::write_folder`].
    pub(crate) fn keep_at(&mut self, path: &Path, out: Out) -> Result<(), Trouble> {
        let dir = path.parent().unwrap_or(Path::new("."));
        let mut part = Part::file(dir, "unfinished.zip")?;
        self.zip_into(&mut part, out)?;
        part.finish(path)
    }

    fn zip_into(&mut self, part: &mut Part, out: Out) -> Result<(), Trouble> {
        let root = part.root.clone();
        let file = OpenOptions::new().write(true).open(&root).map_err(at(&root))?;
        let mut z = ZipWriter::new(io::BufWriter::new(file));
        let broken = |e: zip::result::ZipError| Trouble::Files(format!("{}: {e}", root.display()));
        let dir = self.list.folder();
        let (files, total) = (self.list.files.clone(), self.list.size());
        let mut done = 0;
        // The list first: a reader finds what the file is without reading it all.
        let mut put = |path: &str, bytes: &[u8]| -> Result<(), Trouble> {
            // No time: the format's first day, the same whoever writes it.
            let how = SimpleFileOptions::default().compression_method(CompressionMethod::Stored).unix_permissions(mode(path));
            z.start_file(format!("{dir}/{path}"), how).map_err(broken)?;
            z.write_all(bytes).map_err(at(&root))
        };
        put(TEXT_NAME, &self.text)?;
        put(SIG_NAME, &self.sig)?;
        for f in &files {
            let bytes = self.read(f)?;
            put(&f.path, &bytes)?;
            done += f.size;
            out.at(done, total);
        }
        let file = z.finish().map_err(broken)?.into_inner().map_err(|e| at(&root)(e.into_error()))?;
        file.set_modified(self.time()).and_then(|()| file.sync_all()).map_err(at(&root))
    }

    /// Whether `path` is this very copy, whole.
    fn is_at(&self, path: &Path, keys: &KeySet) -> bool {
        Self::open(path, keys).is_ok_and(|mut c| c.text == self.text && c.unmixed().is_ok() && c.check_quietly())
    }

    fn check_quietly(&mut self) -> bool {
        let files = self.list.files.clone();
        files.iter().all(|f| self.read(f).is_ok())
    }
}

/// What giving a copy came to.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Given {
    /// Written now, here.
    Made(PathBuf),
    /// The same copy, whole, was there already.
    There(PathBuf),
}

enum Free {
    At(PathBuf),
    There(PathBuf),
}

/// The first of `name`, `name-2`, `name-3`... in `into` that nothing has, or the
/// one that `same` says is this copy already.
fn free_name(into: &Path, name: &str, suffix: &str, same: impl Fn(&Path) -> bool) -> Free {
    let mut n = 1u32;
    loop {
        let p = into.join(if n == 1 { format!("{name}{suffix}") } else { format!("{name}-{n}{suffix}") });
        if std::fs::symlink_metadata(&p).is_err() {
            return Free::At(p);
        }
        if same(&p) {
            return Free::There(p);
        }
        n += 1;
    }
}

/// Whether a person may run the file at `path` of a copy as it lies there.
fn runs(path: &str) -> bool {
    path.strip_prefix("nano/").is_some_and(|n| n.starts_with("333-nano-") || n.starts_with(n333_modkit::PROGRAM_PREFIX))
}

fn mode(path: &str) -> u32 {
    if runs(path) { 0o755 } else { 0o644 }
}

/// What is being written, under a name of its own until it is whole. Dropped
/// before that, it takes away the files it made and nothing else.
struct Part {
    root: PathBuf,
    files: Vec<PathBuf>,
    dirs: Vec<PathBuf>,
    done: bool,
}

impl Part {
    /// A new folder `name` in `into`, or `name-2`... when that is taken.
    fn folder(into: &Path, name: &str) -> Result<Self, Trouble> {
        let root = Self::first_free(into, name, |p| std::fs::create_dir(p))?;
        Ok(Self { dirs: vec![root.clone()], root, files: Vec::new(), done: false })
    }

    fn file(into: &Path, name: &str) -> Result<Self, Trouble> {
        let root = Self::first_free(into, name, |p| OpenOptions::new().write(true).create_new(true).open(p).map(drop))?;
        Ok(Self { files: vec![root.clone()], root, dirs: Vec::new(), done: false })
    }

    fn first_free(into: &Path, name: &str, make: impl Fn(&Path) -> io::Result<()>) -> Result<PathBuf, Trouble> {
        let mut n = 1u32;
        loop {
            let p = into.join(if n == 1 { name.to_string() } else { format!("{n}-{name}") });
            match make(&p) {
                Ok(()) => return Ok(p),
                Err(e) if e.kind() == io::ErrorKind::AlreadyExists && n < 1000 => n += 1,
                Err(e) => return Err(at(&p)(e)),
            }
        }
    }

    /// Writes `bytes` at `path` in the folder, onto the drive, and reads them
    /// back.
    fn write(&mut self, path: &str, bytes: &[u8], time: SystemTime) -> Result<(), Trouble> {
        let mut dir = self.root.clone();
        let mut parts = path.split('/').peekable();
        while let Some(p) = parts.next() {
            if parts.peek().is_none() {
                break;
            }
            dir.push(p);
            if !self.dirs.contains(&dir) {
                std::fs::create_dir(&dir).map_err(at(&dir))?;
                self.dirs.push(dir.clone());
            }
        }
        let to = self.root.join(path);
        let mut f = OpenOptions::new().write(true).create_new(true).open(&to).map_err(at(&to))?;
        self.files.push(to.clone());
        f.write_all(bytes).map_err(at(&to))?;
        // A drive without modes or with coarse times still holds the same bytes.
        if runs(path) {
            let _ = n333_modkit::os::make_executable(&to);
        }
        let _ = f.set_modified(time);
        f.sync_all().map_err(at(&to))?;
        drop(f);
        if std::fs::read(&to).map_err(at(&to))? == bytes {
            Ok(())
        } else {
            Err(Trouble::Files(format!("{}: the drive did not keep what was written", to.display())))
        }
    }

    /// Gives it the name it was made for.
    fn finish(mut self, target: &Path) -> Result<(), Trouble> {
        std::fs::rename(&self.root, target).map_err(at(target))?;
        self.done = true;
        // The new name on the drive too, before anyone pulls it out.
        #[cfg(unix)]
        if let Some(d) = target.parent().and_then(|p| File::open(p).ok()) {
            let _ = d.sync_all();
        }
        Ok(())
    }
}

impl Drop for Part {
    fn drop(&mut self) {
        if !self.done {
            for f in &self.files {
                let _ = std::fs::remove_file(f);
            }
            for d in self.dirs.iter().rev() {
                let _ = std::fs::remove_dir(d);
            }
        }
    }
}
