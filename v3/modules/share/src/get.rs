//! Downloading 333: the list first, so a computer that has the newest files
//! downloads nothing more, then the whole copy as its one file, or only the files
//! asked for, each going on from where it stopped.

use crate::copy::Copy;
use crate::say::{Out, Trouble, at};
use n333_fetch::{Via, fetch_into, read};
use n333_modkit::copy::{File as Entry, List, MAX_SIG, MAX_TEXT, SIG_NAME, TEXT_NAME, ZIP_NAME};
use n333_modkit::keyset::KeySet;
use std::fs::OpenOptions;
use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

/// Bytes a zip file may have beyond its files: names and sizes, twice each.
fn around(list: &List) -> u64 {
    u64::try_from(list.files.len() * 1000).unwrap_or(0) + MAX_TEXT + MAX_SIG
}

/// Where the files of release `version` lie at `base`: the official source has a
/// place for each release, a mirror has the one it carries.
fn pinned(base: &str, version: &str) -> String {
    let base = base.trim_end_matches('/');
    base.strip_suffix("/latest/download").map_or_else(|| base.to_string(), |b| format!("{b}/download/v{version}"))
}

/// A list and its signatures from `base`.
fn pair(base: &str, names: [&str; 2], via: Via, dir: &Path) -> Result<[Vec<u8>; 2], String> {
    let scratch = dir.join(format!("list-{}.part", std::process::id()));
    let [text, sig] = names;
    let got = read(&format!("{base}/{text}"), via, MAX_TEXT, &scratch).and_then(|t| Ok([t, read(&format!("{base}/{sig}"), via, MAX_SIG, &scratch)?]));
    let _ = std::fs::remove_file(&scratch);
    got
}

/// The lists of whole copies that `bases` offer, newest first, each as a copy
/// with no files and with the source it came from.
///
/// # Errors
/// When no base gave a list the release keys signed.
pub(crate) fn offers(bases: &[String], dir: &Path, keys: &KeySet, via: Via) -> Result<Vec<(Copy, String)>, Trouble> {
    let mut why = Trouble::Download("no source is set".into());
    let mut offered = Vec::new();
    for base in bases {
        let base = base.trim_end_matches('/');
        match pair(base, [TEXT_NAME, SIG_NAME], via, dir) {
            Ok([t, s]) => match Copy::of_list(t, s, keys) {
                Some(c) => offered.push((c, base.to_string())),
                None => why = Trouble::Download(format!("{base}: its list is not signed by 333's release keys")),
            },
            Err(e) => why = Trouble::Download(e),
        }
    }
    offered.sort_by_key(|(c, _)| std::cmp::Reverse(c.list.issued));
    if offered.is_empty() { Err(why) } else { Ok(offered) }
}

/// The signed file `names` of release `version` from the first base that has it
/// and passes `good`.
pub(crate) fn signed(bases: &[String], version: &str, names: [&str; 2], dir: &Path, via: Via, good: impl Fn(&[u8], &[u8]) -> bool) -> Option<[Vec<u8>; 2]> {
    bases.iter().find_map(|b| pair(&pinned(b, version), names, via, dir).ok().filter(|[t, s]| good(t, s)))
}

/// Brings the newest copy that `bases` offer into the file `kept`, unless the
/// one of `have` (its issue time) is as new. Returns the list of what came, or
/// `None` when nothing newer is there.
///
/// # Errors
/// When no base gave a copy the release keys signed.
pub(crate) fn newest(bases: &[String], have: Option<u64>, kept: &Path, keys: &KeySet, via: Via, out: Out) -> Result<Option<List>, Trouble> {
    let dir = kept.parent().unwrap_or(Path::new("."));
    let mut offered = offers(bases, dir, keys, via)?;
    offered.retain(|(c, _)| have.is_none_or(|h| c.list.issued > h));
    let mut why = None;
    for (copy, base) in offered {
        match bring(&base, &copy.list, dir, kept, keys, via, out) {
            Ok(got) => return Ok(Some(got)),
            Err(e) => why = Some(e),
        }
    }
    why.map_or(Ok(None), Err)
}

/// Runs `fetch` while `now` says how many bytes of `total` are here.
fn shown<T>(out: Out, total: u64, now: impl Fn() -> u64 + Sync, fetch: impl FnOnce() -> T) -> T {
    let ended = AtomicBool::new(false);
    std::thread::scope(|s| {
        s.spawn(|| {
            while !ended.load(Ordering::Relaxed) {
                out.at(now().min(total.saturating_sub(1)), total);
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

/// Downloads `files` of release `version` into the folder `to`, each only when it
/// is the one its signed list names.
///
/// # Errors
/// When no base has one of them; those that came stay.
pub(crate) fn files(bases: &[String], version: &str, files: &[Entry], to: &Path, via: Via, out: Out) -> Result<(), Trouble> {
    let (total, mut done) = (files.iter().map(|f| f.size).sum(), 0);
    for f in files {
        let at_last = to.join(&f.path);
        if let Some(d) = at_last.parent() {
            std::fs::create_dir_all(d).map_err(at(d))?;
        }
        // A release carries it under its last name alone.
        let name = f.path.rsplit('/').next().unwrap_or_default();
        let part = to.join(format!("{name}.part"));
        let mut why = Trouble::Download("no source is set".into());
        let mut came = false;
        for base in bases {
            let mut file = OpenOptions::new().read(true).write(true).create(true).truncate(false).open(&part).map_err(at(&part))?;
            let from = file.metadata().map_or(0, |m| m.len());
            let now = || done + std::fs::metadata(&part).map_or(0, |m| m.len());
            let got = if from == f.size {
                Ok(())
            } else {
                shown(out, total, now, || fetch_into(&format!("{}/{name}", pinned(base, version)), from, via, &mut file, f.size))
            };
            drop(file);
            match got {
                Ok(()) if std::fs::read(&part).is_ok_and(|b| f.matches(&b)) => came = true,
                Ok(()) => {
                    let _ = std::fs::remove_file(&part);
                    why = Trouble::Download(format!("{base} sent something else than the signed {name}"));
                }
                Err(e) => why = Trouble::Download(e),
            }
            if came {
                break;
            }
        }
        if !came {
            return Err(why);
        }
        std::fs::rename(&part, &at_last).map_err(at(&at_last))?;
        done += f.size;
        out.at(done, total);
    }
    Ok(())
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
    let now = || std::fs::metadata(&part).map_or(0, |m| m.len());
    let url = format!("{}/{ZIP_NAME}", pinned(base, &list.version));
    let fetched = shown(out, total, now, || fetch_into(&url, from, via, &mut file, total + around(list)));
    drop(file);
    // A whole file asked for past its end is refused by the server; whether it is
    // whole is what the check below says.
    if let Err(e) = &fetched
        && !(from > 0 && e.contains("HTTP 416"))
    {
        return Err(Trouble::Download(e.clone()));
    }
    let checked = Copy::open(&part, keys).and_then(|mut c| {
        let found = c.look(out);
        match found.changed.first().or(found.missing.first()) {
            Some(p) => Err(Trouble::Changed(p.clone())),
            None => Ok(c.list),
        }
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
