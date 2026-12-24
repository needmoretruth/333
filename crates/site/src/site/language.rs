//! The languages the site can speak: their addresses, and how each writes a number.

use super::{ORIGIN, Page};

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
