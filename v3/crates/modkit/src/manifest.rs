//! The manifest of a module source, versions 1 and 2 (`spec/modules.md`,
//! section 3).
//!
//! ```text
//! 333-manifest 1
//! issued 1764460800
//! file 333-mod-tor 0.1.0 x86_64-linux 812345 <sha-256 of the file, 64 hex digits>
//! ```
//!
//! Version 2 (`333-manifest-2.txt`, signed by a key set: [`crate::keyset`])
//! names each file by its SHA-256, SHA3-256 and BLAKE2s-256 digests, and a
//! downloader takes a file only when all three match: whoever breaks one of
//! the families still cannot pass another file off as it. A source publishes
//! both versions while nodes before 0.12 read the first.
//!
//! ```text
//! 333-manifest 2
//! issued 1764460800
//! file 333-mod-tor 0.1.0 x86_64-linux 812345 <sha-256> <sha3-256> <blake2s-256>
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
use n333_crypto::Family;

/// FROZEN: the first line of a version 1 manifest.
pub const HEADER: &str = "333-manifest 1";

/// FROZEN: the first line of a version 2 manifest.
pub const HEADER_2: &str = "333-manifest 2";

/// FROZEN: the version 2 manifest's file name in a source.
pub const TEXT_NAME_2: &str = "333-manifest-2.txt";

/// FROZEN: the file name of the key set's signatures of the version 2
/// manifest.
pub const SIG_NAME_2: &str = "333-manifest-2.sig";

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
    /// Its SHA3-256: in a version 2 manifest, `None` in a version 1 one.
    pub sha3: Option<[u8; 32]>,
    /// Its BLAKE2s-256, as [`Self::sha3`].
    pub blake2s: Option<[u8; 32]>,
}

impl Entry {
    /// The file's name in the source.
    #[must_use]
    pub fn file_name(&self) -> String {
        format!("{}-{}-{}", self.name, self.version, self.target)
    }

    /// The entry of the file `bytes`, with all three digests.
    #[must_use]
    pub fn of(name: &str, version: &str, target: &str, bytes: &[u8]) -> Self {
        Self {
            name: name.into(),
            version: version.into(),
            target: target.into(),
            size: u64::try_from(bytes.len()).unwrap_or(u64::MAX),
            sha256: sha256(bytes),
            sha3: Some(Family::Sha3.digest(bytes)),
            blake2s: Some(Family::Blake2s.digest(bytes)),
        }
    }

    /// Whether `bytes` are this file: its size and every digest it names.
    #[must_use]
    pub fn matches(&self, bytes: &[u8]) -> bool {
        let also = |d: Option<[u8; 32]>, f: Family| d.is_none_or(|d| f.digest(bytes) == d);
        u64::try_from(bytes.len()).ok() == Some(self.size)
            && sha256(bytes) == self.sha256
            && also(self.sha3, Family::Sha3)
            && also(self.blake2s, Family::Blake2s)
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
    Family::Sha2.digest(bytes)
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

/// One `file` line's words: five in version 1, seven in version 2.
fn entry(words: &[&str], v2: bool) -> Option<Entry> {
    let (name, version, target, size, hash, more) = match words {
        [n, v, t, s, h] if !v2 => (n, v, t, s, h, None),
        [n, v, t, s, h, a, b] if v2 => (n, v, t, s, h, Some((a, b))),
        _ => return None,
    };
    let name_ok = *name == "333-nano" || name.strip_prefix(crate::PROGRAM_PREFIX).is_some_and(crate::valid_name);
    let target_ok = !target.is_empty() && target.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_');
    if !name_ok || !valid_version(version) || !target_ok {
        return None;
    }
    let digest = |h: &str| -> Option<[u8; 32]> { unhex(h)?.try_into().ok() };
    let (sha3, blake2s) = match more {
        Some((a, b)) => (Some(digest(a)?), Some(digest(b)?)),
        None => (None, None),
    };
    let (name, version, target) = ((*name).to_string(), (*version).to_string(), (*target).to_string());
    Some(Entry { name, version, target, size: size.parse().ok()?, sha256: digest(hash)?, sha3, blake2s })
}

impl Manifest {
    /// Reads a manifest; `None` if any line is malformed (a signed list with a
    /// line this reader cannot read is not half-trusted).
    #[must_use]
    pub fn parse(text: &str) -> Option<Self> {
        let mut lines = text.split_terminator('\n');
        let v2 = match lines.next()? {
            HEADER => false,
            HEADER_2 => true,
            _ => return None,
        };
        let mut m = Self::default();
        let mut issued = None;
        for line in lines {
            let words: Vec<&str> = line.split(' ').collect();
            match words.split_first()? {
                (&"issued", [n]) if issued.is_none() => issued = Some(n.parse().ok()?),
                (&"file", rest) => m.files.push(entry(rest, v2)?),
                _ => return None,
            }
        }
        m.issued = issued?;
        Some(m)
    }

    /// The version 2 text form, which the key set signs; `None` when a file
    /// lacks a digest.
    #[must_use]
    pub fn text_2(&self) -> Option<String> {
        let mut out = format!("{HEADER_2}\nissued {}\n", self.issued);
        for f in &self.files {
            let (sha3, blake2s) = (f.sha3?, f.blake2s?);
            out.push_str(&format!("file {} {} {} {} {} {} {}\n", f.name, f.version, f.target, f.size, hex(&f.sha256), hex(&sha3), hex(&blake2s)));
        }
        Some(out)
    }

    /// The version 1 text form, which is what gets signed.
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
        let e = |name: &str, version: &str| Entry { sha3: None, blake2s: None, ..Entry::of(name, version, "x86_64-linux", b"333") };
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
    fn a_version_2_manifest_names_three_digests_and_reads_back() {
        let m = Manifest { issued: 7, files: vec![Entry::of("333-nano", "0.12.0", "x86_64-linux", b"nano")] };
        let text = m.text_2().unwrap();
        assert!(text.starts_with("333-manifest 2\n"));
        assert_eq!(Manifest::parse(&text), Some(m.clone()));
        assert!(m.files[0].matches(b"nano") && !m.files[0].matches(b"nanO"));
        assert!(Manifest::parse(&text.replace("333-manifest 2", "333-manifest 1")).is_none(), "seven words are a version 2 line");
        assert!(sample().text_2().is_none(), "a version 1 entry has no second digests");
    }

    #[test]
    fn versions_compare_by_number() {
        assert!(newer("0.10.0", "0.9.9") && newer("1.0", "0.99.99") && newer("0.1.1", "0.1"));
        assert!(!newer("0.1.0", "0.1.0") && !newer("0.1.0", "0.2"));
    }
}
