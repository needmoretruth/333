//! Downloading a copy: the list first, so a computer that has the newest copy
//! downloads nothing more, then the one file, going on from where it stopped.

use crate::copy::Copy;
use crate::say::{Out, Trouble, at};
use n333_fetch::{Via, fetch_into, read};
use n333_modkit::copy::{List, MAX_SIG, MAX_TEXT, SIG_NAME, TEXT_NAME, ZIP_NAME};
use n333_modkit::keyset::KeySet;
use std::fs::OpenOptions;
use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

/// Bytes a zip file may have beyond its files: names and sizes, twice each.
fn around(list: &List) -> u64 {
    u64::try_from(list.files.len() * 1000).unwrap_or(0) + MAX_TEXT + MAX_SIG
}

/// Brings the newest copy that `bases` offer into the file `kept`, unless the
/// one of `have` (its issue time) is as new. Returns the list of what came, or
/// `None` when nothing newer is there.
///
/// # Errors
/// When no base gave a copy the release keys signed.
pub(crate) fn newest(bases: &[String], have: Option<u64>, kept: &Path, keys: &KeySet, via: Via, out: Out) -> Result<Option<List>, Trouble> {
    let dir = kept.parent().unwrap_or(Path::new("."));
    let mut why = Trouble::Download("no source is set".into());
    let mut offered = Vec::new();
    for base in bases {
        let base = base.trim_end_matches('/');
        let scratch = dir.join("list.part");
        let got =
            read(&format!("{base}/{TEXT_NAME}"), via, MAX_TEXT, &scratch).and_then(|t| Ok((t, read(&format!("{base}/{SIG_NAME}"), via, MAX_SIG, &scratch)?)));
        let _ = std::fs::remove_file(&scratch);
        match got {
            Ok((t, s)) => match List::signed(&t, &s, keys) {
                Some(l) => offered.push((l, base.to_string())),
                None => why = Trouble::Download(format!("{base}: its list is not signed by 333's release keys")),
            },
            Err(e) => why = Trouble::Download(e),
        }
    }
    if offered.is_empty() {
        return Err(why);
    }
    offered.retain(|(l, _)| have.is_none_or(|h| l.issued > h));
    offered.sort_by_key(|(l, _)| std::cmp::Reverse(l.issued));
    if offered.is_empty() {
        return Ok(None);
    }
    for (list, base) in offered {
        match bring(&base, &list, dir, kept, keys, via, out) {
            Ok(got) => return Ok(Some(got)),
            Err(e) => why = e,
        }
    }
    Err(why)
}

/// Downloads the copy of `list` from `base`, checks every file and puts it at
/// `kept`.
fn bring(base: &str, list: &List, dir: &Path, kept: &Path, keys: &KeySet, via: Via, out: Out) -> Result<List, Trouble> {
    // Named after its list: what is left of an older copy never goes on into this one.
    let part = dir.join(format!("download-{}.part", list.issued));
    for e in std::fs::read_dir(dir).into_iter().flatten().flatten() {
        let name = e.file_name().to_string_lossy().into_owned();
        if name.starts_with("download-") && e.path() != part {
            let _ = std::fs::remove_file(e.path());
        }
    }
    let total = list.size();
    let mut file = OpenOptions::new().read(true).write(true).create(true).truncate(false).open(&part).map_err(at(&part))?;
    let from = file.metadata().map_or(0, |m| m.len());
    let ended = AtomicBool::new(false);
    let fetched = std::thread::scope(|s| {
        s.spawn(|| {
            while !ended.load(Ordering::Relaxed) {
                out.at(std::fs::metadata(&part).map_or(0, |m| m.len()).min(total.saturating_sub(1)), total);
                for _ in 0..5 {
                    if !ended.load(Ordering::Relaxed) {
                        std::thread::sleep(Duration::from_millis(100));
                    }
                }
            }
        });
        let r = fetch_into(&format!("{base}/{ZIP_NAME}"), from, via, &mut file, total + around(list));
        ended.store(true, Ordering::Relaxed);
        r
    });
    drop(file);
    // A whole file asked for past its end is refused by the server; whether it is
    // whole is what the check below says.
    if let Err(e) = &fetched
        && !(from > 0 && e.contains("HTTP 416"))
    {
        return Err(Trouble::Download(e.clone()));
    }
    let checked = Copy::open(&part, keys).and_then(|mut c| {
        c.check(out)?;
        Ok(c.list)
    });
    match checked {
        Ok(l) => {
            std::fs::rename(&part, kept).map_err(at(kept))?;
            Ok(l)
        }
        Err(e) => {
            // Not going on from wrong bytes: the next try starts over.
            let _ = std::fs::remove_file(&part);
            Err(Trouble::Download(format!("{base} sent something else than the signed copy ({e})")))
        }
    }
}
