//! One look for new versions: each trusted source's signed manifest, from the
//! source's own URL and from every mirror; the newest list that verifies wins.
//! A newer file of an installed module (from the key it was installed with) or
//! of `333-nano` is brought into `modules/staged/`, resumed where an earlier try
//! stopped, and checked. Nothing is installed: `333-nano module update` and
//! `333-nano update` find the staged file, check it again and install it.

use n333_fetch::{self as http, Via};
use n333_modkit::manifest::{Entry, Manifest, SIG_NAME, SIG_NAME_2, TEXT_NAME, TEXT_NAME_2, newer};
use n333_modkit::{PROGRAM_PREFIX, Registry, SourceKey, target_here};
use std::fs::File;
use std::path::{Path, PathBuf};

/// The most a manifest or its signature may be (as `333-nano`'s own limits).
const MAX_MANIFEST: u64 = 1 << 20;
const MAX_SIG: u64 = 128 * 1024;

/// A newer version found and staged.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Found {
    /// `333-nano`, or a module name.
    pub what: String,
    pub version: String,
}

impl Found {
    /// What the user types to install it.
    pub(crate) fn notice(&self) -> String {
        if self.what == "333-nano" {
            format!("333-nano {} is downloaded and checked; install it with: 333-nano update", self.version)
        } else {
            format!("{} {} is downloaded and checked; install it with: 333-nano module update {}", self.what, self.version, self.what)
        }
    }
}

/// The base URLs to ask for one source: its own, then the mirrors.
fn bases(url: &str, mirrors: &[String]) -> Vec<String> {
    let mut out = vec![url.trim_end_matches('/').to_string()];
    for m in mirrors.iter().map(|m| m.trim_end_matches('/').to_string()) {
        if !out.contains(&m) {
            out.push(m);
        }
    }
    out
}

/// The newest manifest signed by `key` among `bases`, no older than one this
/// machine already saw (a mirror replaying an old list is passed over), with
/// the bases that served it.
fn newest(reg: &Registry, key: &SourceKey, bases: &[String], via: Via, errors: &mut Vec<String>) -> Option<(Manifest, Vec<String>)> {
    let seen = reg.seen(key).unwrap_or(0);
    // The official source with its key set this build carries: the version 2
    // manifest, signed by every key of the set, each file named by three
    // digests (n333_modkit::keyset).
    let set = n333_modkit::keyset::official_for(key);
    let (text_name, sig_name) = if set.is_some() { (TEXT_NAME_2, SIG_NAME_2) } else { (TEXT_NAME, SIG_NAME) };
    let signed = |text: &[u8], sig: &[u8]| set.as_ref().map_or_else(|| key.verifies(text, sig), |s| s.verifies(text, sig));
    let scratch = reg.dir.join("staged").join("manifest.part");
    let mut best: Option<(Manifest, Vec<String>)> = None;
    for base in bases {
        let got = http::read(&format!("{base}/{text_name}"), via, MAX_MANIFEST, &scratch)
            .and_then(|text| Ok((text, http::read(&format!("{base}/{sig_name}"), via, MAX_SIG, &scratch)?)));
        let (text, sig) = match got {
            Ok(t) => t,
            Err(e) => {
                errors.push(e);
                continue;
            }
        };
        let m = match std::str::from_utf8(&text).ok().and_then(Manifest::parse) {
            Some(m) if signed(&text, &sig) && m.issued >= seen && (set.is_none() || m.text_2().is_some()) => m,
            _ => {
                errors.push(format!("{base}: no fresh manifest signed by {}", key.short()));
                continue;
            }
        };
        match &mut best {
            Some((b, from)) if b.issued == m.issued && *b == m => from.push(base.clone()),
            Some((b, _)) if b.issued >= m.issued => {}
            _ => best = Some((m, vec![base.clone()])),
        }
    }
    best
}

/// Brings the file of `entry` into `staged/`, from the first base that has it.
/// Whether it is there and checked.
pub(crate) fn stage(staged: &Path, entry: &Entry, bases: &[String], via: Via, errors: &mut Vec<String>) -> bool {
    bring(staged, &entry.file_name(), entry.size, &|b| entry.matches(b), bases, via, errors)
}

/// Brings the file `name` of `size` bytes into `dir`, from the first base that has
/// it, resuming a part an earlier try left. Whether it is there and `good`.
pub(crate) fn bring(dir: &Path, name: &str, size: u64, good: &dyn Fn(&[u8]) -> bool, bases: &[String], via: Via, errors: &mut Vec<String>) -> bool {
    let done = dir.join(name);
    if std::fs::read(&done).is_ok_and(|b| good(&b)) {
        return true;
    }
    let part: PathBuf = dir.join(format!("{name}.part"));
    for base in bases {
        let Ok(mut f) = File::options().read(true).write(true).create(true).truncate(false).open(&part) else {
            errors.push(format!("{}: cannot be written", part.display()));
            return false;
        };
        let have = f.metadata().map_or(0, |m| m.len());
        // A part as long as the file is whole already, or wrong.
        if have < size
            && let Err(e) = http::fetch_into(&format!("{base}/{name}"), have, via, &mut f, size)
        {
            errors.push(e);
            continue;
        }
        drop(f);
        if std::fs::read(&part).is_ok_and(|b| good(&b)) {
            return std::fs::rename(&part, &done).is_ok();
        }
        // Whole but wrong: these bytes are not the signed file; start over elsewhere.
        let _ = std::fs::remove_file(&part);
        errors.push(format!("{base}/{name}: not the file the signed list names"));
    }
    false
}

/// What one source offers that is newer than what is installed here.
fn wanted<'m>(reg: &Registry, key: &SourceKey, m: &'m Manifest, node_version: &str) -> Vec<(String, &'m Entry)> {
    let target = target_here();
    let mut out = Vec::new();
    if let Some(e) = m.find("333-nano", &target).filter(|e| newer(&e.version, node_version)) {
        out.push(("333-nano".to_string(), e));
    }
    for i in reg.modules().unwrap_or_default().into_iter().filter(|i| i.key == *key) {
        if let Some(e) = m.find(&format!("{PROGRAM_PREFIX}{}", i.name), &target).filter(|e| newer(&e.version, &i.version)) {
            out.push((i.name, e));
        }
    }
    out
}

/// Looks once. Returns what is staged and what went wrong on the way. `app`: this
/// node is part of 333 Standard, which brings what 333 releases to a newer version
/// as a whole ([`crate::app`]); here only what others release is looked for.
pub(crate) fn run(reg: &Registry, mirrors: &[String], via: Via, node_version: &str, app: bool) -> (Vec<Found>, Vec<String>) {
    let staged = reg.dir.join("staged");
    let mut errors = Vec::new();
    if let Err(e) = std::fs::create_dir_all(&staged) {
        return (Vec::new(), vec![format!("{}: {e}", staged.display())]);
    }
    let mut found: Vec<Found> = Vec::new();
    for (url, key) in reg.trusted_sources() {
        if app && n333_modkit::keyset::official_for(&key).is_some() {
            continue;
        }
        let bases = bases(&url, mirrors);
        let Some((m, from)) = newest(reg, &key, &bases, via, &mut errors) else { continue };
        for (what, e) in wanted(reg, &key, &m, node_version) {
            if found.iter().any(|f| f.what == what) {
                continue;
            }
            if stage(&staged, e, &from, via, &mut errors) {
                found.push(Found { what, version: e.version.clone() });
            }
        }
    }
    (found, errors)
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;

    #[test]
    fn mirrors_follow_the_source_once_each() {
        let b = bases("https://a.example/m/", &["https://b.example/m".into(), "https://a.example/m".into()]);
        assert_eq!(b, ["https://a.example/m", "https://b.example/m"]);
    }

    #[test]
    fn the_notice_says_what_to_type() {
        assert!(Found { what: "tor".into(), version: "0.2.0".into() }.notice().ends_with("333-nano module update tor"));
        assert!(Found { what: "333-nano".into(), version: "0.2.0".into() }.notice().ends_with("333-nano update"));
    }
}
