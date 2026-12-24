//! The maker's signature over a plugin: a list of its files by their SHA-256,
//! signed with the key schemes 333 signs its own modules with (`n333_modkit::key`).
//! It says that the same key made this file and the one before it. It does not
//! say who holds the key.

use n333_crypto::{Seed, hash};
use n333_modkit::SourceKey;
use n333_modkit::key::{self, hex, unhex};
use std::collections::BTreeMap;

/// The file of the signature, inside the plugin.
pub const FILE: &str = "plugin.sig";

/// What the list starts with, so that a signature over a plugin is one over
/// nothing else 333 signs.
const HEAD: &str = "333-plugin-files 1\n";

/// The files of a plugin: their hash and size by their names.
pub type Files = BTreeMap<String, ([u8; 32], u64)>;

/// What is signed: every file but the signature itself, in the order of their names.
#[must_use]
pub fn list(files: &Files) -> Vec<u8> {
    let mut out = HEAD.to_string();
    for (name, (sha, size)) in files.iter().filter(|(n, _)| *n != FILE) {
        out.push_str(&format!("{} {size} {name}\n", hex(sha)));
    }
    // The list is long and the signature slow: what is signed is its hash under a
    // name of its own.
    let mut text = b"333-plugin 1 ".to_vec();
    text.extend_from_slice(hex(&hash(b"333.v3.plugin-files", out.as_bytes())).as_bytes());
    text
}

/// Twelve characters that stand for `bytes`, the same each time.
#[must_use]
pub fn short_hash(bytes: &[u8]) -> String {
    hex(&hash(b"333.v3.plugin-id", bytes)).chars().take(12).collect()
}

/// The text of [`FILE`] for `files`, signed with `seed`.
#[must_use]
pub fn sign(seed: &Seed, files: &Files, randomness: [u8; 32]) -> Option<String> {
    let sig = key::sign(seed, &list(files), randomness)?;
    Some(format!("{}\n{}\n", SourceKey::of_seed(seed).text(), hex(&sig)))
}

/// The key that signed `files`, when `text` is its signature over them.
///
/// # Errors
/// When there is a signature and it is not one over these files: they were
/// changed after they were signed.
pub fn signer(text: &str, files: &Files) -> Result<SourceKey, crate::manifest::Bad> {
    let wrong = || crate::manifest::bad(format!("{FILE}: the files are not the ones that were signed"));
    let (key, sig) = text.split_once('\n').ok_or_else(wrong)?;
    let key = SourceKey::parse(key.trim()).ok_or_else(wrong)?;
    let sig = unhex(sig.trim()).ok_or_else(wrong)?;
    key.verifies(&list(files), &sig).then_some(key).ok_or_else(wrong)
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;

    #[test]
    fn a_changed_added_or_renamed_file_breaks_the_signature() {
        let seed = Seed::from_bytes([7; 32]);
        let files: Files = [("plugin.toml".into(), ([1; 32], 10)), ("a.md".into(), ([2; 32], 20))].into();
        let text = sign(&seed, &files, [3; 32]).unwrap();
        assert_eq!(signer(&text, &files).unwrap(), SourceKey::of_seed(&seed));
        let mut with = files.clone();
        with.insert(FILE.into(), ([9; 32], 1));
        assert!(signer(&text, &with).is_ok(), "the signature is not among what it signs");
        for change in [("a.md", ([3; 32], 20)), ("b.md", ([2; 32], 20)), ("a.md", ([2; 32], 21))] {
            let mut other = files.clone();
            other.insert(change.0.into(), change.1);
            assert!(signer(&text, &other).is_err(), "{change:?}");
        }
    }
}
