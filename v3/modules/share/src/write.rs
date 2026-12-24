//! Writing what is handed on: as a folder or as one zip file, under a name of its
//! own until it is whole, and never over what is there.

use crate::say::{Trouble, at};
use std::fs::{File, OpenOptions};
use std::io::{self, BufWriter, Write};
use std::path::{Path, PathBuf};
use std::time::SystemTime;
use zip::write::SimpleFileOptions;
use zip::{CompressionMethod, ZipWriter};

/// How a file is written.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct How {
    /// A person may run it.
    pub(crate) runs: bool,
    /// Made smaller in a zip file. Installers are small already.
    pub(crate) deflate: bool,
}

/// What handing on came to.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Given {
    /// Written now, here.
    Made(PathBuf),
    /// The same, whole, was there already.
    There(PathBuf),
}

impl Given {
    pub(crate) fn path(&self) -> &Path {
        match self {
            Self::Made(p) | Self::There(p) => p,
        }
    }
}

/// The first of `name`, `name-2`, `name-3`... in `into` that nothing has, or the
/// one that `same` says is this already.
pub(crate) fn free_name(into: &Path, name: &str, zip: bool, mut same: impl FnMut(&Path) -> bool) -> Given {
    let suffix = if zip { ".zip" } else { "" };
    let mut n = 1u32;
    loop {
        let p = into.join(if n == 1 { format!("{name}{suffix}") } else { format!("{name}-{n}{suffix}") });
        if std::fs::symlink_metadata(&p).is_err() {
            return Given::Made(p);
        }
        if same(&p) {
            return Given::There(p);
        }
        n += 1;
    }
}

/// A folder or a zip file being written.
pub(crate) struct Sheaf {
    part: Part,
    /// The zip file's writer, and the folder in it everything lies in.
    zip: Option<(ZipWriter<BufWriter<File>>, String)>,
    time: SystemTime,
}

impl Sheaf {
    /// One to be called `name`, in `into`; its files say they are of `time`.
    pub(crate) fn new(into: &Path, name: &str, zip: bool, time: SystemTime) -> Result<Self, Trouble> {
        if zip {
            return Self::file(into, &format!("{name}-unfinished.zip"), name, time);
        }
        Ok(Self { part: Part::folder(into, &format!("{name}-unfinished"))?, zip: None, time })
    }

    /// A zip file written under the name `file`, its files in the folder `dir`.
    pub(crate) fn file(into: &Path, file: &str, dir: &str, time: SystemTime) -> Result<Self, Trouble> {
        let part = Part::file(into, file)?;
        let f = OpenOptions::new().write(true).open(&part.root).map_err(at(&part.root))?;
        Ok(Self { part, zip: Some((ZipWriter::new(BufWriter::new(f)), dir.to_string())), time })
    }

    pub(crate) fn put(&mut self, path: &str, bytes: &[u8], how: How) -> Result<(), Trouble> {
        let root = &self.part.root;
        match &mut self.zip {
            None => self.part.write(path, bytes, how.runs, self.time),
            Some((z, dir)) => {
                let method = if how.deflate { CompressionMethod::Deflated } else { CompressionMethod::Stored };
                // No time: the format's first day, the same whoever writes it.
                let options = SimpleFileOptions::default().compression_method(method).unix_permissions(if how.runs { 0o755 } else { 0o644 });
                z.start_file(format!("{dir}/{path}"), options).map_err(|e| Trouble::Files(format!("{}: {e}", root.display())))?;
                z.write_all(bytes).map_err(at(root))
            }
        }
    }

    /// Ends the zip file.
    fn close(&mut self) -> Result<(), Trouble> {
        let root = &self.part.root;
        if let Some((z, _)) = self.zip.take() {
            let broken = |e: zip::result::ZipError| Trouble::Files(format!("{}: {e}", root.display()));
            let file = z.finish().map_err(broken)?.into_inner().map_err(|e| at(root)(e.into_error()))?;
            // The file itself is of now: a person looks for the newest in their downloads.
            file.sync_all().map_err(at(root))?;
        }
        Ok(())
    }

    /// Whether what lies at `path` is this, byte for byte.
    pub(crate) fn is_as(&mut self, path: &Path) -> bool {
        self.close().is_ok() && same(&self.part.root, path)
    }

    /// Gives it the name it was made for.
    pub(crate) fn finish(mut self, target: &Path) -> Result<(), Trouble> {
        self.close()?;
        self.part.finish(target)
    }
}

/// Whether `a` and `b` are one file, or folders with the same files.
fn same(a: &Path, b: &Path) -> bool {
    if !a.is_dir() {
        let size = |p: &Path| std::fs::symlink_metadata(p).ok().filter(std::fs::Metadata::is_file).map(|m| m.len());
        return size(a).is_some() && size(a) == size(b) && std::fs::read(a).is_ok_and(|x| std::fs::read(b).is_ok_and(|y| x == y));
    }
    let names = |d: &Path| std::fs::read_dir(d).map(|r| r.flatten().map(|e| e.file_name()).collect::<std::collections::BTreeSet<_>>()).unwrap_or_default();
    b.is_dir() && names(a) == names(b) && names(a).iter().all(|n| same(&a.join(n), &b.join(n)))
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
    fn write(&mut self, path: &str, bytes: &[u8], runs: bool, time: SystemTime) -> Result<(), Trouble> {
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
        if runs {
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
