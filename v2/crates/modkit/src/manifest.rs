//! The manifest of a module source, version 1 (`spec/modules.md`, section 3).
//!
//! ```text
//! 333-manifest 1
//! issued 1764460800
//! file 333-mod-tor 0.1.0 x86_64-linux 812345 <sha-256 of the file, 64 hex digits>
//! ```
//!
//! A source publishes `333-manifest.txt` and `333-manifest.sig` (the source key's
//! signature of the text's exact bytes) beside the files, each file under the name
//! `<name>-<version>-<target>`. A downloader checks the signature first, then each
//! file's size and SHA-256 against its line, so whoever serves the bytes (a release
//! page, any mirror, a friend's disk) cannot change one. The hash is plain SHA-256
//! so anyone can check a file by hand with `sha256sum`. `issued` only grows: a
//! downloader keeps the highest it has seen from each key and refuses an older
//! manifest, so a mirror cannot bring back an old version by replaying an old list.

use crate::key::{hex, unhex};
use sha2::{Digest, Sha256};

/// FROZEN: the first line of a version 1 manifest.
pub const HEADER: &str = "333-manifest 1";

/// FROZEN: the manifest's file name in a source.
pub const TEXT_NAME: &str = "333-manifest.txt";

/// FROZEN: the signature's file name in a source.
pub const SIG_NAME: &str = "333-manifest.sig";

/// One file a source offers.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Entry {
    /// The program: `333-nano` or `333-mod-<name>`.
    pub name: String,
    /// Its version, dotted numbers.
    pub version: String,
    /// What it runs on, `<arch>-<os>` ([`crate::target_here`]).
    pub target: String,
    /// Its size in bytes.
    pub size: u64,
    /// Its SHA-256.
    pub sha256: [u8; 32],
}

impl Entry {
    /// The file's name in the source.
    #[must_use]
    pub fn file_name(&self) -> String {
        format!("{}-{}-{}", self.name, self.version, self.target)
    }

    /// Whether `bytes` are this file.
    #[must_use]
    pub fn matches(&self, bytes: &[u8]) -> bool {
        u64::try_from(bytes.len()).ok() == Some(self.size) && sha256(bytes) == self.sha256
    }
}

/// A source's list of files.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Manifest {
    /// When it was made (unix seconds); only grows from one manifest to the next.
    pub issued: u64,
    /// The files, in the order listed.
    pub files: Vec<Entry>,
}

/// The SHA-256 of `bytes`.
#[must_use]
pub fn sha256(bytes: &[u8]) -> [u8; 32] {
    Sha256::digest(bytes).into()
}

/// Whether `v` is a version: dotted numbers, at most four.
fn valid_version(v: &str) -> bool {
    let parts: Vec<&str> = v.split('.').collect();
    (1..=4).contains(&parts.len()) && parts.iter().all(|p| !p.is_empty() && p.len() <= 9 && p.bytes().all(|b| b.is_ascii_digit()))
}

/// Whether version `a` is newer than `b` (dotted numbers compared number by number).
#[must_use]
pub fn newer(a: &str, b: &str) -> bool {
    let nums = |v: &str| v.split('.').map(|p| p.parse::<u64>().unwrap_or(0)).collect::<Vec<_>>();
    nums(a) > nums(b)
}

fn entry(words: &[&str]) -> Option<Entry> {
    let [name, version, target, size, hash] = words else {
        return None;
    };
    let name_ok = *name == "333-nano" || name.strip_prefix(crate::PROGRAM_PREFIX).is_some_and(crate::valid_name);
    let target_ok = !target.is_empty() && target.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_');
    if !name_ok || !valid_version(version) || !target_ok {
        return None;
    }
    let sha256 = unhex(hash)?.try_into().ok()?;
    Some(Entry { name: (*name).to_string(), version: (*version).to_string(), target: (*target).to_string(), size: size.parse().ok()?, sha256 })
}

impl Manifest {
    /// Reads a manifest; `None` if any line is malformed (a signed list with a
    /// line this reader cannot read is not half-trusted).
    #[must_use]
    pub fn parse(text: &str) -> Option<Self> {
        let mut lines = text.split_terminator('\n');
        if lines.next()? != HEADER {
            return None;
        }
        let mut m = Self::default();
        let mut issued = None;
        for line in lines {
            let words: Vec<&str> = line.split(' ').collect();
            match words.split_first()? {
                (&"issued", [n]) if issued.is_none() => issued = Some(n.parse().ok()?),
                (&"file", rest) => m.files.push(entry(rest)?),
                _ => return None,
            }
        }
        m.issued = issued?;
        Some(m)
    }

    /// The text form, which is what gets signed.
    #[must_use]
    pub fn text(&self) -> String {
        let mut out = format!("{HEADER}\nissued {}\n", self.issued);
        for f in &self.files {
            out.push_str(&format!("file {} {} {} {} {}\n", f.name, f.version, f.target, f.size, hex(&f.sha256)));
        }
        out
    }

    /// The newest file of program `name` for `target`.
    #[must_use]
    pub fn find(&self, name: &str, target: &str) -> Option<&Entry> {
        self.files.iter().filter(|f| f.name == name && f.target == target).reduce(|a, b| if newer(&b.version, &a.version) { b } else { a })
    }

    /// The entry a file named `<name>-<version>-<target>` stands for.
    #[must_use]
    pub fn by_file_name(&self, file: &str) -> Option<&Entry> {
        self.files.iter().find(|f| f.file_name() == file)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample() -> Manifest {
        let e =
            |name: &str, version: &str| Entry { name: name.into(), version: version.into(), target: "x86_64-linux".into(), size: 3, sha256: sha256(b"333") };
        Manifest { issued: 1_764_460_800, files: vec![e("333-mod-tor", "0.1.0"), e("333-mod-tor", "0.10.0"), e("333-nano", "0.2.0")] }
    }

    #[test]
    fn a_manifest_reads_back() {
        let m = sample();
        assert_eq!(Manifest::parse(&m.text()), Some(m.clone()));
        assert_eq!(m.find("333-mod-tor", "x86_64-linux").map(|e| e.version.as_str()), Some("0.10.0"));
        assert!(m.find("333-mod-tor", "aarch64-macos").is_none());
        assert_eq!(m.by_file_name("333-nano-0.2.0-x86_64-linux").map(|e| e.size), Some(3));
        assert!(m.files[0].matches(b"333") && !m.files[0].matches(b"334"));
    }

    #[test]
    fn a_manifest_with_any_odd_line_is_refused() {
        let t = sample().text();
        assert!(Manifest::parse(&t.replace("issued", "issued 1\nissued")).is_none());
        assert!(Manifest::parse(&format!("{t}extra line\n")).is_none());
        assert!(Manifest::parse(&t.replace("333-mod-tor", "333-mod-../tor")).is_none());
        assert!(Manifest::parse(&t.replace("0.1.0", "0.1.x")).is_none());
        assert!(Manifest::parse(&t.replace("333-manifest 1", "333-manifest 2")).is_none());
        assert!(Manifest::parse("333-manifest 1\n").is_none(), "issued is required");
    }

    #[test]
    fn versions_compare_by_number() {
        assert!(newer("0.10.0", "0.9.9") && newer("1.0", "0.99.99") && newer("0.1.1", "0.1"));
        assert!(!newer("0.1.0", "0.1.0") && !newer("0.1.0", "0.2"));
    }
}
