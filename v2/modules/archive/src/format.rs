//! The archive's files (spec/archive.md): postcard bodies, each file compressed
//! with zstd. No file holds a network address: identities, documents, chain
//! values, epochs and counts only.
//!
//! ```text
//! identities.zst   every archived identity: its bytes 0-8 and 16-24, first seen
//! chain.zst        the network, the record chain (heads, signatures, samples),
//!                  the archive's own counts, rule changes, equivocation proofs
//! open-<w>.zst     window w while it is open: every view, every bit
//! on-<w>.zst       full: window w once closed, every view, every bit
//! half-<w>.zst     half: window w once closed, summarised (D-115)
//! documents.zst    full: every identity document, by number
//! values.zst       full: every identity's newest checked chain value
//! manifest         a snapshot's signed list of files and their SHA-256,
//!                  SHA3-256 and BLAKE2s-256
//! ```

use crate::store::{Archive, Bits, Head, HeadSig, Mode, RuleChange, Stat, View, WINDOW, bit};
use n333_crypto::Digest;
use n333_msg::{epochs_of, runs};
use n333_wire::{Identity, Inception, decode, encode};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::io;
use std::path::Path;

/// FROZEN (spec/archive.md): a window's views, every bit.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct OnFile {
    pub window: u64,
    pub rows: Vec<OnRow>,
}

/// One identity's views in a window. Rows go by identity number, each giving
/// the gap after the row before (number − previous − 1; the first, its number),
/// so the rows of identities alike are alike byte for byte and compress.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct OnRow {
    pub gap: u32,
    pub views: Vec<OnView>,
}

/// One view: its nodes, and the epochs present and watched as runs over the
/// window, oldest first.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct OnView {
    pub sources: Vec<u16>,
    pub present: Vec<u16>,
    pub watched: Vec<u16>,
}

/// A half archive's closed window (D-115).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct HalfFile {
    pub window: u64,
    pub rows: Vec<HalfRow>,
}

/// One identity in a half window, numbered by gap as [`OnRow`].
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct HalfRow {
    pub gap: u32,
    pub views: Vec<HalfView>,
}

/// One view of a half window: its nodes and its summary.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct HalfView {
    pub sources: Vec<u16>,
    pub on: Summary,
}

/// The epochs present as they are when on and off changed at most
/// [`MAX_CHANGES`] times in the window, else only how many there were.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) enum Summary {
    Runs(Vec<u16>),
    Count(u16),
}

/// D-115: more changes than this and a half window keeps only the count.
pub(crate) const MAX_CHANGES: usize = 8;

/// FROZEN: the archived identities by number: the first 16 bytes of each, and
/// the epoch it was first seen as the difference from the one before (the first
/// from 0), which is small since numbers are given in the order seen.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct IdentityFile {
    pub prefixes: Vec<[u8; 16]>,
    pub first_seen: Vec<i64>,
}

impl IdentityFile {
    pub(crate) fn of(prefixes: &[[u8; 16]], first_seen: &[u64]) -> Self {
        let mut prev = 0i64;
        let first_seen = first_seen
            .iter()
            .map(|e| {
                let e = i64::try_from(*e).unwrap_or(i64::MAX);
                let d = e.wrapping_sub(prev);
                prev = e;
                d
            })
            .collect();
        Self { prefixes: prefixes.to_vec(), first_seen }
    }

    /// Each prefix with its first-seen epoch.
    pub(crate) fn ids(&self) -> Vec<([u8; 16], u64)> {
        let mut prev = 0i64;
        self.prefixes
            .iter()
            .zip(&self.first_seen)
            .map(|(p, d)| {
                prev = prev.wrapping_add(*d);
                (*p, u64::try_from(prev).unwrap_or(0))
            })
            .collect()
    }
}

/// Numbers as gaps after the one before, and back.
fn gaps(numbers: impl Iterator<Item = u32>) -> Vec<u32> {
    let mut next = 0u32;
    numbers
        .map(|i| {
            let g = i.saturating_sub(next);
            next = i.saturating_add(1);
            g
        })
        .collect()
}

/// FROZEN: identity documents by number (empty when not held).
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct DocumentFile {
    pub docs: Vec<Vec<u8>>,
}

/// FROZEN: the newest checked chain value of each identity by number.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct ValueFile {
    /// The newest epoch of any value.
    pub newest: u64,
    /// Each value with its epoch as epochs before `newest` (mostly 0).
    pub values: Vec<Option<(u64, Digest)>>,
}

impl ValueFile {
    pub(crate) fn of(values: &[Option<(u64, Digest)>]) -> Self {
        let newest = values.iter().flatten().map(|(e, _)| *e).max().unwrap_or(0);
        Self { newest, values: values.iter().map(|v| v.map(|(e, d)| (newest - e, d))).collect() }
    }

    /// The values with their epochs.
    pub(crate) fn values(&self) -> Vec<Option<(u64, Digest)>> {
        self.values.iter().map(|v| v.and_then(|(back, d)| Some((self.newest.checked_sub(back)?, d)))).collect()
    }
}

/// The chain's file name.
pub(crate) const CHAIN: &str = "chain.zst";

/// FROZEN (version 2): everything else about the archive. `chain` is 2: the
/// heads hash in both bridge families (spec/archive.md 3).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct ChainFile {
    pub net: u32,
    pub genesis: Identity,
    /// 0 half, 1 full.
    pub mode: u8,
    pub start: u64,
    pub servers: Vec<[u8; 16]>,
    pub rules: Vec<RuleChange>,
    pub stats: Vec<(u64, Stat)>,
    pub heads: Vec<Head>,
    pub signers: Vec<Vec<u8>>,
    pub sigs: Vec<HeadSig>,
    pub proofs: Vec<Vec<u8>>,
    pub chain: u8,
}

/// The chain file before 0.12: heads in SHA-256, no `chain`. Read once and
/// sealed again ([`Archive::reseal`]).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
struct ChainFileOne {
    pub net: u32,
    pub genesis: Identity,
    /// 0 half, 1 full.
    pub mode: u8,
    pub start: u64,
    pub servers: Vec<[u8; 16]>,
    pub rules: Vec<RuleChange>,
    pub stats: Vec<(u64, Stat)>,
    pub heads: Vec<Head>,
    pub signers: Vec<Vec<u8>>,
    pub sigs: Vec<HeadSig>,
    pub proofs: Vec<Vec<u8>>,
}

fn last_epoch(w: u64) -> u64 {
    w * WINDOW + WINDOW - 1
}

/// The bits of a window as runs.
pub(crate) fn bits_runs(b: &Bits, w: u64) -> Vec<u16> {
    runs(|e| e >= w * WINDOW && bit(b, e - w * WINDOW), last_epoch(w))
}

/// Runs back to the bits of window `w`.
pub(crate) fn runs_bits(r: &[u16], w: u64) -> Option<Bits> {
    let mut b = [0u64; 6];
    for e in epochs_of(r, last_epoch(w))? {
        let i = e.checked_sub(w * WINDOW)?;
        if let Some(word) = b.get_mut(usize::try_from(i / 64).ok()?) {
            *word |= 1 << (i % 64);
        }
    }
    Some(b)
}

pub(crate) fn on_file(w: u64, rows: &BTreeMap<u32, Vec<View>>) -> OnFile {
    let rows = gaps(rows.keys().copied())
        .into_iter()
        .zip(rows.values())
        .map(|(gap, views)| OnRow {
            gap,
            views: views.iter().map(|v| OnView { sources: v.sources.clone(), present: bits_runs(&v.present, w), watched: bits_runs(&v.watched, w) }).collect(),
        })
        .collect();
    OnFile { window: w, rows }
}

pub(crate) fn from_on_file(f: &OnFile) -> Option<BTreeMap<u32, Vec<View>>> {
    let (mut out, mut next) = (BTreeMap::new(), 0u32);
    for r in &f.rows {
        let views = r
            .views
            .iter()
            .map(|v| Some(View { sources: v.sources.clone(), present: runs_bits(&v.present, f.window)?, watched: runs_bits(&v.watched, f.window)? }));
        let index = next.checked_add(r.gap)?;
        out.insert(index, views.collect::<Option<Vec<View>>>()?);
        next = index.checked_add(1)?;
    }
    Some(out)
}

/// The half summary of one view.
pub(crate) fn summary(v: &View, w: u64) -> Summary {
    let r = bits_runs(&v.present, w);
    // Runs are off, on, off, ...: a change between each two, and a leading
    // empty off run is no change.
    let changes = match r.first() {
        None => 0,
        Some(0) => r.len().saturating_sub(2),
        Some(_) => r.len() - 1,
    };
    if changes <= MAX_CHANGES { Summary::Runs(r) } else { Summary::Count(v.present.iter().map(|x| x.count_ones()).sum::<u32>().try_into().unwrap_or(u16::MAX)) }
}

pub(crate) fn half_file(w: u64, rows: &BTreeMap<u32, Vec<View>>) -> HalfFile {
    let rows = gaps(rows.keys().copied())
        .into_iter()
        .zip(rows.values())
        .map(|(gap, views)| HalfRow { gap, views: views.iter().map(|v| HalfView { sources: v.sources.clone(), on: summary(v, w) }).collect() })
        .collect();
    HalfFile { window: w, rows }
}

/// zstd level for files rewritten as the window fills. The bytes are mostly
/// structured bits and counts laid out to compress well, so the level barely
/// changes the size (measured 2026-11-30 on a closed window: level 3 897 KB,
/// level 19 895 KB) while 19 takes about 90 MB to compress, too much for a
/// Raspberry Pi Zero; decompression speed is the same at every level.
const OPEN: i32 = 3;
/// zstd level for a closed window, written once per window.
const CLOSED: i32 = 9;

/// Compresses and writes `body` to `dir/name` whole or not at all.
pub(crate) fn put<T: Serialize>(dir: &Path, name: &str, body: &T, level: i32) -> io::Result<u64> {
    let bytes = zstd::encode_all(&encode(body)[..], level)?;
    let tmp = dir.join(format!("{name}.tmp"));
    std::fs::write(&tmp, &bytes)?;
    std::fs::rename(&tmp, dir.join(name))?;
    Ok(bytes.len() as u64)
}

/// Reads and decompresses `dir/name`; `None` when it is not there.
pub(crate) fn get<T: serde::de::DeserializeOwned>(dir: &Path, name: &str) -> io::Result<Option<T>> {
    let bytes = match std::fs::read(dir.join(name)) {
        Ok(b) => b,
        Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(None),
        Err(e) => return Err(e),
    };
    read(&bytes).map(Some)
}

/// Decompresses and decodes a file's bytes.
pub(crate) fn read<T: serde::de::DeserializeOwned>(bytes: &[u8]) -> io::Result<T> {
    let raw = zstd::decode_all(bytes)?;
    decode(&raw).map_err(|_| io::Error::from(io::ErrorKind::InvalidData))
}

impl Archive {
    /// Writes what changes from round to round. Closed windows are written once
    /// as they close ([`Self::write_closed`]).
    pub(crate) fn save(&self, dir: &Path) -> io::Result<()> {
        let ids = IdentityFile::of(&self.ids, &self.first_seen);
        put(dir, "identities.zst", &ids, OPEN)?;
        let mode = u8::from(self.mode == Mode::Full);
        let stats = self.stats.iter().map(|(e, s)| (*e, *s)).collect();
        let (servers, rules, heads, sigs, proofs) = (self.servers.clone(), self.rules.clone(), self.heads.clone(), self.sigs.clone(), self.proofs.clone());
        let signers = self.signers.clone();
        put(
            dir,
            CHAIN,
            &ChainFile { net: self.net, genesis: self.genesis, mode, start: self.start, servers, rules, stats, heads, signers, sigs, proofs, chain: 2 },
            9,
        )?;
        for (w, rows) in &self.windows {
            put(dir, &format!("open-{w}.zst"), &on_file(*w, rows), OPEN)?;
        }
        if self.mode == Mode::Full {
            let docs = self.docs.iter().map(|d| d.map(|d| d.to_bytes().to_vec()).unwrap_or_default()).collect();
            put(dir, "documents.zst", &DocumentFile { docs }, OPEN)?;
            put(dir, "values.zst", &ValueFile::of(&self.values), OPEN)?;
        }
        Ok(())
    }

    /// Writes a window that closed, once, and drops its open file.
    pub(crate) fn write_closed(&self, dir: &Path, w: u64, rows: &BTreeMap<u32, Vec<View>>) -> io::Result<()> {
        match self.mode {
            Mode::Full => put(dir, &format!("on-{w}.zst"), &on_file(w, rows), CLOSED)?,
            Mode::Half => put(dir, &format!("half-{w}.zst"), &half_file(w, rows), CLOSED)?,
        };
        match std::fs::remove_file(dir.join(format!("open-{w}.zst"))) {
            Err(e) if e.kind() != io::ErrorKind::NotFound => Err(e),
            _ => Ok(()),
        }
    }

    /// Reads an archive back from its files; `None` when there is none. One
    /// written before 0.12 is sealed again in both families and its
    /// identities named again; the caller signs and saves it.
    pub(crate) fn load(dir: &Path) -> io::Result<Option<Self>> {
        let Some(bytes) = std::fs::read(dir.join(CHAIN)).map(Some).or_else(|e| if e.kind() == io::ErrorKind::NotFound { Ok(None) } else { Err(e) })? else {
            return Ok(None);
        };
        let (c, old) = match read::<ChainFile>(&bytes) {
            Ok(c) if c.chain == 2 => (c, false),
            Ok(_) => return Err(io::ErrorKind::InvalidData.into()),
            Err(_) => {
                let o: ChainFileOne = read(&bytes)?;
                let (net, genesis, mode, start, servers, rules, stats, heads, signers, sigs, proofs) =
                    (o.net, o.genesis, o.mode, o.start, o.servers, o.rules, o.stats, o.heads, o.signers, o.sigs, o.proofs);
                (ChainFile { net, genesis, mode, start, servers, rules, stats, heads, signers, sigs, proofs, chain: 1 }, true)
            }
        };
        let mode = if c.mode == 1 { Mode::Full } else { Mode::Half };
        let mut a = Self::new(mode, c.net, c.genesis, c.start);
        for (p, first) in get::<IdentityFile>(dir, "identities.zst")?.unwrap_or_default().ids() {
            a.intern(p, first);
        }
        for (i, d) in get::<DocumentFile>(dir, "documents.zst")?.unwrap_or_default().docs.iter().enumerate() {
            if let Some(slot) = a.docs.get_mut(i) {
                *slot = Inception::from_bytes(d);
            }
        }
        for (i, v) in get::<ValueFile>(dir, "values.zst")?.unwrap_or_default().values().into_iter().enumerate() {
            if let Some(slot) = a.values.get_mut(i) {
                *slot = v;
            }
        }
        (a.servers, a.rules, a.heads, a.signers, a.sigs, a.proofs) = (c.servers, c.rules, c.heads, c.signers, c.sigs, c.proofs);
        a.stats = c.stats.into_iter().collect();
        for name in names(dir, "open-")? {
            let f: OnFile = get(dir, &name)?.ok_or(io::ErrorKind::NotFound)?;
            a.windows.insert(f.window, from_on_file(&f).ok_or(io::ErrorKind::InvalidData)?);
        }
        if old {
            a.rename();
            let bits = crate::snapshot::bit_files(dir).map_err(|_| io::Error::from(io::ErrorKind::InvalidData))?;
            a.reseal(&bits);
        }
        Ok(Some(a))
    }
}

/// The files in `dir` whose names start with `start` and end with `.zst`, sorted.
pub(crate) fn names(dir: &Path, start: &str) -> io::Result<Vec<String>> {
    let mut out: Vec<String> =
        std::fs::read_dir(dir)?.filter_map(|e| e.ok()?.file_name().into_string().ok()).filter(|n| n.starts_with(start) && n.ends_with(".zst")).collect();
    out.sort();
    Ok(out)
}
