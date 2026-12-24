//! The pages the site has, the languages it can speak, and the addresses they make.
//!
//! English is at the addresses the site always had (`/`, `/about`, `/333`); every other
//! language is the same page under its own first segment (`/ko/about`, `/zh-hans/333`).
//! Which of the languages below is actually shown is not decided here: a language is
//! published only once its catalog has every message English has (see [`crate::words`]),
//! and until then its addresses answer as missing and nothing links to them.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

/// Where the site is, for the addresses that have to be whole: canonical links, the
/// sitemap, the alternates search engines are told about.
pub(crate) const ORIGIN: &str = "https://the333.dev";

/// The folder under the site directory that holds one folder of catalogs per language.
pub(crate) const WORDS: &str = "words";

/// The catalogs every page is made of besides its own: the header and footer, and the
/// words its scripts are handed.
pub(crate) const SHARED_CATALOGS: [&str; 2] = ["common.ftl", "js.ftl"];

/// When each page last changed, as `deploy` works it out from git and writes it into
/// the release. Hidden, so it is never served as a file.
pub(crate) const LASTMOD_FILE: &str = ".lastmod.json";

/// One language the site can be read in.
#[derive(Debug, PartialEq, Eq)]
pub(crate) struct Language {
    /// The BCP 47 tag: the catalog's folder, `lang`, `hreflang`, `Content-Language`.
    pub(crate) tag: &'static str,
    /// The first segment of its addresses, in lower case; empty for English.
    pub(crate) segment: &'static str,
    /// What Open Graph calls it.
    pub(crate) og_locale: &'static str,
    /// How it writes numbers: what groups thousands, what marks the decimals, and from
    /// how many digits it groups (Spanish leaves `1234` whole). The pages' scripts are
    /// handed the same marks, so a number reads one way on a page whoever wrote it.
    pub(crate) numbers: Numbers,
}

/// How a language writes numbers (CLDR's marks for it).
#[derive(Debug, PartialEq, Eq, Clone, Copy)]
pub(crate) struct Numbers {
    /// Between groups of three digits.
    pub(crate) group: &'static str,
    /// Before the decimals.
    pub(crate) decimal: &'static str,
    /// The fewest digits a whole number has before it is grouped.
    pub(crate) group_from: usize,
}

/// `1,234.5`.
const POINT: Numbers = Numbers {
    group: ",",
    decimal: ".",
    group_from: 4,
};

/// `1.234,5`.
const COMMA: Numbers = Numbers {
    group: ".",
    decimal: ",",
    group_from: 4,
};

/// The language every other one falls back to, at the addresses without a segment.
pub(crate) const ENGLISH: Language = Language {
    tag: "en",
    segment: "",
    og_locale: "en_US",
    numbers: POINT,
};

/// Every language the site has a place for, English first.
pub(crate) const LANGUAGES: [Language; 9] = [
    ENGLISH,
    Language {
        tag: "ko",
        segment: "ko",
        og_locale: "ko_KR",
        numbers: POINT,
    },
    Language {
        tag: "es",
        segment: "es",
        og_locale: "es_ES",
        numbers: Numbers {
            group_from: 5,
            ..COMMA
        },
    },
    Language {
        tag: "fr",
        segment: "fr",
        og_locale: "fr_FR",
        numbers: Numbers {
            group: "\u{202f}",
            ..COMMA
        },
    },
    Language {
        tag: "de",
        segment: "de",
        og_locale: "de_DE",
        numbers: COMMA,
    },
    Language {
        tag: "ja",
        segment: "ja",
        og_locale: "ja_JP",
        numbers: POINT,
    },
    Language {
        tag: "zh-Hans",
        segment: "zh-hans",
        og_locale: "zh_CN",
        numbers: POINT,
    },
    Language {
        tag: "zh-Hant",
        segment: "zh-hant",
        og_locale: "zh_TW",
        numbers: POINT,
    },
    Language {
        tag: "eo",
        segment: "eo",
        og_locale: "eo",
        numbers: Numbers {
            group: "\u{a0}",
            ..COMMA
        },
    },
];

impl Language {
    /// A whole number as this language writes it: `12,345`, `12.345`, `12 345`.
    pub(crate) fn number(&self, n: u64) -> String {
        self.grouped(&n.to_string())
    }

    /// A number with `places` decimals as this language writes it: `23.3`, `23,3`.
    pub(crate) fn decimal(&self, x: f64, places: usize) -> String {
        let text = format!("{:.places$}", x.abs());
        let (whole, part) = text.split_once('.').unwrap_or((&text, ""));
        let mut out = String::new();
        if x < 0.0 && text.bytes().any(|b| b.is_ascii_digit() && b != b'0') {
            out.push('-');
        }
        out.push_str(&self.grouped(whole));
        if !part.is_empty() {
            out.push_str(self.numbers.decimal);
            out.push_str(part);
        }
        out
    }

    /// Digits, grouped by threes from the right when there are enough of them.
    fn grouped(&self, digits: &str) -> String {
        if digits.len() < self.numbers.group_from {
            return digits.to_owned();
        }
        let mut out = String::with_capacity(digits.len() + digits.len() / 3 * 3);
        for (i, digit) in digits.chars().enumerate() {
            if i > 0 && (digits.len() - i).is_multiple_of(3) {
                out.push_str(self.numbers.group);
            }
            out.push(digit);
        }
        out
    }

    /// Is this the language at the addresses without a segment?
    pub(crate) fn is_english(&self) -> bool {
        self.segment.is_empty()
    }

    /// What goes in front of a page's path: empty for English, `/ko` for Korean.
    pub(crate) fn base(&self) -> String {
        if self.is_english() {
            String::new()
        } else {
            format!("/{}", self.segment)
        }
    }

    /// The path of `page` in this language: `/about`, `/ko/about`, `/` or `/ko/`.
    pub(crate) fn path(&self, page: &Page) -> String {
        format!("{}/{}", self.base(), page.route)
    }

    /// The whole address of `page` in this language.
    pub(crate) fn url(&self, page: &Page) -> String {
        format!("{ORIGIN}{}", self.path(page))
    }
}

/// The language whose addresses begin with `segment`, other than English.
pub(crate) fn language_at(segment: &str) -> Option<&'static Language> {
    LANGUAGES
        .iter()
        .find(|language| !language.is_english() && language.segment == segment)
}

/// One page: where it is, and what it is made of.
#[derive(Debug, PartialEq, Eq)]
pub(crate) struct Page {
    /// Its path after the language's segment, without the leading slash; empty for home.
    pub(crate) route: &'static str,
    /// Its template under the site directory.
    pub(crate) template: &'static str,
    /// Its own catalog in each language's folder.
    pub(crate) catalog: &'static str,
    /// The Markdown that is its body (`{{html:text}}`), for a text written elsewhere and
    /// copied in as it is. A language without its own shows English's inside its frame.
    pub(crate) text: Option<Text>,
}

/// A page's body written as Markdown elsewhere, one file per language it is written in.
#[derive(Debug, PartialEq, Eq, Clone, Copy)]
pub(crate) enum Text {
    /// `words/<tag>/<file>` in the site: a text kept for the site (the privacy policy).
    Words {
        /// The file in each language's folder.
        file: &'static str,
        /// The message said above the English where a language has no file.
        note: &'static str,
    },
    /// A book at the root of the repository: `<stem>.md` in English, `<stem>.<tag>.md` in
    /// another language (the scripture). It is one file for the repository and the site,
    /// so a release keeps it beside its `site` folder as the repository does, and it is
    /// shown with its contents linked and its verses numbered apart.
    Book {
        /// The file's name before `.md` and the language.
        stem: &'static str,
        /// The message said above the English where a language has no file.
        note: &'static str,
    },
    /// A paper at the root of the repository, named as a book is and shown as it is
    /// written (the definition of the absolute).
    Paper {
        /// The file's name before `.md` and the language.
        stem: &'static str,
        /// The message said above the English where a language has no file.
        note: &'static str,
    },
}

impl Text {
    /// The message said above the English where a language has no file of its own.
    pub(crate) fn note(self) -> &'static str {
        match self {
            Self::Words { note, .. } | Self::Book { note, .. } | Self::Paper { note, .. } => note,
        }
    }

    /// Is it a book, shown with its contents linked and its verses numbered?
    pub(crate) fn is_book(self) -> bool {
        matches!(self, Self::Book { .. })
    }

    /// The book's file in `language`, as named beside the site folder; `None` for a text
    /// kept in the site's own folders.
    pub(crate) fn beside_site(self, language: &Language) -> Option<String> {
        match self {
            Self::Words { .. } => None,
            Self::Book { stem, .. } | Self::Paper { stem, .. } if language.is_english() => {
                Some(format!("{stem}.md"))
            }
            Self::Book { stem, .. } | Self::Paper { stem, .. } => {
                Some(format!("{stem}.{}.md", language.tag))
            }
        }
    }

    /// Its file in `language` for the site folder at `site`, there or not.
    pub(crate) fn file(self, site: &Path, language: &Language) -> PathBuf {
        match self.beside_site(language) {
            Some(name) => site.join("..").join(name),
            None => site.join(self.in_words(language)),
        }
    }

    /// Its file in `language` as a path in the repository, for git.
    pub(crate) fn in_repository(self, language: &Language) -> PathBuf {
        match self.beside_site(language) {
            Some(name) => PathBuf::from(name),
            None => Path::new("site").join(self.in_words(language)),
        }
    }

    /// Where a text kept in the site's own folders is, from the site folder.
    fn in_words(self, language: &Language) -> PathBuf {
        let (Self::Words { file, .. }
        | Self::Book { stem: file, .. }
        | Self::Paper { stem: file, .. }) = self;
        Path::new(WORDS).join(language.tag).join(file)
    }
}

impl Page {
    /// Is this page's body in `language`, rather than English inside `language`'s frame?
    ///
    /// Only a page that is in a language is named as being in it: in its canonical
    /// link, its `hreflang` alternates and the sitemap. The others point at English.
    pub(crate) fn written_in(&self, site: &Path, language: &Language) -> bool {
        self.text
            .is_none_or(|text| language.is_english() || text.file(site, language).is_file())
    }
}

/// Every page that is indexed, in the order the sitemap lists them.
pub(crate) const PAGES: [Page; 11] = [
    Page {
        route: "",
        template: "index.html",
        catalog: "index.ftl",
        text: None,
    },
    Page {
        route: "network",
        template: "network.html",
        catalog: "network.ftl",
        text: None,
    },
    Page {
        route: "status",
        template: "status.html",
        catalog: "status.ftl",
        text: None,
    },
    Page {
        route: "333",
        template: "board.html",
        catalog: "board.ftl",
        text: None,
    },
    Page {
        route: "law",
        template: "law.html",
        catalog: "law.ftl",
        text: None,
    },
    Page {
        route: "scripture",
        template: "scripture.html",
        catalog: "scripture.ftl",
        text: Some(Text::Book {
            stem: "SCRIPTURE",
            note: "scripture-in-english",
        }),
    },
    Page {
        route: "absolute",
        template: "absolute.html",
        catalog: "absolute.ftl",
        text: Some(Text::Paper {
            stem: "ABSOLUTE",
            note: "absolute-in-english",
        }),
    },
    Page {
        route: "about",
        template: "about.html",
        catalog: "about.ftl",
        text: None,
    },
    Page {
        route: "start",
        template: "start.html",
        catalog: "start.ftl",
        text: None,
    },
    Page {
        route: "tab",
        template: "tab.html",
        catalog: "tab.ftl",
        text: None,
    },
    Page {
        route: "privacy",
        template: "privacy.html",
        catalog: "privacy.ftl",
        text: Some(Text::Words {
            file: "privacy.md",
            note: "privacy-in-english",
        }),
    },
];

/// The page shown for an address that names nothing. Never indexed.
pub(crate) const NOT_FOUND: Page = Page {
    route: "",
    template: "404.html",
    catalog: "404.ftl",
    text: None,
};

/// The indexed page a template file is, if it is one.
pub(crate) fn page_of(template: &str) -> Option<&'static Page> {
    PAGES.iter().find(|page| page.template == template)
}

/// When each page last changed: language tag, then route, then an ISO 8601 date.
pub(crate) type Lastmod = BTreeMap<String, BTreeMap<String, String>>;

/// The dates `deploy` wrote beside the pages, or none if there is no file.
///
/// A file that cannot be read means no dates, never a guess: a sitemap without
/// `lastmod` is correct, and one with the wrong date is not.
pub(crate) fn read_lastmod(site: &Path) -> Lastmod {
    std::fs::read(site.join(LASTMOD_FILE))
        .ok()
        .and_then(|bytes| serde_json::from_slice(&bytes).ok())
        .unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn english_keeps_the_old_addresses_and_the_others_get_a_segment() {
        let about = page_of("about.html").unwrap();
        let home = page_of("index.html").unwrap();
        let korean = language_at("ko").unwrap();
        assert_eq!(ENGLISH.url(about), "https://the333.dev/about");
        assert_eq!(ENGLISH.path(home), "/");
        assert_eq!(korean.path(home), "/ko/");
        assert_eq!(
            korean.url(page_of("board.html").unwrap()),
            "https://the333.dev/ko/333"
        );
        assert_eq!(language_at("zh-hans").unwrap().tag, "zh-Hans");
        assert_eq!(language_at(""), None);
        assert_eq!(language_at("en"), None);
    }

    #[test]
    fn the_privacy_policy_is_written_in_english_and_korean_only() {
        let site = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../site");
        let privacy = page_of("privacy.html").unwrap();
        let written: Vec<&str> = LANGUAGES
            .iter()
            .filter(|language| privacy.written_in(&site, language))
            .map(|language| language.tag)
            .collect();
        assert_eq!(written, ["en", "ko"]);
        assert!(
            page_of("about.html")
                .unwrap()
                .written_in(&site, &LANGUAGES[2])
        );
    }

    #[test]
    fn the_absolute_is_read_from_the_root_of_the_repository_with_its_proof_beside_it() {
        let site = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../site");
        let absolute = page_of("absolute.html").unwrap();
        for tag in ["en", "ko"] {
            let language = LANGUAGES.iter().find(|l| l.tag == tag).unwrap();
            assert!(absolute.written_in(&site, language), "{tag}");
            let words =
                std::fs::read_to_string(absolute.text.unwrap().file(&site, language)).unwrap();
            // The eleven lines, and each of the fifty with where it was written.
            for line in 1..=11 {
                assert!(words.contains(&format!("\n{line}. ")), "{tag} {line}");
            }
            assert_eq!(words.matches("\n- [").count(), 50, "{tag}");
        }
        let proof = std::fs::read_to_string(site.join("../ABSOLUTE.lean")).unwrap();
        assert_eq!(proof.matches(" : Rival :=").count(), 50);
        assert!(!proof.contains("sorry"));
    }

    #[test]
    fn the_scripture_is_read_from_the_root_of_the_repository_in_english_and_korean() {
        let site = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../site");
        let scripture = page_of("scripture.html").unwrap();
        let written: Vec<&str> = LANGUAGES
            .iter()
            .filter(|language| scripture.written_in(&site, language))
            .map(|language| language.tag)
            .collect();
        assert_eq!(written, ["en", "ko"]);
        let text = scripture.text.unwrap();
        let korean = language_at("ko").unwrap();
        assert_eq!(text.in_repository(korean), Path::new("SCRIPTURE.ko.md"));
        assert_eq!(text.in_repository(&ENGLISH), Path::new("SCRIPTURE.md"));
        assert!(text.file(&site, &ENGLISH).is_file());
        let privacy = page_of("privacy.html").unwrap().text.unwrap();
        assert_eq!(
            privacy.in_repository(korean),
            Path::new("site/words/ko/privacy.md")
        );
        assert_eq!(privacy.beside_site(korean), None);
    }
}
