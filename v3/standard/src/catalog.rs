//! The words of the window, read from `catalog.txt`, so wording and new
//! languages never touch code. A plugin's words lie over them ([`lay_over`]).

use std::collections::{HashMap, HashSet};
use std::path::PathBuf;
use std::sync::{Mutex, OnceLock, PoisonError, RwLock};

const CATALOG: &str = include_str!("../catalog.txt");

/// A language of the window.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Lang {
    /// English, the canonical text.
    En,
    /// Korean.
    Ko,
    /// One a plugin added, by its code: what it has no words for is in English.
    Added(&'static str),
}

impl Lang {
    /// Every language the app comes with, in the order the switch shows them.
    pub const ALL: [Self; 2] = [Self::En, Self::Ko];

    /// The section name in the catalogue and the word in the preferences file.
    #[must_use]
    pub const fn code(self) -> &'static str {
        match self {
            Self::En => "en",
            Self::Ko => "ko",
            Self::Added(code) => code,
        }
    }

    /// Every language there is, with its name in itself.
    #[must_use]
    pub fn all() -> Vec<(Self, &'static str)> {
        let own = [(Self::En, tr(Self::En, "lang.en")), (Self::Ko, tr(Self::Ko, "lang.ko"))];
        let over = OVER.read().unwrap_or_else(PoisonError::into_inner);
        own.into_iter().chain(over.names.iter().map(|(code, name)| (Self::Added(code), *name))).collect()
    }

    /// The language with this code.
    #[must_use]
    pub fn of_code(code: &str) -> Option<Self> {
        Self::all().into_iter().map(|l| l.0).find(|l| l.code() == code)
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

/// The words of plugins, over the app's own.
struct Over {
    /// By the language's code and the key.
    words: Option<HashMap<(&'static str, &'static str), &'static str>>,
    /// The languages they add.
    names: Vec<(&'static str, &'static str)>,
}

static OVER: RwLock<Over> = RwLock::new(Over { words: None, names: Vec::new() });

/// `text`, kept as long as the program runs, once however often it is asked for.
fn kept(text: &str) -> &'static str {
    static KEPT: Mutex<Option<HashSet<&'static str>>> = Mutex::new(None);
    let mut all = KEPT.lock().unwrap_or_else(PoisonError::into_inner);
    let all = all.get_or_insert_default();
    if let Some(k) = all.get(text) {
        return k;
    }
    let k: &'static str = Box::leak(text.to_string().into_boxed_str());
    all.insert(k);
    k
}

/// What tells the user which way the node goes, who sees this computer's address
/// and what a plugin does, by how its keys begin: only 333 says it.
const OWN: [&str; 14] =
    ["way.", "kill.", "next.", "node.", "leave.", "tor.", "vpn.", "plugins.", "home.vpn_off", "home.tor", "home.no_way", "home.soon.", "error.", "nano."];

/// One file of words of a plugin.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Sheet {
    /// The language's code.
    pub language: String,
    /// Its name in itself, for one the app does not have.
    pub name: String,
    /// The file: `key = words` on each line.
    pub file: PathBuf,
    /// Made by 333: it may say everything.
    pub ours: bool,
}

/// Lays the words of `sheets` over the app's own, the first over the others, in
/// place of those laid before.
pub fn lay_over(sheets: &[Sheet]) {
    let own = table();
    let (mut words, mut names) = (HashMap::new(), Vec::<(&'static str, &'static str)>::new());
    for s in sheets.iter().rev() {
        let code = kept(&s.language);
        let added = !Lang::ALL.iter().any(|l| l.code() == code);
        let Ok(text) = std::fs::read_to_string(&s.file) else { continue };
        for (key, said) in text.lines().filter(|l| !l.trim_start().starts_with('#')).filter_map(|l| l.split_once('=')) {
            let (key, said) = (key.trim(), said.trim());
            let Some(english) = own.get(&("en", key)) else { continue };
            // A figure must not go missing, and what only 333 says it says itself.
            let fits = english.matches("{}").count() == said.matches("{}").count();
            if !said.is_empty() && fits && (s.ours || !OWN.iter().any(|p| key.starts_with(p))) {
                words.insert((code, kept(key)), kept(said));
            }
        }
        if added {
            names.retain(|n| n.0 != code);
            names.push((code, kept(if s.name.is_empty() { &s.language } else { &s.name })));
        }
    }
    names.sort_unstable();
    let mut over = OVER.write().unwrap_or_else(PoisonError::into_inner);
    *over = Over { words: Some(words).filter(|w| !w.is_empty()), names };
}

/// Every word a plugin may say another way, in English, a `key = words` line each.
#[must_use]
pub fn english() -> String {
    let all = CATALOG.split_once("[en]").and_then(|(_, r)| r.split_once("\n[")).map_or("", |(en, _)| en);
    let may = |l: &&str| l.starts_with('#') || !OWN.iter().any(|p| l.starts_with(p));
    all.trim_start().lines().filter(may).fold(String::new(), |out, l| out + l + "\n")
}

/// The text of `key` in `lang`; English when the language lacks it, and the key
/// itself when English does too (a test rules that out for every key in use).
#[must_use]
pub fn tr(lang: Lang, key: &str) -> &'static str {
    if let Some(w) = OVER.read().unwrap_or_else(PoisonError::into_inner).words.as_ref().and_then(|w| w.get(&(lang.code(), key))) {
        return w;
    }
    let t = table();
    // An unknown key is shown itself, so the screen says what is missing.
    t.get(&(lang.code(), key)).or_else(|| t.get(&("en", key))).copied().unwrap_or_else(|| kept(key))
}

/// The space a line does not break at.
pub(crate) const NO_BREAK: char = '\u{a0}';

/// The text of `key` with each `{}` replaced by the next of `values`. A figure
/// stays on one line with the word it belongs to: the word after it when one
/// follows ("12 encrypted"), else the word before ("in 12 s"). A word (a
/// country, a name) breaks as the words around it do: glued to its neighbours
/// it made a chunk that left half a line empty before it.
#[must_use]
pub fn say(lang: Lang, key: &str, values: &[&str]) -> String {
    fill(tr(lang, key), values)
}

/// [`say`], of the text itself.
pub(crate) fn fill(text: &str, values: &[&str]) -> String {
    let mut parts = text.split("{}");
    let mut out = parts.next().unwrap_or("").to_string();
    for (i, part) in parts.enumerate() {
        let value = values.get(i).copied().unwrap_or("");
        let figure = value.starts_with(|c: char| c.is_ascii_digit() || c == '~');
        let joins_after = figure && part.strip_prefix(' ').is_some_and(|rest| rest.starts_with(char::is_alphabetic));
        if figure && !joins_after && out.ends_with(' ') {
            out.pop();
            out.push(NO_BREAK);
        }
        out.push_str(&value.replace(' ', "\u{a0}"));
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

/// What the nano said, in `lang`. The nano speaks English only; each line that is
/// one of its sentences the catalogue carries as `nano.KEY` (in English exactly as
/// the nano writes it) is said again in `lang` with the values it held, after the
/// prompt the nano printed before reading a backup. Other lines stay as written.
#[must_use]
pub fn from_nano(lang: Lang, said: &str) -> String {
    let prompt = tr(Lang::En, "nano.backup.ask");
    // A sentence of several lines is known line by line; a line that is one blank
    // is a sentence of its own.
    let keys = table().keys().filter(|(l, k)| *l == "en" && k.starts_with("nano.") && *k != "nano.backup.ask");
    let known: Vec<(&str, &str)> = keys.flat_map(|(_, k)| tr(Lang::En, k).split("\\n").zip(tr(lang, k).split("\\n"))).filter(|(en, _)| *en != "{}").collect();
    let line = |line: &str| {
        let line = line.trim_start_matches(prompt).trim_start();
        // Of two sentences that fit, the one that leaves less in its blanks.
        let fits = known.iter().filter_map(|(en, own)| blanks(en, line).map(|v| (own, v)));
        fits.min_by_key(|(_, v)| v.iter().map(|x| x.len()).sum::<usize>()).map_or_else(|| line.to_string(), |(own, v)| fill(own, &v))
    };
    said.lines().map(line).collect::<Vec<_>>().join("\n")
}

/// What is wrong with a 333 name somebody typed, in the words of the nano.
#[must_use]
pub fn name_fault(lang: Lang, e: n333_wire::NameFault) -> String {
    use n333_wire::NameFault::{Length, Letter, Start};
    match e {
        Start => tr(lang, "nano.name.bad_start").into(),
        Letter(c) => say(lang, "nano.name.bad_letter", &[&c.to_string()]),
        Length(n) => say(lang, "nano.name.bad_length", &[&n.to_string()]),
    }
}

/// The values in `line` where `pattern` has `{}`, when the line is that sentence.
fn blanks<'a>(pattern: &str, line: &'a str) -> Option<Vec<&'a str>> {
    let mut parts = pattern.split("{}");
    let mut rest = line.strip_prefix(parts.next()?)?;
    let mut values = Vec::new();
    let parts: Vec<&str> = parts.collect();
    for (i, part) in parts.iter().enumerate() {
        let at = if i + 1 == parts.len() { rest.len().checked_sub(part.len()).filter(|&a| rest.get(a..) == Some(part))? } else { rest.find(part)? };
        values.push(rest.get(..at)?);
        rest = rest.get(at + part.len()..)?;
    }
    rest.is_empty().then_some(values)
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
        7200..172_800 if s % 3600 < 60 => say(lang, "time.hours", &[&(s / 3600).to_string()]),
        7200..172_800 => say(lang, "time.h", &[&(s / 3600).to_string(), &(s % 3600 / 60).to_string()]),
        172_800..63_115_200 => say(lang, "time.d", &[&(s / 86_400).to_string()]),
        _ => say(lang, "time.y", &[&count(s / 31_557_600)]),
    }
}

/// A span known only roughly (an average, an estimate), in one unit rounded as
/// a person says it after "about": 25 s, 5 min, 5 hours, 3 days, never "5 h
/// 12 min" for a figure that is not that exact.
#[must_use]
pub fn rough(lang: Lang, s: u64) -> String {
    let near = |n: u64, step: u64| ((n + step / 2) / step * step).max(step);
    match s {
        0..60 => say(lang, "time.s", &[&near(s, 5).to_string()]),
        60..5400 => say(lang, "time.m", &[&near(s, 60).div_ceil(60).to_string()]),
        5400..172_800 => say(lang, "time.hours", &[&near(s, 3600).div_ceil(3600).to_string()]),
        172_800..63_115_200 => say(lang, "time.d", &[&near(s, 86_400).div_ceil(86_400).to_string()]),
        _ => say(lang, "time.y", &[&count(near(s, 31_557_600) / 31_557_600)]),
    }
}

/// A span of time to the second, from the largest part that is not zero ("2 hours 14 min
/// 33 s"); one of years stops at the days. As the nano says it (`n333_run_std::naming`).
#[must_use]
pub fn exact(lang: Lang, seconds: f64) -> String {
    let parts = n333_run_std::naming::parts(seconds.max(1.0));
    let from = parts.iter().position(|p| *p > 0).unwrap_or(4);
    let to = if from == 0 { 2 } else { 5 };
    let units = ["time.y", "time.d", "time.hours", "time.m", "time.s"];
    let one = |unit: &'static str, n: u64| match (unit, n) {
        ("time.y", 1) => "time.y.one",
        ("time.d", 1) => "time.d.one",
        ("time.hours", 1) => "time.hours.one",
        (unit, _) => unit,
    };
    let said = parts.iter().zip(units).take(to).skip(from).map(|(n, unit)| say(lang, one(unit, *n), &[&count(*n)]));
    said.collect::<Vec<_>>().join(" ")
}

/// Bytes as every NMT product writes a size (`~/nmt/ui/lang/format.ts`,
/// `formatBytes`): the binary scale, one decimal above bytes, no space before
/// the unit (`812B`, `64.0MB`, `5.2GB`).
#[must_use]
pub fn bytes(n: u64) -> String {
    const UNITS: [&str; 5] = ["KB", "MB", "GB", "TB", "PB"];
    if n < 1024 {
        return format!("{}B", count(n));
    }
    #[allow(clippy::cast_precision_loss, reason = "a size shown to one decimal")]
    let mut value = n as f64 / 1024.0;
    let mut unit = 0;
    while value >= 1024.0 && unit < UNITS.len() - 1 {
        value /= 1024.0;
        unit += 1;
    }
    // 1,023.96KB rounds to 1024.0KB, which is 1.0MB.
    if (value * 10.0).round() >= 10240.0 && unit < UNITS.len() - 1 {
        value /= 1024.0;
        unit += 1;
    }
    format!("{value:.1}{}", UNITS.get(unit).unwrap_or(&"PB"))
}

/// Every text of the window in `lang` (the manual's test of what it quotes).
#[cfg(test)]
pub(crate) fn texts(lang: Lang) -> Vec<&'static str> {
    table().iter().filter(|((l, _), _)| *l == lang.code()).map(|(_, text)| *text).collect()
}

/// Whether Korean `text` has what marks a machine's: see the test below.
#[cfg(test)]
pub(crate) fn machine_korean(text: &str) -> bool {
    const ENDINGS: [&str; 16] = ["지만", "고", "며", "는데", "은데", "ㄴ데", "면서", "어서", "아서", "니까", "으나", "거나", "든지", "도록", "과", "와"];
    ENDINGS.iter().any(|e| text.contains(&format!("{e},"))) || text.contains(['\u{2014}', '\u{2013}', '\u{b7}', '\u{30fb}']) || text.contains(" - ")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn keys(lang: Lang) -> Vec<&'static str> {
        let mut k: Vec<&str> = table().keys().filter(|(l, _)| *l == lang.code()).map(|(_, k)| *k).collect();
        k.sort_unstable();
        k
    }

    /// The window says again in its language what the nano said in English: each
    /// `nano.KEY` is the nano's own sentence word for word, so it is recognised.
    #[test]
    fn the_nano_sentences_match_the_nano() {
        let nano: HashMap<&str, &str> = include_str!("../../crates/nano/catalog.txt").lines().filter_map(|l| l.split_once(" = ")).collect();
        for k in keys(Lang::En).into_iter().filter(|k| k.starts_with("nano.") && !k.starts_with("nano.board.")) {
            let theirs = nano.get(k.trim_start_matches("nano.")).map(|t| t.trim());
            assert_eq!(theirs, Some(tr(Lang::En, k).trim()), "{k}");
        }
        let said = "Type your backup: That is not a backup. Check it and type it again.";
        assert_eq!(from_nano(Lang::Ko, said), tr(Lang::Ko, "nano.backup.bad"));
        assert_eq!(from_nano(Lang::En, said), "That is not a backup. Check it and type it again.");
        assert_eq!(from_nano(Lang::Ko, "That backup is for another name. This node's name:\n333abc"), "다른 이름의 백업입니다. 이 노드의 이름:\n333abc");
        let taken = "It could not be saved. Nothing changed.\nThis file already holds another backup:\n/home/a/333-backups/333abc.txt";
        assert_eq!(
            from_nano(Lang::Ko, taken),
            "저장하지 못했습니다. 바뀐 것은 없습니다.\n이 파일에 이미 다른 백업이 있습니다.\n/home/a/333-backups/333abc.txt"
        );
        assert_eq!(from_nano(Lang::Ko, "Something else"), "Something else");
    }

    /// The same for what the board's module says at the end of a command.
    #[test]
    fn the_board_sentences_match_its_module() {
        let source = concat!(
            include_str!("../../crates/mod-esp32/src/main.rs"),
            include_str!("../../crates/mod-esp32/src/cable.rs"),
            include_str!("../../crates/mod-esp32/src/claim.rs")
        );
        let blank = |s: &str| {
            let mut parts = s.split('{');
            let first = parts.next().unwrap_or_default().to_string();
            parts.fold(first, |out, p| out + "{}" + p.split_once('}').map_or(p, |(_, rest)| rest))
        };
        // A named blank (`{port}`) reads as the catalogue's, and a quote's escape is none.
        let blanked = blank(source);
        for k in keys(Lang::En).into_iter().filter(|k| k.starts_with("nano.board.")) {
            let text = tr(Lang::En, k).trim_end_matches(" Set the board up next.");
            assert!(source.contains(text) || blanked.contains(text), "{k}: {text}");
        }
        assert_eq!(from_nano(Lang::Ko, "The firmware is in, version 1.2. Set the board up next."), say(Lang::Ko, "nano.board.flashed", &["1.2"]));
        assert_eq!(from_nano(Lang::Ko, "The firmware is in, version 1.2."), say(Lang::Ko, "nano.board.flashed_named", &["1.2"]));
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
        let machine = machine_korean;
        assert!(machine("환영하지만, 지금") && machine("막혀 있고, 쓰는") && machine("노드 \u{2014} 연결") && machine("A \u{b7} B"));
        assert!(!machine("암호화 {}, 평문 {}") && !machine("333-nano begin, join, enter"));
        let wrong: Vec<String> = keys(Lang::Ko).into_iter().filter(|k| machine(tr(Lang::Ko, k))).map(|k| format!("{k}: {}", tr(Lang::Ko, k))).collect();
        assert!(wrong.is_empty(), "Korean lines to rewrite:\n{}", wrong.join("\n"));
    }

    #[test]
    fn numbers_read_as_people_write_them() {
        assert_eq!((count(7), count(1_204), count(1_000_000)), ("7".into(), "1,204".into(), "1,000,000".into()));
        assert_eq!(ago(Lang::Ko, 130), "2분");
        assert_eq!([bytes(812), bytes(8 << 20), bytes(5_583_457_485), bytes(1_048_575)], ["812B", "8.0MB", "5.2GB", "1.0MB"]);
    }

    #[test]
    fn a_rough_span_is_one_rounded_unit() {
        let plain = |s: u64| rough(Lang::Ko, s).replace(NO_BREAK, " ");
        assert_eq!([2, 23, 95, 18_700, 19_000, 260_000].map(plain), ["5초", "25초", "2분", "5시간", "5시간", "3일"]);
        assert_eq!(rough(Lang::En, 18_700).replace(NO_BREAK, " "), "5 hours");
    }

    #[test]
    fn a_value_keeps_to_its_word() {
        let n = NO_BREAK;
        assert_eq!(say(Lang::En, "set.connections.value", &["1,420", "0"]), format!("1,420{n}encrypted, 0{n}not"));
        assert_eq!(say(Lang::Ko, "set.connections.value", &["1,420", "0"]), format!("암호화됨{n}1,420, 안 됨{n}0"));
        assert_eq!(say(Lang::Ko, "home.together", &["12"]), format!("신자{n}12명이 함께 기도했습니다"));
        // A word is no figure: the country breaks as the words around it.
        assert_eq!(say(Lang::Ko, "tor.warn.body", &["중국"]).matches(n).count(), 0);
    }
}
