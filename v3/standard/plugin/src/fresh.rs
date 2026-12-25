//! What a maker says of the newest version of their plugin: a small signed text at
//! the address its `plugin.toml` gives (`updates`), beside the plugin's file.
//!
//! ```text
//! 333-plugin-update 1
//! id my-plugin
//! version 1.1.0
//! file my-plugin.333plugin
//! size 20480
//! sha256 HEX
//! key 333key:...
//! sig HEX
//! ```
//!
//! The signature is over the lines before `key`. It says what to download before
//! anything is; the file has a signature of its own, checked when it is opened.

use crate::manifest::{Manifest, is_id, is_inside};
use n333_crypto::{Family, Seed};
use n333_modkit::SourceKey;
use n333_modkit::key::{self, hex, unhex};
use n333_modkit::manifest::newer;

/// What it starts with, so that a signature over it is one over nothing else 333 signs.
const HEAD: &str = "333-plugin-update 1";

/// The most bytes of it: two signatures of the kinds 333 knows, and the rest.
pub const MOST: u64 = 128 << 10;

/// The newest version of a plugin, as its maker signed it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Fresh {
    /// The plugin's id.
    pub id: String,
    /// Its version.
    pub version: String,
    /// Its file, beside this text.
    pub file: String,
    /// The bytes of the file.
    pub size: u64,
    /// The file's SHA-256.
    pub sha256: [u8; 32],
    /// The key that signed this.
    pub key: String,
}

/// Why what an address said is no newer version of the plugin that asked.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Wrong {
    /// It is not such a text, or was changed after it was signed.
    Not,
    /// It is signed with another key than the plugin.
    OtherKey,
    /// It is of another plugin.
    OtherId,
}

impl Fresh {
    /// What is said of the file `name` with the bytes `file`, of the plugin `of`,
    /// signed with `seed`.
    #[must_use]
    pub fn make(of: &Manifest, name: &str, file: &[u8], seed: &Seed, randomness: [u8; 32]) -> Option<String> {
        let said = format!("{HEAD}\nid {}\nversion {}\nfile {name}\nsize {}\nsha256 {}\n", of.id, of.version, file.len(), hex(&Family::Sha2.digest(file)));
        let sig = key::sign(seed, said.as_bytes(), randomness)?;
        Some(format!("{said}key {}\nsig {}\n", SourceKey::of_seed(seed).text(), hex(&sig)))
    }

    /// Reads one, its signature checked against the key it names.
    ///
    /// # Errors
    /// [`Wrong::Not`].
    pub fn read(text: &[u8]) -> Result<Self, Wrong> {
        Self::parse(text).ok_or(Wrong::Not)
    }

    fn parse(text: &[u8]) -> Option<Self> {
        let text = std::str::from_utf8(text).ok()?;
        let (said, signed) = text.split_once("\nkey ")?;
        let said = format!("{said}\n");
        let (by, sig) = signed.split_once("\nsig ")?;
        let by = SourceKey::parse(by.trim())?;
        if !by.verifies(said.as_bytes(), &unhex(sig.trim())?) {
            return None;
        }
        let mut lines = said.lines();
        (lines.next()? == HEAD).then_some(())?;
        let mut next = |k: &str| lines.next()?.strip_prefix(k)?.strip_prefix(' ').map(str::to_string);
        let (id, version, file) = (next("id")?, next("version")?, next("file")?);
        let (size, sha256) = (next("size")?.parse().ok()?, unhex(&next("sha256")?)?.try_into().ok()?);
        let fine = is_id(&id, true) && is_inside(&file) && !file.contains('/') && !version.is_empty() && version.len() <= 32;
        fine.then(|| Self { id, version, file, size, sha256, key: by.text() })
    }

    /// Whether this is of the plugin `installed`, signed with `key`: by the same key,
    /// or one it names for its next versions.
    ///
    /// # Errors
    /// Why it is not.
    pub fn is_of(&self, installed: &Manifest, key: Option<&str>) -> Result<(), Wrong> {
        if self.id != installed.id {
            return Err(Wrong::OtherId);
        }
        let ours = key.is_some_and(|k| k == self.key || installed.next.contains(&self.key));
        ours.then_some(()).ok_or(Wrong::OtherKey)
    }

    /// Whether it is newer than `installed`.
    #[must_use]
    pub fn is_newer(&self, installed: &Manifest) -> bool {
        newer(&self.version, &installed.version)
    }

    /// Whether `bytes` is the file it tells of.
    #[must_use]
    pub fn matches(&self, bytes: &[u8]) -> bool {
        u64::try_from(bytes.len()) == Ok(self.size) && Family::Sha2.digest(bytes) == self.sha256
    }

    /// Where the file is, for a text read at `updates`: beside it.
    #[must_use]
    pub fn beside(&self, updates: &str) -> String {
        updates.rsplit_once('/').map_or_else(String::new, |(dir, _)| format!("{dir}/{}", self.file))
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;

    #[test]
    fn only_its_maker_says_what_the_newest_version_is() {
        let seed = Seed::from_bytes([5; 32]);
        let key = SourceKey::of_seed(&seed).text();
        let m = |v: &str| Manifest { id: "a.b".into(), version: v.into(), ..Manifest::default() };
        let text = Fresh::make(&m("1.10.0"), "a.333plugin", b"file", &seed, [1; 32]).unwrap();
        let f = Fresh::read(text.as_bytes()).unwrap();
        assert!(f.is_newer(&m("1.9.0")) && !f.is_newer(&m("1.10.0")) && !f.is_newer(&m("2.0.0")));
        assert_eq!(f.is_of(&m("1.0.0"), Some(&key)), Ok(()));
        assert_eq!(f.is_of(&m("1.0.0"), Some("333key:1:aa")), Err(Wrong::OtherKey));
        assert_eq!(f.is_of(&m("1.0.0"), None), Err(Wrong::OtherKey), "an unsigned plugin has no maker to follow");
        let named = Manifest { next: vec![key], ..m("1.0.0") };
        assert_eq!(f.is_of(&named, Some("333key:1:aa")), Ok(()), "the key the installed one named");
        assert_eq!(f.is_of(&Manifest { id: "c".into(), ..m("1.0.0") }, None), Err(Wrong::OtherId));
        assert!(f.matches(b"file") && !f.matches(b"filf") && !f.matches(b"files"));
        assert_eq!(f.beside("https://a.org/b/a.txt"), "https://a.org/b/a.333plugin");
        for changed in [text.replace("1.10.0", "9.9.9"), text.replace("a.333plugin", "../a"), text.replace(HEAD, "333-plugin-update 2"), String::new()] {
            assert_eq!(Fresh::read(changed.as_bytes()), Err(Wrong::Not));
        }
        assert_eq!(Fresh::read(Fresh::make(&m("1"), "x/y", b"", &seed, [1; 32]).unwrap().as_bytes()), Err(Wrong::Not), "a file beside it only");
    }
}
