//! The journal on plain files.
//!
//! One directory per node. Each log is one file of length-prefixed records,
//! appended to; the only thing kept in memory is where each record is (16 bytes a
//! record), so a read is one seek. Small named values are one file each, replaced
//! by writing a new file and renaming it over the old one, so a crash leaves
//! either the old value or the new one. Appends are not flushed to the disk one
//! by one: a record lost in a power cut comes back from peers at the next
//! reconciliation.
//!
//! When the engine lets records go ([`Journal::keep`]) and a quarter or more of a
//! log's file is records let go, the log is compacted the same way as a value:
//! the kept records are copied to `<log>.new`, which is flushed to the disk and
//! renamed over the log. A crash or power cut before the rename leaves the old
//! file whole (the partial copy is removed at the next open); after it, the new
//! one, whole. The format does not change, so an older build reads a compacted
//! log, and this one reads any log an older build wrote.

#![forbid(unsafe_code)]

use n333_engine::{Journal, Log};
use std::collections::BTreeMap;
use std::fs::{self, File, OpenOptions};
use std::io::{self, BufWriter, Read, Seek, SeekFrom, Write};
use std::path::{Path, PathBuf};

/// The largest record a log holds; a longer length prefix means a damaged file,
/// and the log is read up to it.
const MAX_RECORD: u32 = 4 * 1024 * 1024;

/// The suffix of a log's compacted copy until it is renamed over the log.
const NEW: &str = ".new";

/// Where one record is.
#[derive(Clone, Copy, Debug)]
struct Rec {
    /// Its position: what the engine holds.
    pos: u32,
    /// Its length, without the prefix.
    len: u32,
    /// The offset of its length prefix in the file.
    off: u64,
}

impl Rec {
    /// Bytes it takes in the file.
    const fn span(&self) -> u64 {
        4 + self.len as u64
    }
}

/// One log file as held in memory.
#[derive(Debug, Default)]
struct LogFile {
    /// The records kept, by position (ascending).
    recs: Vec<Rec>,
    /// The position the next record gets.
    next: u32,
    /// The length of the file.
    end: u64,
}

impl LogFile {
    fn find(&self, pos: u32) -> Option<Rec> {
        self.recs.binary_search_by_key(&pos, |r| r.pos).ok().and_then(|i| self.recs.get(i)).copied()
    }

    /// Bytes of the file that hold records let go.
    fn dead(&self) -> u64 {
        self.end.saturating_sub(self.recs.iter().map(Rec::span).sum())
    }
}

/// A journal in a directory.
#[derive(Debug)]
pub struct FsJournal {
    dir: PathBuf,
    logs: BTreeMap<Log, LogFile>,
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
        Log::Bridge => "bridge.log".into(),
        Log::Crossing => "crossing.log".into(),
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
        "bridge" => Log::Bridge,
        "crossing" => Log::Crossing,
        _ => Log::Leaves(stem.strip_prefix("leaves-")?.parse().ok()?),
    })
}

/// Whether a value key is safe as a file name (keys are made by the engine; the
/// check keeps a bad key from leaving the directory).
fn safe_key(key: &str) -> bool {
    !key.is_empty() && key.len() <= 128 && key.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_')
}

/// Every whole record in a log file, numbered from 0.
fn scan(path: &Path) -> io::Result<LogFile> {
    let mut f = File::open(path)?;
    let len = f.metadata()?.len();
    let mut out = LogFile::default();
    let mut at = 0u64;
    let mut prefix = [0u8; 4];
    while at + 4 <= len {
        f.seek(SeekFrom::Start(at))?;
        f.read_exact(&mut prefix)?;
        let n = u32::from_be_bytes(prefix);
        if n > MAX_RECORD || at + 4 + u64::from(n) > len {
            break;
        }
        out.recs.push(Rec { pos: out.next, len: n, off: at });
        out.next = out.next.checked_add(1).ok_or(io::ErrorKind::InvalidData)?;
        at += 4 + u64::from(n);
    }
    // A torn last record (a crash in the middle of an append) is cut off, so the
    // next append starts at a record boundary.
    if at < len {
        OpenOptions::new().write(true).open(path)?.set_len(at)?;
    }
    out.end = at;
    Ok(out)
}

/// Flushes a directory's entries (the rename of a compacted log) to the disk.
/// Windows cannot open a directory as a file; its renames are written through.
fn sync_dir(dir: &Path) {
    if let Ok(d) = File::open(dir) {
        let _ = d.sync_all();
    }
}

impl FsJournal {
    /// Opens (or creates) the journal in `dir`.
    ///
    /// # Errors
    /// When the directory cannot be created or read.
    pub fn open(dir: &Path) -> io::Result<Self> {
        fs::create_dir_all(dir.join("values"))?;
        let mut logs = BTreeMap::new();
        for entry in fs::read_dir(dir)? {
            let entry = entry?;
            let name = entry.file_name();
            let Some(name) = name.to_str() else { continue };
            if name.strip_suffix(NEW).is_some_and(|n| log_of(n).is_some()) {
                // A compaction that did not reach its rename: the log is whole.
                fs::remove_file(entry.path())?;
            } else if let Some(log) = log_of(name) {
                logs.insert(log, scan(&entry.path())?);
            }
        }
        Ok(Self { dir: dir.to_path_buf(), logs })
    }

    fn path(&self, log: Log) -> PathBuf {
        self.dir.join(log_name(log))
    }

    /// The length of a log's file as this journal holds it (for measurement).
    #[must_use]
    pub fn file_len(&self, log: Log) -> u64 {
        self.logs.get(&log).map_or(0, |l| l.end)
    }

    fn try_append(&mut self, log: Log, bytes: &[u8]) -> io::Result<u32> {
        let n = u32::try_from(bytes.len()).ok().filter(|n| *n <= MAX_RECORD).ok_or(io::ErrorKind::InvalidInput)?;
        let path = self.path(log);
        let mut f = OpenOptions::new().create(true).append(true).open(path)?;
        let off = f.metadata()?.len();
        let mut buf = Vec::with_capacity(4 + bytes.len());
        buf.extend_from_slice(&n.to_be_bytes());
        buf.extend_from_slice(bytes);
        f.write_all(&buf)?;
        let l = self.logs.entry(log).or_default();
        let pos = l.next;
        l.next = pos.checked_add(1).ok_or(io::ErrorKind::InvalidData)?;
        l.recs.push(Rec { pos, len: n, off });
        l.end = off + 4 + u64::from(n);
        Ok(pos)
    }

    fn try_read(&self, log: Log, at: u32) -> io::Result<Vec<u8>> {
        let r = self.logs.get(&log).and_then(|l| l.find(at)).ok_or(io::ErrorKind::NotFound)?;
        let mut f = File::open(self.path(log))?;
        f.seek(SeekFrom::Start(r.off + 4))?;
        let mut out = vec![0u8; usize::try_from(r.len).map_err(|_| io::ErrorKind::InvalidData)?];
        f.read_exact(&mut out)?;
        Ok(out)
    }

    fn try_put(&self, key: &str, bytes: &[u8]) -> io::Result<()> {
        let path = self.dir.join("values").join(key);
        let tmp = self.dir.join("values").join(format!("{key}.new"));
        fs::write(&tmp, bytes)?;
        fs::rename(tmp, path)
    }

    /// Rewrites `log` with its kept records only: copied to the `.new` file,
    /// flushed, renamed over the log. On any failure the log stays as it was.
    fn compact(&mut self, log: Log) -> io::Result<()> {
        let path = self.path(log);
        let Some(l) = self.logs.get(&log) else { return Ok(()) };
        if l.recs.is_empty() {
            fs::remove_file(&path).or_else(|e| if e.kind() == io::ErrorKind::NotFound { Ok(()) } else { Err(e) })?;
            sync_dir(&self.dir);
            if let Some(l) = self.logs.get_mut(&log) {
                l.end = 0;
            }
            return Ok(());
        }
        let tmp = self.dir.join(format!("{}{NEW}", log_name(log)));
        let moved = copy_kept(&path, &tmp, &l.recs);
        let Ok(offsets) = moved.and_then(|o| fs::rename(&tmp, &path).map(|()| o)) else {
            let _ = fs::remove_file(&tmp);
            return Err(io::Error::other("compaction failed"));
        };
        sync_dir(&self.dir);
        if let Some(l) = self.logs.get_mut(&log) {
            for (r, off) in l.recs.iter_mut().zip(&offsets) {
                r.off = *off;
            }
            l.end = l.recs.iter().map(Rec::span).sum();
        }
        Ok(())
    }
}

/// Copies the records `recs` of the log at `from` into a new file at `to`,
/// flushed to the disk; their offsets there.
fn copy_kept(from: &Path, to: &Path, recs: &[Rec]) -> io::Result<Vec<u64>> {
    let mut src = File::open(from)?;
    let mut out = BufWriter::new(File::create(to)?);
    let mut offsets = Vec::with_capacity(recs.len());
    let mut at = 0u64;
    for r in recs {
        src.seek(SeekFrom::Start(r.off))?;
        let copied = io::copy(&mut (&mut src).take(r.span()), &mut out)?;
        if copied != r.span() {
            return Err(io::ErrorKind::UnexpectedEof.into());
        }
        offsets.push(at);
        at += r.span();
    }
    out.into_inner().map_err(io::IntoInnerError::into_error)?.sync_all()?;
    Ok(offsets)
}

impl Journal for FsJournal {
    fn append(&mut self, log: Log, bytes: &[u8]) -> Option<u32> {
        self.try_append(log, bytes).ok()
    }

    fn read(&self, log: Log, at: u32) -> Option<Vec<u8>> {
        self.try_read(log, at).ok()
    }

    fn size(&self, log: Log, at: u32) -> Option<u32> {
        self.logs.get(&log)?.find(at).map(|r| r.len)
    }

    fn positions(&self, log: Log) -> Vec<u32> {
        self.logs.get(&log).map(|l| l.recs.iter().map(|r| r.pos).collect()).unwrap_or_default()
    }

    fn epochs(&self) -> Vec<u64> {
        self.logs.keys().filter_map(|l| if let Log::Leaves(e) = l { Some(*e) } else { None }).collect()
    }

    fn forget(&mut self, epoch: u64) {
        let log = Log::Leaves(epoch);
        self.logs.remove(&log);
        let _ = fs::remove_file(self.path(log));
    }

    fn keep(&mut self, log: Log, live: &[u32]) {
        let Some(l) = self.logs.get_mut(&log) else { return };
        l.recs.retain(|r| live.binary_search(&r.pos).is_ok());
        let kept: u64 = l.recs.iter().map(Rec::span).sum();
        // A quarter: the file stays within 1.25 times what is kept, and each byte
        // kept is copied again only after a quarter of its size was let go.
        let dead = l.dead();
        if dead > 0 && dead.saturating_mul(4) >= kept {
            let _ = self.compact(log);
        }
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
