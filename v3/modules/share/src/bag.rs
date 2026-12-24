//! What a person was given or keeps, as files with names: a folder, a zip file,
//! or one file alone. Reading it follows no link and runs nothing.

use crate::beside;
use crate::say::{Trouble, at};
use std::collections::BTreeMap;
use std::fs::File;
use std::io::{self, Read, Seek, SeekFrom};
use std::path::{Path, PathBuf};
use zip::ZipArchive;

/// The most files looked at in a folder: somebody's whole Downloads folder is
/// more than a copy, and what is 333's lies near its top.
const MOST: usize = 20_000;
/// How deep a folder is looked into.
const DEEP: usize = 8;

/// Where files lie together.
pub(crate) enum Bag {
    /// A folder.
    Folder(PathBuf),
    /// A zip file.
    Zip(Box<ZipArchive<File>>),
    /// One file.
    One(PathBuf),
    /// Files of another bag under names of their own.
    Laid(Box<Self>, BTreeMap<String, String>),
}

/// One name in it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Name {
    /// Its path, parts joined with `/`.
    pub(crate) path: String,
    pub(crate) size: u64,
    /// A plain file, not a link or a device.
    pub(crate) plain: bool,
}

/// Reads at most `max` bytes.
pub(crate) fn read_up_to(r: impl Read, max: u64) -> io::Result<Vec<u8>> {
    let mut out = Vec::new();
    r.take(max.saturating_add(1)).read_to_end(&mut out)?;
    if u64::try_from(out.len()).is_ok_and(|n| n <= max) { Ok(out) } else { Err(io::Error::other("larger than it may be")) }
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

impl Bag {
    /// What lies at `path`.
    ///
    /// # Errors
    /// When nothing does, or it is a zip file with two files of one name.
    pub(crate) fn open(path: &Path) -> Result<Self, Trouble> {
        let none = || Trouble::NotACopy(path.to_path_buf());
        if path.is_dir() {
            return Ok(Self::Folder(path.to_path_buf()));
        }
        let mut file = File::open(path).map_err(|e| if e.kind() == io::ErrorKind::NotFound { none() } else { at(path)(e) })?;
        let mut head = [0; 4];
        let zip = file.read_exact(&mut head).is_ok() && head == *b"PK\x03\x04";
        file.rewind().map_err(at(path))?;
        if !zip {
            return Ok(Self::One(path.to_path_buf()));
        }
        let said = said_to_hold(&mut file).map_err(|_| none())?;
        let z = ZipArchive::new(file).map_err(|_| none())?;
        if z.len() == said { Ok(Self::Zip(Box::new(z))) } else { Err(none()) }
    }

    /// Every name in it, what desktops and drives leave by themselves aside, in
    /// path order.
    pub(crate) fn names(&mut self) -> Vec<Name> {
        let mut out = Vec::new();
        match self {
            Self::Folder(root) => {
                let mut todo = vec![(root.clone(), String::new(), 0)];
                while let Some((dir, at, deep)) = todo.pop() {
                    for e in std::fs::read_dir(&dir).into_iter().flatten().flatten() {
                        let name = e.file_name().to_string_lossy().into_owned();
                        let path = format!("{at}{name}");
                        // Of the entry itself: a link is never followed.
                        let kind = e.file_type().ok();
                        if kind.is_some_and(|t| t.is_dir()) {
                            if deep < DEEP && !(at.is_empty() && beside::of_the_drive(&name)) {
                                todo.push((e.path(), format!("{path}/"), deep + 1));
                            }
                        } else if out.len() < MOST {
                            out.push(Name { path, size: e.metadata().map_or(0, |m| m.len()), plain: kind.is_some_and(|t| t.is_file()) });
                        }
                    }
                }
            }
            Self::Zip(z) => {
                for i in 0..z.len() {
                    // Its raw name: nothing is unpacked by it.
                    if let Ok(f) = z.by_index_raw(i)
                        && !f.is_dir()
                    {
                        let link = f.unix_mode().is_some_and(|m| m & 0o170_000 == 0o120_000);
                        out.push(Name { path: f.name().map_or_else(|_| String::new(), |n| n.to_string()), size: f.size(), plain: !link });
                    }
                }
            }
            Self::One(p) => {
                let path = p.file_name().unwrap_or_default().to_string_lossy().into_owned();
                out.push(Name { path, size: std::fs::metadata(p).map_or(0, |m| m.len()), plain: true });
            }
            Self::Laid(..) => {}
        }
        let left = |me: &mut Self, n: &Name| n.plain && beside::of_a_desktop(&n.path, || me.head(&n.path));
        out.retain(|n| !left(self, n));
        out.sort_by(|a, b| a.path.cmp(&b.path));
        out
    }

    /// The bytes of the file `name`, at most `max`.
    ///
    /// # Errors
    /// `NotFound` when there is none; else when it cannot be read whole.
    pub(crate) fn read(&mut self, name: &str, max: u64) -> io::Result<Vec<u8>> {
        match self {
            Self::Folder(root) => File::open(root.join(name)).and_then(|f| read_up_to(f, max)),
            Self::Zip(z) => match z.by_name(name) {
                Ok(f) => read_up_to(f, max),
                Err(zip::result::ZipError::FileNotFound) => Err(io::ErrorKind::NotFound.into()),
                Err(e) => Err(io::Error::other(e)),
            },
            Self::One(p) if p.file_name().is_some_and(|n| n.to_string_lossy() == name) => File::open(p).and_then(|f| read_up_to(f, max)),
            Self::One(_) => Err(io::ErrorKind::NotFound.into()),
            Self::Laid(b, at) => at.get(name).ok_or_else(|| io::ErrorKind::NotFound.into()).and_then(|n| b.read(n, max)),
        }
    }

    /// The size of the file `name`, when it is there.
    pub(crate) fn size(&mut self, name: &str) -> Option<u64> {
        match self {
            Self::Folder(root) => std::fs::metadata(root.join(name)).ok().filter(std::fs::Metadata::is_file).map(|m| m.len()),
            Self::Zip(z) => z.by_name(name).ok().map(|f| f.size()),
            Self::One(p) => std::fs::metadata(p).ok().map(|m| m.len()),
            Self::Laid(b, at) => b.size(at.get(name)?),
        }
    }

    /// The first bytes of a file.
    fn head(&mut self, name: &str) -> Vec<u8> {
        let first = |r: &mut dyn Read| {
            let mut out = Vec::new();
            let _ = r.take(4).read_to_end(&mut out);
            out
        };
        match self {
            Self::Folder(root) => File::open(root.join(name)).map(|mut f| first(&mut f)).unwrap_or_default(),
            Self::Zip(z) => z.by_name(name).map(|mut f| first(&mut f)).unwrap_or_default(),
            Self::One(p) => File::open(p).map(|mut f| first(&mut f)).unwrap_or_default(),
            Self::Laid(..) => Vec::new(),
        }
    }
}
