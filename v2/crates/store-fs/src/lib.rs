//! The journal on plain files.
//!
//! One directory per node. Each log is one append-only file of length-prefixed
//! records; the only thing kept in memory is each log's record offsets (8 bytes a
//! record), so a read is one seek. Small named values are one file each, replaced by
//! writing a new file and renaming it over the old one, so a crash leaves either the
//! old value or the new one. Appends are not flushed to the disk one by one: a
//! record lost in a power cut comes back from peers at the next reconciliation.

#![forbid(unsafe_code)]

use n333_engine::{Journal, Log};
use std::collections::BTreeMap;
use std::fs::{self, File, OpenOptions};
use std::io::{self, Read, Seek, SeekFrom, Write};
use std::path::{Path, PathBuf};

/// The largest record a log holds; a longer length prefix means a damaged file,
/// and the log is read up to it.
const MAX_RECORD: u32 = 4 * 1024 * 1024;

/// A journal in a directory.
#[derive(Debug)]
pub struct FsJournal {
    dir: PathBuf,
    offsets: BTreeMap<Log, Vec<u64>>,
}

/// The file name of a log.
fn log_name(log: Log) -> String {
    match log {
        Log::Inception => "inception.log".into(),
        Log::Address => "address.log".into(),
        Log::Batch => "batch.log".into(),
        Log::Equivocation => "equivocation.log".into(),
        Log::Leaves(e) => format!("leaves-{e}.log"),
        Log::Rotation => "rotation.log".into(),
    }
}

/// The log a file name stands for.
fn log_of(name: &str) -> Option<Log> {
    let stem = name.strip_suffix(".log")?;
    Some(match stem {
        "inception" => Log::Inception,
        "address" => Log::Address,
        "batch" => Log::Batch,
        "equivocation" => Log::Equivocation,
        "rotation" => Log::Rotation,
        _ => Log::Leaves(stem.strip_prefix("leaves-")?.parse().ok()?),
    })
}

/// Whether a value key is safe as a file name (keys are made by the engine; the
/// check keeps a bad key from leaving the directory).
fn safe_key(key: &str) -> bool {
    !key.is_empty() && key.len() <= 128 && key.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_')
}

/// The offsets of every whole record in a log file.
fn scan(path: &Path) -> io::Result<Vec<u64>> {
    let mut f = File::open(path)?;
    let len = f.metadata()?.len();
    let mut out = Vec::new();
    let mut at = 0u64;
    let mut prefix = [0u8; 4];
    while at + 4 <= len {
        f.seek(SeekFrom::Start(at))?;
        f.read_exact(&mut prefix)?;
        let n = u32::from_be_bytes(prefix);
        if n > MAX_RECORD || at + 4 + u64::from(n) > len {
            break;
        }
        out.push(at);
        at += 4 + u64::from(n);
    }
    // A torn last record (a crash in the middle of an append) is cut off, so the
    // next append starts at a record boundary.
    if at < len {
        OpenOptions::new().write(true).open(path)?.set_len(at)?;
    }
    Ok(out)
}

impl FsJournal {
    /// Opens (or creates) the journal in `dir`.
    ///
    /// # Errors
    /// When the directory cannot be created or read.
    pub fn open(dir: &Path) -> io::Result<Self> {
        fs::create_dir_all(dir.join("values"))?;
        let mut offsets = BTreeMap::new();
        for entry in fs::read_dir(dir)? {
            let entry = entry?;
            let name = entry.file_name();
            if let Some(log) = name.to_str().and_then(log_of) {
                offsets.insert(log, scan(&entry.path())?);
            }
        }
        Ok(Self { dir: dir.to_path_buf(), offsets })
    }

    fn path(&self, log: Log) -> PathBuf {
        self.dir.join(log_name(log))
    }

    fn try_append(&mut self, log: Log, bytes: &[u8]) -> io::Result<u32> {
        let n = u32::try_from(bytes.len()).ok().filter(|n| *n <= MAX_RECORD).ok_or(io::ErrorKind::InvalidInput)?;
        let path = self.path(log);
        let mut f = OpenOptions::new().create(true).append(true).open(path)?;
        let at = f.metadata()?.len();
        let mut buf = Vec::with_capacity(4 + bytes.len());
        buf.extend_from_slice(&n.to_be_bytes());
        buf.extend_from_slice(bytes);
        f.write_all(&buf)?;
        let list = self.offsets.entry(log).or_default();
        list.push(at);
        u32::try_from(list.len() - 1).map_err(|_| io::ErrorKind::InvalidData.into())
    }

    fn try_read(&self, log: Log, at: u32) -> io::Result<Vec<u8>> {
        let offset = self.offsets.get(&log).and_then(|l| l.get(usize::try_from(at).ok()?)).copied().ok_or(io::ErrorKind::NotFound)?;
        let mut f = File::open(self.path(log))?;
        f.seek(SeekFrom::Start(offset))?;
        let mut prefix = [0u8; 4];
        f.read_exact(&mut prefix)?;
        let mut out = vec![0u8; usize::try_from(u32::from_be_bytes(prefix)).map_err(|_| io::ErrorKind::InvalidData)?];
        f.read_exact(&mut out)?;
        Ok(out)
    }

    fn try_put(&self, key: &str, bytes: &[u8]) -> io::Result<()> {
        let path = self.dir.join("values").join(key);
        let tmp = self.dir.join("values").join(format!("{key}.new"));
        fs::write(&tmp, bytes)?;
        fs::rename(tmp, path)
    }
}

impl Journal for FsJournal {
    fn append(&mut self, log: Log, bytes: &[u8]) -> Option<u32> {
        self.try_append(log, bytes).ok()
    }

    fn read(&self, log: Log, at: u32) -> Option<Vec<u8>> {
        self.try_read(log, at).ok()
    }

    fn size(&self, log: Log, at: u32) -> Option<u32> {
        let list = self.offsets.get(&log)?;
        let i = usize::try_from(at).ok()?;
        match (list.get(i), list.get(i + 1)) {
            // From the offsets in memory; only the last record's prefix is read.
            (Some(a), Some(b)) => u32::try_from(b.checked_sub(*a)?.checked_sub(4)?).ok(),
            (Some(a), None) => {
                let mut f = File::open(self.path(log)).ok()?;
                f.seek(SeekFrom::Start(*a)).ok()?;
                let mut prefix = [0u8; 4];
                f.read_exact(&mut prefix).ok()?;
                Some(u32::from_be_bytes(prefix))
            }
            _ => None,
        }
    }

    fn positions(&self, log: Log) -> Vec<u32> {
        let n = self.offsets.get(&log).map_or(0, Vec::len);
        (0..u32::try_from(n).unwrap_or(u32::MAX)).collect()
    }

    fn epochs(&self) -> Vec<u64> {
        self.offsets.keys().filter_map(|l| if let Log::Leaves(e) = l { Some(*e) } else { None }).collect()
    }

    fn forget(&mut self, epoch: u64) {
        let log = Log::Leaves(epoch);
        self.offsets.remove(&log);
        let _ = fs::remove_file(self.path(log));
    }

    fn put(&mut self, key: &str, bytes: &[u8]) {
        if safe_key(key) {
            let _ = self.try_put(key, bytes);
        }
    }

    fn get(&self, key: &str) -> Option<Vec<u8>> {
        safe_key(key).then(|| fs::read(self.dir.join("values").join(key)).ok()).flatten()
    }

    fn remove(&mut self, key: &str) {
        if safe_key(key) {
            let _ = fs::remove_file(self.dir.join("values").join(key));
        }
    }
}
