//! Module sources: where program files come from and which key vouches for them.
//!
//! A source is a URL folder plus the key that signs its manifest. The official
//! source is built in; the user adds others (`333-nano module source add URL KEY`),
//! and a folder on this machine is a source too (`module add ./file`). The bytes
//! may come from anywhere (a mirror, a cache, a friend's disk): only the key
//! decides, so a source that serves different bytes fails the check.

use super::fetch::{self, Route};
use n333_modkit::keyset::{self, KeySet};
use n333_modkit::manifest::{self, Manifest};
use n333_modkit::{Registry, SourceKey};
use std::path::Path;

/// The most a manifest or its signature may be.
const MAX_MANIFEST: u64 = 1 << 20;
const MAX_SIG: u64 = 128 * 1024;

/// One source.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Source {
    pub url: String,
    pub key: SourceKey,
}

/// The sources to ask, in order: the user's, then the official one.
pub(crate) fn all(reg: &Registry) -> Vec<Source> {
    reg.trusted_sources().into_iter().map(|(url, key)| Source { url, key }).collect()
}

/// Checks a manifest's text and signature against `key` and the last issue time
/// seen from it; remembers the new issue time.
///
/// # Errors
/// A wrong signature, a malformed list, or a list older than one already seen.
///
/// With a key `set` (the official source's), the version 2 manifest, signed by
/// every key of the set, each file named by all three digests.
pub(crate) fn accept(reg: &Registry, key: &SourceKey, set: Option<&KeySet>, text: &[u8], sig: &[u8]) -> Result<Manifest, String> {
    let signed = set.map_or_else(|| key.verifies(text, sig), |s| s.verifies(text, sig));
    if !signed {
        return Err(format!("the manifest is not signed by source key {}", key.short()));
    }
    let m = core::str::from_utf8(text).ok().and_then(Manifest::parse).ok_or("the manifest is malformed")?;
    if set.is_some() && m.text_2().is_none() {
        return Err("the manifest names a file without all three digests".into());
    }
    let seen = reg.seen(key).map_err(|e| e.to_string())?;
    if m.issued < seen {
        return Err(format!(
            "the manifest is older ({}) than one this machine already saw from that source ({seen}); a mirror may be replaying an old list",
            m.issued
        ));
    }
    reg.set_seen(key, m.issued).map_err(|e| e.to_string())?;
    Ok(m)
}

/// Fetches and checks the manifest of `source`.
///
/// # Errors
/// When it cannot be fetched or does not check.
pub(crate) fn manifest(reg: &Registry, source: &Source, route: Route) -> Result<Manifest, String> {
    let dir = reg.dir.join(".download");
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    let base = source.url.trim_end_matches('/');
    let set = keyset::official_for(&source.key);
    let (text_name, sig_name) = names(set.as_ref());
    let text = fetch::read(&format!("{base}/{text_name}"), &dir, MAX_MANIFEST, route)?;
    let sig = fetch::read(&format!("{base}/{sig_name}"), &dir, MAX_SIG, route)?;
    accept(reg, &source.key, set.as_ref(), &text, &sig)
}

/// The manifest's and signature's file names for a source with key set `set`
/// (version 2) or without (version 1).
fn names(set: Option<&KeySet>) -> (&'static str, &'static str) {
    if set.is_some() { (manifest::TEXT_NAME_2, manifest::SIG_NAME_2) } else { (manifest::TEXT_NAME, manifest::SIG_NAME) }
}

/// The file of `entry`, checked: the one `333-mod-update` staged if it is the
/// file the manifest names, else downloaded from `source`.
///
/// # Errors
/// When it cannot be fetched or is not the file the manifest names.
pub(crate) fn file(reg: &Registry, source: &Source, entry: &manifest::Entry, route: Route) -> Result<Vec<u8>, String> {
    let staged = reg.staged(&entry.file_name());
    if let Ok(bytes) = std::fs::read(&staged) {
        let _ = std::fs::remove_file(&staged);
        if entry.matches(&bytes) {
            return Ok(bytes);
        }
    }
    let dir = reg.dir.join(".download");
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    let url = format!("{}/{}", source.url.trim_end_matches('/'), entry.file_name());
    let bytes = fetch::read(&url, &dir, entry.size, route)?;
    if !entry.matches(&bytes) {
        return Err(format!("{url} is not the file its signed manifest names (size or SHA-256 differs)"));
    }
    Ok(bytes)
}

/// The manifest beside a local file, checked against any key this machine
/// trusts; with the key that signed it.
///
/// # Errors
/// When there is no manifest there or no trusted key signed it.
pub(crate) fn local(reg: &Registry, folder: &Path) -> Result<(Manifest, SourceKey), String> {
    let read = |n: &str| std::fs::read(folder.join(n)).ok();
    for key in all(reg).into_iter().map(|s| s.key) {
        let set = keyset::official_for(&key);
        let (text_name, sig_name) = names(set.as_ref());
        let (Some(text), Some(sig)) = (read(text_name), read(sig_name)) else {
            continue;
        };
        if set.as_ref().map_or_else(|| key.verifies(&text, &sig), |s| s.verifies(&text, &sig)) {
            return Ok((accept(reg, &key, set.as_ref(), &text, &sig)?, key));
        }
    }
    Err(format!("no source key this machine trusts signed the manifest beside that file in {} (add one: 333-nano module source add URL KEY)", folder.display()))
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;
    use n333_crypto::Seed;
    use n333_modkit::manifest::Entry;

    #[test]
    fn only_the_sources_key_and_a_fresh_list_pass() {
        let dir = std::env::temp_dir().join(format!("n333-nano-src-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let reg = Registry { dir: dir.clone() };
        let seed = Seed::from_bytes([5; 32]);
        let key = SourceKey::of_seed(&seed);
        let entry = Entry { sha3: None, blake2s: None, ..Entry::of("333-mod-meet", "0.1.0", "x86_64-linux", b"m") };
        let m = Manifest { issued: 10, files: vec![entry] };
        let sig = n333_modkit::key::sign(&seed, m.text().as_bytes(), [0; 32]).unwrap();
        assert_eq!(accept(&reg, &key, None, m.text().as_bytes(), &sig).unwrap(), m);
        let other = SourceKey::of_seed(&Seed::from_bytes([6; 32]));
        assert!(accept(&reg, &other, None, m.text().as_bytes(), &sig).unwrap_err().contains("not signed"));
        let changed = m.text().replace("0.1.0", "0.1.1");
        assert!(accept(&reg, &key, None, changed.as_bytes(), &sig).is_err(), "one changed byte fails");
        let old = Manifest { issued: 9, ..m.clone() };
        let old_sig = n333_modkit::key::sign(&seed, old.text().as_bytes(), [0; 32]).unwrap();
        assert!(accept(&reg, &key, None, old.text().as_bytes(), &old_sig).unwrap_err().contains("older"));
        // A source with a key set: the version 2 manifest signed by all its keys.
        let set = n333_modkit::keyset::KeySet::of_seed(&seed).unwrap();
        let m2 = Manifest { issued: 11, files: vec![Entry::of("333-mod-meet", "0.1.1", "x86_64-linux", b"m")] };
        let text2 = m2.text_2().unwrap();
        let sig2 = n333_modkit::keyset::sign(&seed, text2.as_bytes(), [0; 32], 0).unwrap();
        assert!(accept(&reg, &key, Some(&set), text2.as_bytes(), &sig).is_err(), "the version 1 key alone does not do");
        assert_eq!(accept(&reg, &key, Some(&set), text2.as_bytes(), &sig2).unwrap(), m2);
        let m1 = Manifest { issued: 12, ..m.clone() };
        let sig1 = n333_modkit::keyset::sign(&seed, m1.text().as_bytes(), [0; 32], 1).unwrap();
        assert!(accept(&reg, &key, Some(&set), m1.text().as_bytes(), &sig1).unwrap_err().contains("three digests"));
        let _ = std::fs::remove_dir_all(&dir);
    }
}
