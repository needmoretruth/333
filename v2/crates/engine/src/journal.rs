//! Where records live: the engine's view of storage.
//!
//! The engine keeps only the roll in memory; every record (with its signature of
//! 29,792 bytes) is written through this trait and read back by position when
//! needed. `n333-store-fs` implements it on files; [`MemJournal`] implements it in
//! memory for tests and measurements.

use alloc::collections::BTreeMap;
use alloc::string::String;
use alloc::vec::Vec;

/// One append-only log of records.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Log {
    /// Enrollment records (signed). Kept for good: they are the roll, and the
    /// first is the genesis record every node keeps forever (owner, B40).
    Enrollment,
    /// Identity documents, in the same order as enrollments.
    Inception,
    /// Address statements (signed).
    Address,
    /// Live proofs (unsigned).
    Live,
    /// Batch records (signed): the roots of later presence trees. Kept for good.
    Batch,
    /// Witnesses of one epoch (signed). Forgotten once the epoch is judged: a nano
    /// node keeps the verdicts, an archive keeps everything.
    Witness(u64),
    /// Testimonies of one epoch (unsigned). Forgotten with the witnesses.
    Testimony(u64),
}

/// Storage as the engine needs it.
pub trait Journal {
    /// Appends a record; returns its position, or `None` if storage failed.
    fn append(&mut self, log: Log, bytes: &[u8]) -> Option<u32>;
    /// The record at `at`.
    fn read(&self, log: Log, at: u32) -> Option<Vec<u8>>;
    /// The positions of every record of `log`, in order.
    fn positions(&self, log: Log) -> Vec<u32>;
    /// The epochs that have witness or testimony logs.
    fn epochs(&self) -> Vec<u64>;
    /// Forgets the witnesses and testimonies of a judged epoch.
    fn forget(&mut self, epoch: u64);
    /// Stores a small named value (verdicts of an epoch, the genesis, the upper
    /// part of a presence tree).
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
}

impl MemJournal {
    /// Bytes held in all logs and values (for measurement).
    #[must_use]
    pub fn bytes(&self) -> usize {
        let logs: usize = self.logs.values().flatten().map(Vec::len).sum();
        logs + self.values.values().map(Vec::len).sum::<usize>()
    }
}

impl Journal for MemJournal {
    fn append(&mut self, log: Log, bytes: &[u8]) -> Option<u32> {
        let v = self.logs.entry(log).or_default();
        v.push(bytes.to_vec());
        u32::try_from(v.len() - 1).ok()
    }

    fn read(&self, log: Log, at: u32) -> Option<Vec<u8>> {
        self.logs.get(&log)?.get(usize::try_from(at).ok()?).cloned()
    }

    fn positions(&self, log: Log) -> Vec<u32> {
        let n = self.logs.get(&log).map_or(0, Vec::len);
        (0..u32::try_from(n).unwrap_or(u32::MAX)).collect()
    }

    fn epochs(&self) -> Vec<u64> {
        let mut e: Vec<u64> = self.logs.keys().filter_map(|l| if let Log::Witness(e) | Log::Testimony(e) = l { Some(*e) } else { None }).collect();
        e.sort_unstable();
        e.dedup();
        e
    }

    fn forget(&mut self, epoch: u64) {
        self.logs.remove(&Log::Witness(epoch));
        self.logs.remove(&Log::Testimony(epoch));
    }

    fn put(&mut self, key: &str, bytes: &[u8]) {
        self.values.insert(key.into(), bytes.to_vec());
    }

    fn get(&self, key: &str) -> Option<Vec<u8>> {
        self.values.get(key).cloned()
    }

    fn remove(&mut self, key: &str) {
        self.values.remove(key);
    }
}
