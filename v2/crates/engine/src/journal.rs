//! Where records live: the engine's view of storage.
//!
//! The engine keeps only the watch table in memory; every record (with its signature of
//! 29,792 bytes) is written through this trait and read back by position when
//! needed. `n333-store-fs` implements it on files; [`MemJournal`] implements it in
//! memory for tests and measurements.

use alloc::collections::BTreeMap;
use alloc::string::String;
use alloc::vec::Vec;
use core::cell::Cell;

/// One append-only log of records.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Log {
    /// Identity documents of the watched identities (copied out of their address
    /// records, so a key is read without reading a signature).
    Inception,
    /// Address statements (signed).
    Address,
    /// Batch records (signed): the anchors of later presence chains. Kept for good.
    Batch,
    /// Equivocation proofs (unsigned pairs of signed records). Kept for good.
    Equivocation,
    /// The leaves of one epoch this node received, with whole paths. Forgotten two
    /// epochs later: a nano node keeps its counts, an archive keeps everything.
    Leaves(u64),
    /// Rotations and retirements (signed); the newest of an identity counts.
    /// Kept for good: a retired identity stays retired.
    Rotation,
}

/// Storage as the engine needs it.
pub trait Journal {
    /// Appends a record; returns its position, or `None` if storage failed.
    fn append(&mut self, log: Log, bytes: &[u8]) -> Option<u32>;
    /// The record at `at`.
    fn read(&self, log: Log, at: u32) -> Option<Vec<u8>>;
    /// The length of the record at `at`. A journal that knows it without reading
    /// the record says so (frames are planned before their records are read).
    fn size(&self, log: Log, at: u32) -> Option<u32> {
        self.read(log, at).and_then(|b| u32::try_from(b.len()).ok())
    }
    /// The positions of every record of `log`, in order.
    fn positions(&self, log: Log) -> Vec<u32>;
    /// The epochs that have leaf logs.
    fn epochs(&self) -> Vec<u64>;
    /// Forgets the leaves of a closed epoch.
    fn forget(&mut self, epoch: u64);
    /// Stores a small named value (the observation record, the genesis, the
    /// checkpoints of a presence chain).
    fn put(&mut self, key: &str, bytes: &[u8]);
    /// Reads a small named value.
    fn get(&self, key: &str) -> Option<Vec<u8>>;
    /// Removes a small named value.
    fn remove(&mut self, key: &str);
}

/// A journal in memory.
#[derive(Debug, Default)]
pub struct MemJournal {
    logs: BTreeMap<Log, Vec<Vec<u8>>>,
    values: BTreeMap<String, Vec<u8>>,
    /// Records read from the logs so far, and their bytes (for measurement: a
    /// file journal pays a system call and a copy for each).
    reads: Cell<(u64, u64)>,
    /// Address records read so far (each about 30 KB on the main network).
    address_reads: Cell<u64>,
    /// Reads and bytes by what was read: the five logs in [`Log`] order (all
    /// leaf logs as one, rotations with equivocations), then the named values
    /// (for measurement).
    by_kind: Cell<[(u64, u64); 6]>,
}

/// The place of `log` in [`MemJournal::reads_by_kind`].
const fn kind_of(log: Log) -> usize {
    match log {
        Log::Inception => 0,
        Log::Address => 1,
        Log::Batch => 2,
        Log::Equivocation | Log::Rotation => 3,
        Log::Leaves(_) => 4,
    }
}

impl MemJournal {
    /// Bytes held in all logs and values (for measurement).
    #[must_use]
    pub fn bytes(&self) -> usize {
        let logs: usize = self.logs.values().flatten().map(Vec::len).sum();
        logs + self.values.values().map(Vec::len).sum::<usize>()
    }

    /// Records read from the logs so far and their bytes (for measurement).
    #[must_use]
    pub fn reads(&self) -> (u64, u64) {
        self.reads.get()
    }

    /// Address records read from the log so far (for measurement).
    #[must_use]
    pub fn address_reads(&self) -> u64 {
        self.address_reads.get()
    }

    /// Reads and bytes so far by what was read: inception, address, batch,
    /// equivocation (and rotation) and leaf logs, then named values (for
    /// measurement).
    #[must_use]
    pub fn reads_by_kind(&self) -> [(u64, u64); 6] {
        self.by_kind.get()
    }

    fn count(&self, kind: usize, bytes: usize) {
        let mut all = self.by_kind.get();
        if let Some(k) = all.get_mut(kind) {
            *k = (k.0 + 1, k.1 + bytes as u64);
        }
        self.by_kind.set(all);
    }
}

impl Journal for MemJournal {
    fn append(&mut self, log: Log, bytes: &[u8]) -> Option<u32> {
        let v = self.logs.entry(log).or_default();
        v.push(bytes.to_vec());
        u32::try_from(v.len() - 1).ok()
    }

    fn read(&self, log: Log, at: u32) -> Option<Vec<u8>> {
        let out = self.logs.get(&log)?.get(usize::try_from(at).ok()?).cloned()?;
        let (n, b) = self.reads.get();
        self.reads.set((n + 1, b + out.len() as u64));
        if log == Log::Address {
            self.address_reads.set(self.address_reads.get() + 1);
        }
        self.count(kind_of(log), out.len());
        Some(out)
    }

    fn size(&self, log: Log, at: u32) -> Option<u32> {
        u32::try_from(self.logs.get(&log)?.get(usize::try_from(at).ok()?)?.len()).ok()
    }

    fn positions(&self, log: Log) -> Vec<u32> {
        let n = self.logs.get(&log).map_or(0, Vec::len);
        (0..u32::try_from(n).unwrap_or(u32::MAX)).collect()
    }

    fn epochs(&self) -> Vec<u64> {
        self.logs.keys().filter_map(|l| if let Log::Leaves(e) = l { Some(*e) } else { None }).collect()
    }

    fn forget(&mut self, epoch: u64) {
        self.logs.remove(&Log::Leaves(epoch));
    }

    fn put(&mut self, key: &str, bytes: &[u8]) {
        self.values.insert(key.into(), bytes.to_vec());
    }

    fn get(&self, key: &str) -> Option<Vec<u8>> {
        let out = self.values.get(key).cloned();
        self.count(5, out.as_ref().map_or(0, Vec::len));
        out
    }

    fn remove(&mut self, key: &str) {
        self.values.remove(key);
    }
}
