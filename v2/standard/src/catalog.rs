//! The words of the window, read from `catalog.txt`, so wording and new
//! languages never touch code.

use std::collections::HashMap;
use std::sync::OnceLock;

const CATALOG: &str = include_str!("../catalog.txt");

/// A language of the window.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Lang {
    /// English, the canonical text.
    En,
    /// Korean.
    Ko,
}

impl Lang {
    /// Every language, in the order the switch shows them.
    pub const ALL: [Self; 2] = [Self::En, Self::Ko];

    /// The section name in the catalogue and the word in the preferences file.
    #[must_use]
    pub const fn code(self) -> &'static str {
        match self {
            Self::En => "en",
            Self::Ko => "ko",
        }
    }

    /// The language with this code.
    #[must_use]
    pub fn of_code(code: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|l| l.code() == code)
    }

    /// The language the desktop asks for (`LANG`, `LC_ALL`, `LC_MESSAGES`), else English.
    #[must_use]
    pub fn of_desktop() -> Self {
        let wanted = ["LC_ALL", "LC_MESSAGES", "LANG"].iter().find_map(|k| std::env::var(k).ok().filter(|v| !v.is_empty())).unwrap_or_default();
        Self::ALL.into_iter().find(|l| wanted.starts_with(l.code())).unwrap_or(Self::En)
    }
}

type Table = HashMap<(&'static str, &'static str), &'static str>;

fn table() -> &'static Table {
    static TABLE: OnceLock<Table> = OnceLock::new();
    TABLE.get_or_init(|| {
        let mut out = HashMap::new();
        let mut section = "";
        for line in CATALOG.lines() {
            let line = line.trim();
            if let Some(name) = line.strip_prefix('[').and_then(|l| l.strip_suffix(']')) {
                section = name;
            } else if let Some((key, text)) = line.split_once(" = ").filter(|_| !line.starts_with('#')) {
                out.insert((section, key.trim()), text.trim());
            }
        }
        out
    })
}

/// The text of `key` in `lang`; English when the language lacks it, and the key
/// itself when English does too (a test rules that out for every key in use).
#[must_use]
pub fn tr(lang: Lang, key: &str) -> &'static str {
    let t = table();
    t.get(&(lang.code(), key)).or_else(|| t.get(&("en", key))).copied().unwrap_or_else(|| {
        // Leaked once per unknown key, so the screen shows what is missing.
        Box::leak(key.to_string().into_boxed_str())
    })
}

/// The space a line does not break at.
const NO_BREAK: char = '\u{a0}';

/// The text of `key` with each `{}` replaced by the next of `values`. A value
/// stays on one line with the word it belongs to: the word after it when one
/// follows ("12 encrypted"), else the word before ("in 12 s").
#[must_use]
pub fn say(lang: Lang, key: &str, values: &[&str]) -> String {
    let mut parts = tr(lang, key).split("{}");
    let mut out = parts.next().unwrap_or("").to_string();
    for (i, part) in parts.enumerate() {
        let joins_after = part.strip_prefix(' ').is_some_and(|rest| rest.starts_with(char::is_alphabetic));
        if !joins_after && out.ends_with(' ') {
            out.pop();
            out.push(NO_BREAK);
        }
        out.push_str(&values.get(i).copied().unwrap_or("").replace(' ', "\u{a0}"));
        match part.strip_prefix(' ').filter(|_| joins_after) {
            Some(rest) => {
                out.push(NO_BREAK);
                out.push_str(rest);
            }
            None => out.push_str(part),
        }
    }
    out
}

/// A count as the language writes it: groups of three digits.
#[must_use]
pub fn count(n: u64) -> String {
    let digits = n.to_string();
    let mut out = String::new();
    for (i, c) in digits.chars().enumerate() {
        if i > 0 && (digits.len() - i).is_multiple_of(3) {
            out.push(',');
        }
        out.push(c);
    }
    out
}

/// A span of seconds as a person says it.
#[must_use]
pub fn ago(lang: Lang, s: u64) -> String {
    match s {
        0..120 => say(lang, "time.s", &[&s.to_string()]),
        120..7200 => say(lang, "time.m", &[&(s / 60).to_string()]),
        7200..172_800 => say(lang, "time.h", &[&(s / 3600).to_string(), &(s % 3600 / 60).to_string()]),
        172_800..63_115_200 => say(lang, "time.d", &[&(s / 86_400).to_string()]),
        _ => say(lang, "time.y", &[&count(s / 31_557_600)]),
    }
}

/// Bytes as a person reads them (KB and MB of 1,024).
#[must_use]
pub fn bytes(n: u64) -> String {
    match n {
        0..1024 => format!("{n} B"),
        1024..1_048_576 => format!("{} KB", n / 1024),
        _ => format!("{} MB", n / 1_048_576),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn keys(lang: Lang) -> Vec<&'static str> {
        let mut k: Vec<&str> = table().keys().filter(|(l, _)| *l == lang.code()).map(|(_, k)| *k).collect();
        k.sort_unstable();
        k
    }

    #[test]
    fn every_language_has_every_key_with_the_same_blanks() {
        let english = keys(Lang::En);
        for lang in Lang::ALL {
            assert_eq!(keys(lang), english, "{} lacks or adds keys", lang.code());
            for k in &english {
                assert_eq!(tr(lang, k).matches("{}").count(), tr(Lang::En, k).matches("{}").count(), "{k} in {}", lang.code());
            }
        }
    }

    /// Every literal in the code that reads like a catalogue key (a known first
    /// word, a dot, lowercase words) is in the catalogue.
    #[test]
    fn every_key_in_the_code_is_in_the_catalogue() {
        let dir = concat!(env!("CARGO_MANIFEST_DIR"), "/src");
        let mut files = vec![std::path::PathBuf::from(dir)];
        let mut sources = Vec::new();
        while let Some(p) = files.pop() {
            if p.is_dir() {
                files.extend(std::fs::read_dir(&p).into_iter().flatten().flatten().map(|e| e.path()));
            } else if p.extension().is_some_and(|e| e == "rs") {
                sources.push(std::fs::read_to_string(&p).unwrap_or_default());
            }
        }
        let english = keys(Lang::En);
        let firsts: Vec<&str> = english.iter().filter_map(|k| k.split('.').next()).collect();
        let keyish = |s: &str| s.contains('.') && s.chars().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '.' || c == '_');
        let mut seen = 0;
        for text in &sources {
            // A quote as a character would shift every literal after it.
            let text = text.replace("'\"'", "").replace("\\\"", "");
            for (i, lit) in text.split('"').enumerate() {
                if i % 2 == 1 && keyish(lit) && firsts.contains(&lit.split('.').next().unwrap_or_default()) && !lit.ends_with('.') {
                    assert!(english.contains(&lit), "{lit} is not in catalog.txt");
                    seen += 1;
                }
            }
        }
        assert!(seen > 60, "the scan found the keys ({seen})");
    }

    /// A Korean particle such as 는/은, 를/을, 가/이, 로/으로 takes its form from
    /// the sound before it, so after a filled-in value it is right for some
    /// values only ("333@needmoretruth.com로" should be 으로). Korean lines put
    /// no such particle right after a `{}`. 의, 에, 에서, 까지 and 입니다 read the
    /// same after anything. Taken from OfflineCoin's word tests.
    #[test]
    fn no_korean_particle_changes_with_a_value() {
        const PARTICLES: [&str; 14] = ["으로", "이랑", "는", "은", "를", "을", "가", "이", "와", "과", "로", "랑", "야", "아"];
        let hangul = |c: char| ('\u{AC00}'..='\u{D7A3}').contains(&c);
        let after = |text: &str| -> Vec<&str> {
            text.match_indices("{}")
                .filter_map(|(at, _)| {
                    PARTICLES.into_iter().find(|p| text[at + 2..].strip_prefix(p).is_some_and(|rest| !rest.chars().next().is_some_and(hangul)))
                })
                .collect()
        };
        assert_eq!(after("{}로 메일"), ["로"]);
        assert!(after("{}에서 {} 주소로 {}입니다").is_empty());
        let wrong: Vec<String> =
            keys(Lang::Ko).into_iter().filter(|k| !after(tr(Lang::Ko, k)).is_empty()).map(|k| format!("{k}: {}", tr(Lang::Ko, k))).collect();
        assert!(wrong.is_empty(), "particles that change with the value:\n{}", wrong.join("\n"));
    }

    /// Korean that reads as machine-made to its readers: a comma right after a
    /// connective ending (-지만, -고, -며, -는데 and the like) or after 과/와,
    /// and dashes or middle dots. The plain sentence has none of them.
    #[test]
    fn korean_lines_read_as_people_write() {
        const ENDINGS: [&str; 16] = ["지만", "고", "며", "는데", "은데", "ㄴ데", "면서", "어서", "아서", "니까", "으나", "거나", "든지", "도록", "과", "와"];
        let machine = |text: &str| {
            ENDINGS.iter().any(|e| text.contains(&format!("{e},"))) || text.contains(['\u{2014}', '\u{2013}', '\u{b7}', '\u{30fb}']) || text.contains(" - ")
        };
        assert!(machine("환영하지만, 지금") && machine("막혀 있고, 쓰는") && machine("노드 \u{2014} 연결") && machine("A \u{b7} B"));
        assert!(!machine("암호화 {}, 평문 {}") && !machine("333-nano begin, join, enter"));
        let wrong: Vec<String> = keys(Lang::Ko).into_iter().filter(|k| machine(tr(Lang::Ko, k))).map(|k| format!("{k}: {}", tr(Lang::Ko, k))).collect();
        assert!(wrong.is_empty(), "Korean lines to rewrite:\n{}", wrong.join("\n"));
    }

    #[test]
    fn numbers_read_as_people_write_them() {
        assert_eq!((count(7), count(1_204), count(1_000_000)), ("7".into(), "1,204".into(), "1,000,000".into()));
        assert_eq!(ago(Lang::Ko, 130), "2분");
        assert_eq!(bytes(8 << 20), "8 MB");
    }

    #[test]
    fn a_value_keeps_to_its_word() {
        let n = NO_BREAK;
        assert_eq!(say(Lang::En, "stat.encrypt.count", &["1,420", "0"]), format!("1,420{n}encrypted, 0{n}plain"));
        assert_eq!(say(Lang::Ko, "stat.encrypt.count", &["1,420", "0"]), format!("암호화{n}1,420, 평문{n}0"));
        assert_eq!(say(Lang::En, "stat.next", &[&ago(Lang::En, 12)]), format!("Next epoch in{n}12{n}s"));
    }
}
