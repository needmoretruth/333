//! Putting snapshots into a bucket, and taking one out (spec/archive.md).
//!
//! The founder's policy (D-119): at most one upload every [`EVERY`] epochs, at
//! most [`RETRIES`] retries of a file, and before anything is sent the bucket's
//! total after the upload is computed: above [`LIMIT`] the upload is refused and
//! said so. Closed windows go under `history/` once and are never written again
//! (the archive cannot delete at all); everything else goes under
//! `rolling/<epoch>/`, which the bucket's lifecycle rule clears after 14 days. An
//! object the bucket already holds is never sent again: the bucket's lock refuses
//! a rewrite for 7 days, and a snapshot is named by its epoch, so the same name
//! and length is the same file. No file is encrypted: the record is public.

use crate::s3::Store;
use crate::snapshot::{MANIFEST, Manifest, Source};
use n333_wire::{Signed, decode};
use std::collections::HashMap;
use std::path::Path;
use std::time::Duration;

/// Epochs between two uploads, at least.
pub(crate) const EVERY: u64 = 4;
/// Retries of one file before the upload gives up until the next one.
pub(crate) const RETRIES: u32 = 3;
/// The most bytes the bucket may hold after an upload (20 GB).
pub(crate) const LIMIT: u64 = 20_000_000_000;
/// Epochs back a taker looks for a manifest at a public address, which cannot
/// be listed: a little more than the 14 days the bucket keeps `rolling/`.
pub(crate) const LOOK_BACK: u64 = 64;

/// What an upload did.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Outcome {
    /// Too soon after the last one; the next may go at this epoch.
    Waiting { next: u64 },
    /// Sent: files, their bytes, and the bucket's total after.
    Uploaded { files: usize, bytes: u64, total: u64 },
    /// Not sent: the bucket already holds the snapshot of this epoch.
    Held { epoch: u64 },
    /// Not sent: the bucket would hold this much.
    Refused { total: u64 },
    /// A file did not go through after its retries.
    Failed(String),
}

/// Whether a snapshot file is a closed window, kept under `history/` for good.
pub(crate) fn is_history(name: &str) -> bool {
    name.starts_with("on-")
}

/// The object key of snapshot file `name` of the snapshot of `epoch`.
pub(crate) fn key_of(epoch: u64, name: &str) -> String {
    if is_history(name) { format!("history/{name}") } else { format!("rolling/{epoch}/{name}") }
}

fn manifest_of(bytes: &[u8]) -> Option<Manifest> {
    decode::<Manifest>(&decode::<Signed>(bytes).ok()?.body).ok()
}

/// Uploads the snapshot in `dir` (its manifest written) at node epoch `epoch`,
/// the last upload having been at `last`.
pub(crate) fn upload(store: &dyn Store, dir: &Path, epoch: u64, last: Option<u64>, pause: Duration) -> Outcome {
    if let Some(l) = last.filter(|l| epoch < l + EVERY) {
        return Outcome::Waiting { next: l + EVERY };
    }
    let Some((manifest_bytes, m)) = std::fs::read(dir.join(MANIFEST)).ok().and_then(|b| Some((b.clone(), manifest_of(&b)?))) else {
        return Outcome::Failed("no manifest to upload".into());
    };
    let have: HashMap<String, u64> = match store.list("") {
        Ok(l) => l.into_iter().collect(),
        Err(e) => return Outcome::Failed(e),
    };
    if have.contains_key(&key_of(m.epoch, MANIFEST)) {
        return Outcome::Held { epoch: m.epoch };
    }
    // What an upload of this snapshot cut short already sent stays as it is.
    let held = |name: &str| have.get(&key_of(m.epoch, name)).is_some_and(|bytes| is_history(name) || *bytes == file_bytes(&m, name));
    let mut plan: Vec<(String, Vec<u8>)> = Vec::new();
    for f in m.files.iter().filter(|f| !held(&f.name)) {
        match std::fs::read(dir.join(&f.name)) {
            Ok(b) => plan.push((key_of(m.epoch, &f.name), b)),
            Err(e) => return Outcome::Failed(format!("{}: {e}", f.name)),
        }
    }
    // The manifest last: a reader never finds one whose files are not there yet.
    plan.push((key_of(m.epoch, MANIFEST), manifest_bytes));
    let replaced: u64 = plan.iter().filter_map(|(k, _)| have.get(k)).sum();
    let bytes: u64 = plan.iter().map(|(_, b)| b.len() as u64).sum();
    let total = have.values().sum::<u64>() + bytes - replaced;
    if total > LIMIT {
        return Outcome::Refused { total };
    }
    for (key, body) in &plan {
        if let Err(e) = put_retrying(store, key, body, pause) {
            return Outcome::Failed(e);
        }
    }
    Outcome::Uploaded { files: plan.len(), bytes, total }
}

fn file_bytes(m: &Manifest, name: &str) -> u64 {
    m.files.iter().find(|f| f.name == name).map_or(u64::MAX, |f| f.bytes)
}

fn put_retrying(store: &dyn Store, key: &str, body: &[u8], pause: Duration) -> Result<(), String> {
    let mut last = String::new();
    for attempt in 0..=RETRIES {
        if attempt > 0 {
            std::thread::sleep(pause);
        }
        match store.put(key, body) {
            Ok(()) => return Ok(()),
            Err(e) => last = e,
        }
    }
    Err(last)
}

/// The epoch of the newest snapshot in the bucket.
pub(crate) fn newest(store: &dyn Store) -> Result<u64, String> {
    let keys = store.list("rolling/")?;
    keys.iter()
        .filter_map(|(k, _)| k.strip_prefix("rolling/")?.strip_suffix(&format!("/{MANIFEST}"))?.parse::<u64>().ok())
        .max()
        .ok_or_else(|| "the bucket holds no snapshot".into())
}

/// The epoch of the newest snapshot at a public address, which cannot be
/// listed: the manifest of each epoch from `epoch` back [`LOOK_BACK`] epochs.
pub(crate) fn newest_at(store: &dyn Store, epoch: u64) -> Result<u64, String> {
    let oldest = epoch.saturating_sub(LOOK_BACK).max(1);
    for e in (oldest..=epoch).rev() {
        if store.get(&key_of(e, MANIFEST))?.is_some() {
            return Ok(e);
        }
    }
    Err(format!("no snapshot there from epoch {oldest} to epoch {epoch}"))
}

/// A snapshot in a bucket.
pub(crate) struct BucketSource<'a> {
    pub store: &'a dyn Store,
    pub epoch: u64,
}

impl Source for BucketSource<'_> {
    fn get(&self, name: &str) -> Result<Vec<u8>, String> {
        self.store.get(&key_of(self.epoch, name))?.ok_or_else(|| format!("{name}: not in the bucket"))
    }
}
