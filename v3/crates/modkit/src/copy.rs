//! The list of a whole copy of 333 (`spec/modules.md`, section 6): one folder
//! that holds an entire release, its source, its writings and every system's
//! installers, so one person can hand 333 to the next with no server between.
//!
//! ```text
//! 333-copy 1
//! version 0.333.0
//! issued 1764460800
//! file <size> <sha-256> <sha3-256> <blake2s-256> install/333-standard_amd64.deb
//! ```
//!
//! The list lies in the folder as `333-copy.txt` with the official key set's
//! signatures of its exact bytes in `333-copy.sig` ([`crate::keyset`]). It names
//! every other file of the folder, so a copy made from it holds those files and
//! nothing else: nothing of the person who hands it on can travel along, and a
//! copy of a copy is the same copy.
//!
//! The signature is made under the domain of the program lists
//! (`333.v2.manifest`); the first line tells the two apart, and neither reader
//! reads the other's text.

//!
//! The files an installed 333 Standard is made of have a list of their own
//! ([`crate::app`]), in the same form under the first line `333-app 1`, so an app
//! handed on as it is installed can be checked as a whole copy is.

use crate::key::{hex, unhex};
use crate::keyset::KeySet;
use n333_crypto::Family;

/// FROZEN: the first line of a copy's list.
pub const HEADER: &str = "333-copy 1";
/// FROZEN: the list's file name in a copy.
pub const TEXT_NAME: &str = "333-copy.txt";
/// FROZEN: the signatures' file name in a copy.
pub const SIG_NAME: &str = "333-copy.sig";
/// FROZEN: the first line of the list of the installed apps' files.
pub const APP_HEADER: &str = "333-app 1";
/// FROZEN: the name of the list of the installed apps' files.
pub const APP_TEXT_NAME: &str = "333-app.txt";
/// FROZEN: the name of its signatures.
pub const APP_SIG_NAME: &str = "333-app.sig";
/// The whole copy as one file, as a release carries it.
pub const ZIP_NAME: &str = "333-copy.zip";
/// The most bytes a list is read for: some twenty thousand files.
pub const MAX_TEXT: u64 = 4 << 20;
/// The most bytes the signatures are read for.
pub const MAX_SIG: u64 = 256 << 10;
/// The most bytes one file of a copy may have, so a list cannot ask a reader
/// for more memory than it has.
pub const MAX_FILE: u64 = 1 << 30;

/// One file of a copy.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct File {
    /// Its path in the folder, parts joined with `/`.
    pub path: String,
    /// Its size in bytes.
    pub size: u64,
    /// Its SHA-256, SHA3-256 and BLAKE2s-256.
    pub digests: [[u8; 32]; 3],
}

impl File {
    /// The line of the file `bytes` at `path`.
    #[must_use]
    pub fn of(path: &str, bytes: &[u8]) -> Self {
        Self { path: path.into(), size: u64::try_from(bytes.len()).unwrap_or(u64::MAX), digests: digests(bytes) }
    }

    /// Whether `bytes` are this file: its size and all three digests.
    #[must_use]
    pub fn matches(&self, bytes: &[u8]) -> bool {
        u64::try_from(bytes.len()).ok() == Some(self.size) && digests(bytes) == self.digests
    }

    /// Its SHA-256 as people compare it by hand.
    #[must_use]
    pub fn sha256(&self) -> String {
        hex(&self.digests[0])
    }
}

fn digests(bytes: &[u8]) -> [[u8; 32]; 3] {
    [Family::Sha2.digest(bytes), Family::Sha3.digest(bytes), Family::Blake2s.digest(bytes)]
}

/// The list of a copy.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct List {
    /// The release it holds.
    pub version: String,
    /// When it was made (unix seconds).
    pub issued: u64,
    /// Its files, in path order.
    pub files: Vec<File>,
}

/// Whether `path` is safe to write on every system a copy may land on: plain
/// letters, digits, `.`, `_` and `-` in parts joined with `/`, no part that
/// starts or ends with a dot, and none Windows keeps for a device.
#[must_use]
pub fn valid_path(path: &str) -> bool {
    let part = |p: &str| {
        let stem = p.split('.').next().unwrap_or("").to_ascii_lowercase();
        let device = ["con", "prn", "aux", "nul"].contains(&stem.as_str())
            || (stem.len() == 4 && (stem.starts_with("com") || stem.starts_with("lpt")) && stem.ends_with(|c: char| c.is_ascii_digit()));
        (1..=100).contains(&p.len())
            && p.bytes().all(|b| b.is_ascii_alphanumeric() || matches!(b, b'.' | b'_' | b'-'))
            && !p.starts_with('.')
            && !p.ends_with('.')
            && !device
    };
    path.len() <= 200 && path.split('/').count() <= 6 && path.split('/').all(part) && ![TEXT_NAME, SIG_NAME].iter().any(|n| path.eq_ignore_ascii_case(n))
}

/// Whether `v` is a version as a folder name carries it: dotted numbers.
fn valid_version(v: &str) -> bool {
    (1..=4).contains(&v.split('.').count()) && v.split('.').all(|p| (1..=9).contains(&p.len()) && p.bytes().all(|b| b.is_ascii_digit()))
}

impl List {
    /// The name of the folder a copy of this list lies in.
    #[must_use]
    pub fn folder(&self) -> String {
        format!("333-{}", self.version)
    }

    /// How many bytes its files hold together.
    #[must_use]
    pub fn size(&self) -> u64 {
        self.files.iter().map(|f| f.size).fold(0, u64::saturating_add)
    }

    /// The text form, which gets signed: the files in path order.
    #[must_use]
    pub fn text(&self) -> String {
        self.text_under(HEADER)
    }

    /// The text form of a list of installed apps' files.
    #[must_use]
    pub fn app_text(&self) -> String {
        self.text_under(APP_HEADER)
    }

    fn text_under(&self, header: &str) -> String {
        let mut out = format!("{header}\nversion {}\nissued {}\n", self.version, self.issued);
        for f in &self.files {
            let [a, b, c] = f.digests.map(|d| hex(&d));
            out.push_str(&format!("file {} {a} {b} {c} {}\n", f.size, f.path));
        }
        out
    }

    /// Reads a list; `None` if any line is malformed, a path is unsafe, or two
    /// paths are one on a system that ignores case.
    #[must_use]
    pub fn parse(text: &str) -> Option<Self> {
        Self::parse_under(HEADER, text)
    }

    /// Reads a list of installed apps' files, as [`Self::parse`] reads a copy's.
    #[must_use]
    pub fn parse_app(text: &str) -> Option<Self> {
        Self::parse_under(APP_HEADER, text)
    }

    fn parse_under(header: &str, text: &str) -> Option<Self> {
        let mut lines = text.split_terminator('\n');
        if lines.next()? != header {
            return None;
        }
        let version = lines.next()?.strip_prefix("version ").filter(|v| valid_version(v))?.to_string();
        let issued = lines.next()?.strip_prefix("issued ")?.parse().ok()?;
        let digest = |h: &str| -> Option<[u8; 32]> { unhex(h)?.try_into().ok() };
        let mut files = Vec::new();
        let mut seen = std::collections::BTreeSet::new();
        for line in lines {
            let words: Vec<&str> = line.split(' ').collect();
            let ["file", size, a, b, c, path] = words.as_slice() else { return None };
            let size = size.parse().ok().filter(|s| *s <= MAX_FILE)?;
            if !valid_path(path) || !seen.insert(path.to_ascii_lowercase()) {
                return None;
            }
            files.push(File { path: (*path).to_string(), size, digests: [digest(a)?, digest(b)?, digest(c)?] });
        }
        // A file where another path has a folder could not be written.
        let clash = seen.iter().any(|p| p.match_indices('/').any(|(i, _)| p.get(..i).is_some_and(|parent| seen.contains(parent))));
        (!files.is_empty() && !clash).then_some(Self { version, issued, files })
    }

    /// Reads the list `text` only when every key of `keys` signed it.
    #[must_use]
    pub fn signed(text: &[u8], sig: &[u8], keys: &KeySet) -> Option<Self> {
        keys.verifies(text, sig).then(|| std::str::from_utf8(text).ok().and_then(Self::parse)).flatten()
    }

    /// Reads the list of installed apps' files `text` only when every key of
    /// `keys` signed it.
    #[must_use]
    pub fn signed_app(text: &[u8], sig: &[u8], keys: &KeySet) -> Option<Self> {
        keys.verifies(text, sig).then(|| std::str::from_utf8(text).ok().and_then(Self::parse_app)).flatten()
    }

    /// Whether `v` is a version a list may carry.
    #[must_use]
    pub fn versioned(v: &str) -> bool {
        valid_version(v)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use n333_crypto::Seed;

    fn sample() -> List {
        List { version: "0.333.0".into(), issued: 7, files: vec![File::of("START-HERE.html", b"hi"), File::of("install/a_amd64.deb", b"deb")] }
    }

    #[test]
    fn a_list_reads_back_and_names_its_folder() {
        let l = sample();
        assert_eq!(List::parse(&l.text()), Some(l.clone()));
        assert_eq!((l.folder().as_str(), l.size()), ("333-0.333.0", 5));
        assert!(l.files[0].matches(b"hi") && !l.files[0].matches(b"ho"));
    }

    #[test]
    fn a_list_that_could_write_elsewhere_is_refused() {
        let t = sample().text();
        for bad in ["../a", "/a", "a//b", "a/./b", ".a", "a.", "C:a", "a\\b", "nul", "COM1.txt", "333-copy.txt", "install", "INSTALL/A_AMD64.deb"] {
            assert!(List::parse(&format!("{t}{}\n", sample().text().lines().last().unwrap().replace("install/a_amd64.deb", bad))).is_none(), "{bad}");
        }
        assert!(List::parse(&t.replace("0.333.0", "../0")).is_none());
        assert!(List::parse(&format!("{t}more\n")).is_none());
        assert!(List::parse("333-copy 1\nversion 1\nissued 1\n").is_none(), "an empty copy is none");
    }

    #[test]
    fn only_the_whole_key_set_signs_a_list() {
        let seed = Seed::from_bytes([5; 32]);
        let keys = KeySet::of_seed(&seed).unwrap();
        let text = sample().text();
        let sig = crate::keyset::sign(&seed, text.as_bytes(), [1; 32], 0).unwrap();
        assert_eq!(List::signed(text.as_bytes(), &sig, &keys), Some(sample()));
        assert!(List::signed(text.replace("issued 7", "issued 8").as_bytes(), &sig, &keys).is_none());
        let other = KeySet::of_seed(&Seed::from_bytes([6; 32])).unwrap();
        assert!(List::signed(text.as_bytes(), &sig, &other).is_none());
        assert!(crate::Manifest::parse(&text).is_none(), "a copy's list is never read as a program list");
        // The two lists are told apart by their first line, under the signature.
        assert!(List::signed_app(text.as_bytes(), &sig, &keys).is_none());
        let app = sample().app_text();
        let sig = crate::keyset::sign(&seed, app.as_bytes(), [1; 32], 1).unwrap();
        assert_eq!(List::signed_app(app.as_bytes(), &sig, &keys), Some(sample()));
        assert!(List::signed(app.as_bytes(), &sig, &keys).is_none());
    }
}
