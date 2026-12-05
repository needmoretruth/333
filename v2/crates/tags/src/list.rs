//! The two lists as data: read from the files in `spec/lists/`, looked up by
//! id, code or name, and digested per version.

use alloc::string::String;
use alloc::vec::Vec;
use core::fmt::Write as _;
use n333_crypto::{Digest, domain, hash};

const PLACES: &str = include_str!("../../../spec/lists/places.txt");
const WORDS: &str = include_str!("../../../spec/lists/words.txt");

/// FROZEN: the digest of each version of `places.txt` ([`List::digest`]). A
/// new version adds its digest here and never changes an older one: an older
/// one that no longer matches means a line of it was changed, which would change
/// what tags already said mean.
pub const PLACES_DIGESTS: [(u16, Digest); 1] = [(
    1,
    [
        0x19, 0xa2, 0x6c, 0x0a, 0x06, 0xe0, 0xf3, 0x93, 0x6e, 0xc8, 0x9f, 0xeb, 0x63, 0x75, 0xcf, 0xb5, 0x06, 0x5d, 0xe2, 0x79, 0x36, 0xf5, 0x0c, 0x6a, 0xf8,
        0xbf, 0xcf, 0xdb, 0x26, 0xee, 0x2d, 0xa0,
    ],
)];

/// FROZEN: the digest of each version of `words.txt`, as [`PLACES_DIGESTS`].
pub const WORDS_DIGESTS: [(u16, Digest); 1] = [(
    1,
    [
        0xfe, 0x0e, 0x1e, 0xea, 0x31, 0xa0, 0x51, 0x13, 0x1b, 0x3f, 0x19, 0xf9, 0x4b, 0xb0, 0x93, 0x8c, 0xc9, 0xf0, 0xbe, 0x1d, 0x33, 0x65, 0xa5, 0xf9, 0x76,
        0x74, 0xfb, 0xd4, 0xbc, 0x97, 0xe5, 0xa6,
    ],
)];

/// One place or word.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Entry {
    /// Its id in tags (from 1; 0 is none).
    pub id: u32,
    /// The list version that added it.
    pub version: u16,
    /// Its code: upper-case ASCII, unique in its list (`KR`, `EARTH`, `TRUTH`).
    pub code: &'static str,
    /// Its English name.
    pub en: &'static str,
    /// Its Korean name.
    pub ko: &'static str,
}

/// A list: every entry, by id.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct List {
    /// The newest version the file holds.
    pub version: u16,
    /// The entries, entry `i` with id `i + 1`.
    pub entries: Vec<Entry>,
}

impl List {
    /// Reads a list file: `#` comments, `version N` lines, and lines of id,
    /// code, English and Korean name separated by tabs, ids counting up from 1.
    /// `None` when a line breaks that form.
    #[must_use]
    pub fn parse(text: &'static str) -> Option<Self> {
        let mut list = Self::default();
        for line in text.lines().filter(|l| !l.trim().is_empty() && !l.starts_with('#')) {
            if let Some(v) = line.strip_prefix("version ") {
                let v: u16 = v.trim().parse().ok()?;
                (v == list.version + 1).then_some(())?;
                list.version = v;
                continue;
            }
            let mut f = line.split('\t');
            let (id, code, en, ko) = (f.next()?.parse::<u32>().ok()?, f.next()?, f.next()?, f.next()?);
            let next = u32::try_from(list.entries.len()).ok()? + 1;
            let fine = id == next && list.version > 0 && f.next().is_none() && !code.is_empty();
            (fine && code.bytes().all(|b| b.is_ascii_uppercase() || b.is_ascii_digit())).then_some(())?;
            list.entries.push(Entry { id, version: list.version, code, en, ko });
        }
        Some(list)
    }

    /// The entry of `id`.
    #[must_use]
    pub fn get(&self, id: u32) -> Option<&Entry> {
        let i = usize::try_from(id.checked_sub(1)?).ok()?;
        self.entries.get(i)
    }

    /// The entry a user's text names: its code or English name in any case, or
    /// its Korean name, spaces around ignored. A code goes before a name (`MU`
    /// is Mauritius; the Greek letter is `GREEKMU` or `Mu` in Korean, `뮤`).
    #[must_use]
    pub fn find(&self, text: &str) -> Option<&Entry> {
        let t = text.trim();
        let by = |f: fn(&Entry) -> &str| self.entries.iter().find(|e| f(e).eq_ignore_ascii_case(t));
        by(|e| e.code).or_else(|| by(|e| e.en)).or_else(|| self.entries.iter().find(|e| e.ko == t))
    }

    /// What the digest of `version` is over: `id code` and a line feed for each
    /// entry of that version and the ones before, by id.
    #[must_use]
    pub fn canonical(&self, version: u16) -> String {
        let mut out = String::new();
        for e in self.entries.iter().filter(|e| e.version <= version) {
            let _ = writeln!(out, "{} {}", e.id, e.code);
        }
        out
    }

    /// The digest of `version`: `H("333.v2.list", canonical)`.
    #[must_use]
    pub fn digest(&self, version: u16) -> Digest {
        hash(domain::LIST, self.canonical(version).as_bytes())
    }
}

/// The place list this build has (empty if its file were broken, which the
/// tests rule out).
#[must_use]
pub fn places() -> List {
    List::parse(PLACES).unwrap_or_default()
}

/// The word list this build has.
#[must_use]
pub fn words() -> List {
    List::parse(WORDS).unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;
    use alloc::collections::BTreeSet;
    use alloc::string::ToString;

    #[test]
    fn the_lists_read_and_match_their_frozen_digests() {
        for (list, digests, least) in [(places(), PLACES_DIGESTS, 350), (words(), WORDS_DIGESTS, 70)] {
            assert!(list.entries.len() >= least, "{}", list.entries.len());
            assert_eq!(usize::from(list.version), digests.len(), "each version has its digest");
            for (v, d) in digests {
                assert_eq!(list.digest(v), d, "version {v}: {:02x?}", list.digest(v));
            }
        }
    }

    #[test]
    fn every_code_and_name_names_one_entry() {
        for list in [places(), words()] {
            let mut seen = BTreeSet::new();
            for e in &list.entries {
                assert!(seen.insert(e.code.to_ascii_lowercase()), "code {}", e.code);
                assert!(!e.en.is_empty() && !e.ko.is_empty(), "{}", e.code);
            }
            for e in &list.entries {
                for name in [e.code, e.en, e.ko] {
                    let found = list.find(name).map(|f| f.id);
                    let code_first = list.entries.iter().any(|o| o.code.eq_ignore_ascii_case(name));
                    assert!(found == Some(e.id) || code_first, "{name} finds {found:?}, not {}", e.id);
                }
            }
        }
        let places = places();
        assert_eq!(places.find("kr").map(|e| e.en), Some("South Korea"));
        assert_eq!(places.find(" 중국 ").map(|e| e.code), Some("CN"));
        assert_eq!(places.find("earth").map(|e| e.ko), Some("지구"));
        assert_eq!(places.find("Moon").map(|e| e.code), Some("MOON"));
        assert!(places.find("Atlantis").is_none());
        for c in 'A'..='Z' {
            assert!(places.find(&c.to_string()).is_some() && words().find(&c.to_string()).is_some(), "{c}");
        }
        for (en, ko) in [("Freedom", "자유"), ("Truth", "진실"), ("Struggle", "투쟁하다")] {
            assert_eq!(words().find(en).map(|e| e.ko), Some(ko));
        }
    }

    #[test]
    fn places_name_no_digit_so_a_number_reads_apart() {
        // `China3`: the digits at the end are the number, and no place code or
        // name ends in one.
        for e in places().entries {
            for s in [e.code, e.en, e.ko] {
                assert!(!s.ends_with(|c: char| c.is_ascii_digit()), "{s}");
            }
        }
    }

    #[test]
    fn a_broken_list_does_not_read() {
        assert!(List::parse("version 1\n1\tA\tA\tA\n3\tB\tB\tB\n").is_none(), "an id skipped");
        assert!(List::parse("1\tA\tA\tA\n").is_none(), "before any version");
        assert!(List::parse("version 2\n").is_none(), "a version skipped");
        assert!(List::parse("version 1\n1\tab\tA\tA\n").is_none(), "a lower-case code");
        let two = List::parse("version 1\n1\tA\tA\tA\nversion 2\n2\tB\tB\tB\n").unwrap();
        assert_eq!((two.version, two.get(2).map(|e| e.version)), (2, Some(2)));
        assert_eq!(two.canonical(1), "1 A\n");
        assert_eq!(two.canonical(2), "1 A\n2 B\n");
    }
}
