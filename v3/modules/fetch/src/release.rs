//! The files of a release of 333: where they lie, its signed lists, and how far a
//! download has come. Shared by the modules that bring a release here.

use crate::{Via, read};
use n333_modkit::copy::{MAX_SIG, MAX_TEXT};
use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

/// Where the files of release `version` lie at `base`: the official source has a
/// place for each release, a mirror has the one it carries.
#[must_use]
pub fn pinned(base: &str, version: &str) -> String {
    let base = base.trim_end_matches('/');
    base.strip_suffix("/latest/download").map_or_else(|| base.to_string(), |b| format!("{b}/download/v{version}"))
}

/// A list and its signatures, the files `names` of `base`, through a file of its
/// own in `dir`.
///
/// # Errors
/// What went wrong on the way.
pub fn pair(base: &str, names: [&str; 2], via: Via, dir: &Path) -> Result<[Vec<u8>; 2], String> {
    let scratch = dir.join(format!("list-{}.part", std::process::id()));
    let [text, sig] = names;
    let got = read(&format!("{base}/{text}"), via, MAX_TEXT, &scratch).and_then(|t| Ok([t, read(&format!("{base}/{sig}"), via, MAX_SIG, &scratch)?]));
    let _ = std::fs::remove_file(&scratch);
    got
}

/// Runs `fetch` while `say` is told twice a second how many bytes `now` says are here.
pub fn watched<T>(now: impl Fn() -> u64 + Sync, say: impl Fn(u64) + Sync, fetch: impl FnOnce() -> T) -> T {
    let ended = AtomicBool::new(false);
    std::thread::scope(|s| {
        s.spawn(|| {
            while !ended.load(Ordering::Relaxed) {
                say(now());
                for _ in 0..5 {
                    if !ended.load(Ordering::Relaxed) {
                        std::thread::sleep(Duration::from_millis(100));
                    }
                }
            }
        });
        let r = fetch();
        ended.store(true, Ordering::Relaxed);
        r
    })
}
