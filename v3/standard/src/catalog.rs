//! The words of the window, read from `catalog.txt` (English and Korean) and
//! `words/CODE.txt` (one file for each other language), so wording and new
//! languages never touch code. A plugin's words lie over them ([`lay_over`]).
//!
//! In a text `{}` is the next value. A language that says them in another order
//! names them: `{2}` is the second. `{day|days}` is the form of a word that goes with
//! the figure before it (the first figure when none stands before it), and
//! `{2:day|days}` the one that goes with the second. Two forms are for one and for
//! more, three as Russian has them: 1, 2 to 4, 5 and more.
//!
//! English and Korean say every key. The other languages are translated after them:
//! `words/from.txt` is the English they were made from, and a key that is new or says
//! something else since is in English until it is translated again.

use std::collections::{BTreeSet, HashMap, HashSet};
use std::path::PathBuf;
use std::sync::{Mutex, OnceLock, PoisonError, RwLock};

const CATALOG: &str = include_str!("../catalog.txt");
/// The English that the files in `words/` were made from.
const FROM: &str = include_str!("../words/from.txt");

/// A language of the window.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Lang {
    /// English, the canonical text.
    En,
    /// Korean.
    Ko,
    /// German.
    De,
    /// Spanish.
    Es,
    /// Esperanto.
    Eo,
    /// French.
    Fr,
    /// Russian.
    Ru,
    /// Japanese.
    Ja,
    /// Chinese in simplified characters.
    Hans,
    /// Chinese in traditional characters.
    Hant,
    /// One a plugin added, by its code: what it has no words for is in English.
    Added(&'static str),
}

impl Lang {
    /// Every language the app comes with, in the order the list shows them.
    pub const ALL: [Self; 10] = [Self::En, Self::Ko, Self::De, Self::Es, Self::Eo, Self::Fr, Self::Ru, Self::Ja, Self::Hans, Self::Hant];

    /// Its code: the name of its words' file, and the word in the preferences file.
    #[must_use]
    pub const fn code(self) -> &'static str {
        match self {
            Self::En => "en",
            Self::Ko => "ko",
            Self::De => "de",
            Self::Es => "es",
            Self::Eo => "eo",
            Self::Fr => "fr",
            Self::Ru => "ru",
            Self::Ja => "ja",
            Self::Hans => "zh-Hans",
            Self::Hant => "zh-Hant",
            Self::Added(code) => code,
        }
    }

    /// Its name in itself; of one a plugin added, its code.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::En => "English",
            Self::Ko => "한국어",
            Self::De => "Deutsch",
            Self::Es => "Español",
            Self::Eo => "Esperanto",
            Self::Fr => "Français",
            Self::Ru => "Русский",
            Self::Ja => "日本語",
            Self::Hans => "简体中文",
            Self::Hant => "繁體中文",
            Self::Added(code) => code,
        }
    }

    /// The text of its words: of English and Korean, their sections.
    fn words(self) -> &'static str {
        match self {
            Self::En => section("[en]"),
            Self::Ko => section("[ko]"),
            Self::De => include_str!("../words/de.txt"),
            Self::Es => include_str!("../words/es.txt"),
            Self::Eo => include_str!("../words/eo.txt"),
            Self::Fr => include_str!("../words/fr.txt"),
            Self::Ru => include_str!("../words/ru.txt"),
            Self::Ja => include_str!("../words/ja.txt"),
            Self::Hans => include_str!("../words/zh-Hans.txt"),
            Self::Hant => include_str!("../words/zh-Hant.txt"),
            Self::Added(_) => "",
        }
    }

    /// Whether its words are translated after those of English and Korean, so that some
    /// may still be missing.
    #[must_use]
    pub const fn follows(self) -> bool {
        !matches!(self, Self::En | Self::Ko | Self::Added(_))
    }

    /// Whether a space stands between its words.
    #[must_use]
    pub const fn spaced(self) -> bool {
        !matches!(self, Self::Ja | Self::Hans | Self::Hant)
    }

    /// Every language there is, with its name in itself.
    #[must_use]
    pub fn all() -> Vec<(Self, &'static str)> {
        let over = OVER.read().unwrap_or_else(PoisonError::into_inner);
        Self::ALL.into_iter().map(|l| (l, l.name())).chain(over.names.iter().map(|(code, name)| (Self::Added(code), *name))).collect()
    }

    /// The language with this code.
    #[must_use]
    pub fn of_code(code: &str) -> Option<Self> {
        Self::all().into_iter().map(|l| l.0).find(|l| l.code() == code)
    }

    /// The language the desktop asks for, else English: what Windows and macOS say the
    /// user prefers, and elsewhere `LANGUAGE`, `LC_ALL`, `LC_MESSAGES` and `LANG`. Of
    /// several, the first the app comes with.
    #[must_use]
    pub fn of_desktop() -> Self {
        sys_locale::get_locales().find_map(|l| Self::of_locale(&l)).unwrap_or(Self::En)
    }

    /// The language of a locale's name (`de-AT`, `zh_TW.UTF-8`, `zh-Hans-HK`), if the app
    /// comes with it. Chinese is traditional where its name or place says so.
    #[must_use]
    pub fn of_locale(name: &str) -> Option<Self> {
        let name = name.split(['.', '@']).next().unwrap_or_default().to_lowercase();
        let mut parts = name.split(['-', '_']);
        let language = parts.next().unwrap_or_default();
        if matches!(language, "zh" | "yue") {
            let parts: Vec<&str> = parts.collect();
            let place = parts.iter().any(|p| ["tw", "hk", "mo"].contains(p)) || language == "yue" && !parts.contains(&"cn");
            return Some(if parts.contains(&"hant") || place && !parts.contains(&"hans") { Self::Hant } else { Self::Hans });
        }
        Self::ALL.into_iter().find(|l| l.code() == language)
    }
}

/// The section `[CODE]` of the catalogue.
fn section(name: &str) -> &'static str {
    let from = CATALOG.split_once(name).map_or("", |(_, rest)| rest);
    from.split_once("\n[").map_or(from, |(all, _)| all)
}

type Table = HashMap<&'static str, &'static str>;

/// The words of `lang`, read when the first of them is asked for.
fn table(lang: Lang) -> &'static Table {
    static TABLES: [OnceLock<Table>; Lang::ALL.len()] = [const { OnceLock::new() }; Lang::ALL.len()];
    static NONE: OnceLock<Table> = OnceLock::new();
    let at = Lang::ALL.iter().position(|l| *l == lang).and_then(|i| TABLES.get(i)).unwrap_or(&NONE);
    at.get_or_init(|| {
        let mut words = read(lang.words());
        if lang.follows() {
            // Of a sentence that says something else since, the old words could mislead.
            let from = read(FROM);
            words.retain(|key, _| table(Lang::En).get(key).is_some_and(|now| from.get(key) == Some(now)));
        }
        words
    })
}

/// The `key = words` lines of `text`.
fn read(text: &'static str) -> Table {
    let lines = text.lines().map(str::trim).filter(|l| !l.starts_with('#'));
    lines.filter_map(|l| l.split_once(" = ")).map(|(key, text)| (key.trim(), text.trim())).collect()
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
    let own = table(Lang::En);
    let (mut words, mut names) = (HashMap::new(), Vec::<(&'static str, &'static str)>::new());
    for s in sheets.iter().rev() {
        let code = kept(&s.language);
        let added = !Lang::ALL.iter().any(|l| l.code() == code);
        let Ok(text) = std::fs::read_to_string(&s.file) else { continue };
        for (key, said) in text.lines().filter(|l| !l.trim_start().starts_with('#')).filter_map(|l| l.split_once('=')) {
            let (key, said) = (key.trim(), said.trim());
            let Some(english) = own.get(key) else { continue };
            // A figure must not go missing, and what only 333 says it says itself.
            let fits = slots(english) == slots(said);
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
    let may = |l: &&str| l.starts_with('#') || !OWN.iter().any(|p| l.starts_with(p));
    Lang::En.words().trim_start().lines().filter(may).fold(String::new(), |out, l| out + l + "\n")
}

/// The text of `key` in `lang`; English when the language lacks it, and the key
/// itself when English does too (a test rules that out for every key in use).
#[must_use]
pub fn tr(lang: Lang, key: &str) -> &'static str {
    if let Some(w) = OVER.read().unwrap_or_else(PoisonError::into_inner).words.as_ref().and_then(|w| w.get(&(lang.code(), key))) {
        return w;
    }
    // An unknown key is shown itself, so the screen says what is missing.
    table(lang).get(key).or_else(|| table(Lang::En).get(key)).copied().unwrap_or_else(|| kept(key))
}

/// The space a line does not break at.
pub(crate) const NO_BREAK: char = '\u{a0}';
/// The narrow one, which groups digits in French and Spanish.
const NARROW: char = '\u{202f}';

/// A piece of a text of the catalogue.
#[derive(Clone, Debug, PartialEq, Eq)]
enum Piece<'a> {
    /// Words as they are.
    Text(&'a str),
    /// The value with this place, from 0.
    Value(usize),
    /// The forms of a word, and the place of the figure it goes with.
    Forms(usize, Vec<&'a str>),
}

fn pieces(text: &str) -> Vec<Piece<'_>> {
    let mut out = Vec::new();
    let (mut rest, mut next, mut last) = (text, 0, 0);
    while let Some((before, (inside, after))) = rest.split_once('{').and_then(|(b, a)| Some((b, a.split_once('}')?))) {
        if !before.is_empty() {
            out.push(Piece::Text(before));
        }
        let place = |n: &str| n.parse::<usize>().ok().and_then(|n| n.checked_sub(1));
        if inside.is_empty() {
            out.push(Piece::Value(next));
            (last, next) = (next, next + 1);
        } else if let Some(n) = place(inside) {
            out.push(Piece::Value(n));
            last = n;
        } else if inside.contains('|') {
            let (n, forms) = inside.split_once(':').and_then(|(n, f)| Some((place(n)?, f))).unwrap_or((last, inside));
            out.push(Piece::Forms(n, forms.split('|').collect()));
        } else {
            out.extend([Piece::Text("{"), Piece::Text(inside), Piece::Text("}")]);
        }
        rest = after;
    }
    if !rest.is_empty() {
        out.push(Piece::Text(rest));
    }
    out
}

/// The places of the values a text has.
fn slots(text: &str) -> BTreeSet<usize> {
    pieces(text).into_iter().filter_map(|p| if let Piece::Value(n) = p { Some(n) } else { None }).collect()
}

/// The whole number `value` says, however its digits are grouped.
fn whole(value: &str) -> Option<u64> {
    let mut parts = value.trim_start_matches('~').split([',', '.', ' ', NO_BREAK, NARROW]);
    let first = parts.next()?;
    let rest = parts.map(|p| Some(p).filter(|p| p.len() == 3)).collect::<Option<String>>()?;
    format!("{first}{rest}").parse().ok()
}

/// Which of `forms` goes with the figure `n`; `None` is a figure that is not whole.
fn form<'a>(lang: Lang, n: Option<u64>, forms: &[&'a str]) -> &'a str {
    let at = match (forms.len(), n) {
        (3, None) => 1,
        (3, Some(n)) if n % 10 == 1 && n % 100 != 11 => 0,
        (3, Some(n)) if (2..=4).contains(&(n % 10)) && !(12..=14).contains(&(n % 100)) => 1,
        (_, Some(1)) => 0,
        // French says none as it says one.
        (_, Some(0)) if lang == Lang::Fr => 0,
        (len, _) => len.saturating_sub(1),
    };
    forms.get(at).copied().unwrap_or_default()
}

/// The text of `key` with its values and the forms that go with them (see the top of
/// this file). A figure stays on one line with the word it belongs to: the word after it
/// when one follows ("12 encrypted"), else the word before ("in 12 s"). A word (a
/// country, a name) breaks as the words around it do: glued to its neighbours
/// it made a chunk that left half a line empty before it.
#[must_use]
pub fn say(lang: Lang, key: &str, values: &[&str]) -> String {
    fill(lang, tr(lang, key), values)
}

/// [`say`], of the text itself.
pub(crate) fn fill(lang: Lang, text: &str, values: &[&str]) -> String {
    let pieces = pieces(text);
    let mut out = String::new();
    let mut joined = false;
    for (i, piece) in pieces.iter().enumerate() {
        match piece {
            Piece::Text(text) => {
                let text = text.strip_prefix(' ').filter(|_| joined).inspect(|_| out.push(NO_BREAK)).unwrap_or(text);
                out.push_str(text);
                joined = false;
            }
            Piece::Forms(n, forms) => out.push_str(form(lang, values.get(*n).and_then(|v| whole(v)), forms)),
            Piece::Value(n) => {
                let value = values.get(*n).copied().unwrap_or("");
                let figure = value.starts_with(|c: char| c.is_ascii_digit() || c == '~');
                joined = figure
                    && match (pieces.get(i + 1), pieces.get(i + 2)) {
                        (Some(Piece::Text(" ")), Some(Piece::Forms(..))) => true,
                        (Some(Piece::Text(after)), _) => after.strip_prefix(' ').is_some_and(|rest| rest.starts_with(char::is_alphabetic)),
                        _ => false,
                    };
                if figure && !joined && out.ends_with(' ') {
                    out.pop();
                    out.push(NO_BREAK);
                }
                out.push_str(&value.replace(' ', "\u{a0}"));
            }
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
    let keys = table(Lang::En).keys().filter(|k| k.starts_with("nano.") && **k != "nano.backup.ask");
    let known: Vec<(&str, &str)> = keys.flat_map(|k| tr(Lang::En, k).split("\\n").zip(tr(lang, k).split("\\n"))).filter(|(en, _)| *en != "{}").collect();
    let line = |line: &str| {
        let line = line.trim_start_matches(prompt).trim_start();
        // Of two sentences that fit, the one that leaves less in its blanks.
        let fits = known.iter().filter_map(|(en, own)| blanks(en, line).map(|v| (own, v)));
        fits.min_by_key(|(_, v)| v.iter().map(|x| x.len()).sum::<usize>()).map_or_else(|| line.to_string(), |(own, v)| fill(lang, own, &v))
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

/// A count as the language writes it: groups of three digits, with its own mark
/// between them. Spanish leaves four digits whole.
#[must_use]
pub fn count(lang: Lang, n: u64) -> String {
    let mark = match lang {
        Lang::De => '.',
        Lang::Es | Lang::Fr => NARROW,
        Lang::Ru | Lang::Eo => NO_BREAK,
        _ => ',',
    };
    let digits = n.to_string();
    if lang == Lang::Es && digits.len() < 5 {
        return digits;
    }
    let mut out = String::new();
    for (i, c) in digits.chars().enumerate() {
        if i > 0 && (digits.len() - i).is_multiple_of(3) {
            out.push(mark);
        }
        out.push(c);
    }
    out
}

/// A figure with a decimal point, `12.5`, as the language writes it.
#[must_use]
pub fn decimal(lang: Lang, figure: &str) -> String {
    let comma = matches!(lang, Lang::De | Lang::Es | Lang::Fr | Lang::Ru | Lang::Eo);
    if comma { figure.replace('.', ",") } else { figure.into() }
}

/// The unit of a size (`MB`) as the language writes it.
#[must_use]
pub fn unit(lang: Lang, unit: &str) -> String {
    match lang {
        Lang::Fr => unit.replace('B', "o"),
        Lang::Ru => unit.chars().map(|c| "BKMGTP".chars().zip("БКМГТП".chars()).find(|(l, _)| *l == c).map_or(c, |(_, r)| r)).collect(),
        _ => unit.to_string(),
    }
}

/// `figure` with its unit as the language writes the two together.
pub fn sized(lang: Lang, figure: &str, of: &str) -> String {
    let apart = !matches!(lang, Lang::En | Lang::Ko | Lang::Ja | Lang::Added(_));
    format!("{}{}{}", decimal(lang, figure), if apart { "\u{a0}" } else { "" }, unit(lang, of))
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
        _ => say(lang, "time.y", &[&count(lang, s / 31_557_600)]),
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
        _ => say(lang, "time.y", &[&count(lang, near(s, 31_557_600) / 31_557_600)]),
    }
}

/// A long span known only roughly, in its two largest units, as a person says it after
/// "about": "1 year 3 months", "2 h 10 min". A share of the smaller unit would claim more
/// than an average knows; from ten of the larger on that one says enough by itself.
#[must_use]
pub fn span(lang: Lang, seconds: f64) -> String {
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss, reason = "a span shown to a person")]
    let near = |unit: f64| (seconds / unit).round() as u64;
    let two = |larger: (&str, u64), smaller: (&str, u64)| {
        let of = |(unit, n): (&str, u64)| say(lang, unit, &[&count(lang, n)]);
        let small = Some(smaller).filter(|(_, n)| *n > 0 && larger.1 < 10).map(of);
        [Some(of(larger)), small].into_iter().flatten().collect::<Vec<_>>().join(if lang.spaced() { " " } else { "" })
    };
    if seconds < 7200.0 {
        return rough(lang, near(1.0).max(1));
    }
    // Minutes by ten: an hour and 47 of them is no better known than an hour and 50.
    let tens = near(600.0);
    if tens < 24 * 6 {
        return two(("time.hours", tens / 6), ("time.m", tens % 6 * 10));
    }
    let hours = near(3600.0);
    if hours < 60 * 24 {
        return two(("time.d", hours / 24), ("time.hours", hours % 24));
    }
    let months = near(2_629_800.0);
    if months < 12 { say(lang, "time.months", &[&months.to_string()]) } else { two(("time.y", months / 12), ("time.months", months % 12)) }
}

/// Bytes as every NMT product writes a size (`~/nmt/ui/lang/format.ts`,
/// `formatBytes`): the binary scale, one decimal above bytes, and in English no space
/// before the unit (`812B`, `64.0MB`, `5.2GB`; German `5,2 GB`, French `5,2 Go`).
#[must_use]
pub fn bytes(lang: Lang, n: u64) -> String {
    const UNITS: [&str; 5] = ["KB", "MB", "GB", "TB", "PB"];
    if n < 1024 {
        return sized(lang, &count(lang, n), "B");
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
    sized(lang, &format!("{value:.1}"), UNITS.get(unit).unwrap_or(&"PB"))
}

/// Every text of the window in `lang` (the manual's test of what it quotes).
#[cfg(test)]
pub(crate) fn texts(lang: Lang) -> Vec<&'static str> {
    table(lang).values().copied().collect()
}

/// Every key of the window with its text in `lang`.
#[cfg(test)]
pub(crate) fn every(lang: Lang) -> Vec<(&'static str, &'static str)> {
    table(lang).iter().map(|(k, t)| (*k, *t)).collect()
}

/// Tells whoever runs the tests what `lang` has still to say; no test fails of it. Straight
/// to the terminal: the words of a test that passes are not shown.
#[cfg(test)]
pub(crate) fn still(lang: Lang, what: &str, missing: &[&str]) {
    use std::io::Write as _;
    if !missing.is_empty() {
        drop(writeln!(std::io::stderr(), "{} is in English still, {} {what}: {}", lang.code(), missing.len(), missing.join(" ")));
    }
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
        let mut k: Vec<&str> = table(lang).keys().copied().collect();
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

    /// Korean says every key; what the languages that follow lack is told, and is in
    /// English until then. What they do say has the values of the English.
    #[test]
    fn every_language_has_every_key_with_the_same_blanks() {
        let english = keys(Lang::En);
        assert_eq!(keys(Lang::Ko), english, "Korean lacks or adds keys");
        for lang in Lang::ALL {
            let said = table(lang);
            still(lang, "words", &english.iter().copied().filter(|k| !said.contains_key(k)).collect::<Vec<_>>());
            for (k, text) in said {
                assert_eq!(slots(text), slots(tr(Lang::En, k)), "{k} in {}", lang.code());
                for p in pieces(text) {
                    let Piece::Forms(n, forms) = p else { continue };
                    assert!(slots(text).contains(&n), "{k} in {}: a form without its figure", lang.code());
                    let has = if lang == Lang::Ru { 3 } else { 2 };
                    assert_eq!(forms.len(), has, "{k} in {}: {forms:?}", lang.code());
                }
            }
        }
    }

    /// Run by hand once `words/` and `manual/` are translated again in every language that
    /// follows (`cargo test -- --ignored they_follow_the_english_of_today`): what they say is
    /// then taken for what the English says now. A key a language lacks stays in English.
    #[test]
    #[ignore = "writes words/from.txt and manual/from.txt"]
    fn they_follow_the_english_of_today() -> std::io::Result<()> {
        let root = env!("CARGO_MANIFEST_DIR");
        let head = "# The English that the words of the other languages were made from (src/catalog.rs).\n";
        std::fs::write(format!("{root}/words/from.txt"), format!("{head}{}\n", section("[en]").trim()))?;
        std::fs::write(format!("{root}/manual/from.txt"), crate::manual::marks())
    }

    /// A sentence left in English is one nobody translated. A command is the same everywhere.
    #[test]
    fn no_sentence_is_left_in_english() {
        for lang in Lang::ALL.into_iter().filter(|l| *l != Lang::En) {
            let left: Vec<_> = keys(lang)
                .into_iter()
                .filter(|k| {
                    let text = tr(Lang::En, k);
                    let worded = text.split(' ').filter(|w| w.len() > 1 && w.chars().all(char::is_alphabetic)).count() > 2;
                    worded && !text.starts_with("333-nano ") && *k != "tor.bridge.hint" && tr(lang, k) == text
                })
                .collect();
            assert!(left.is_empty(), "{}: {left:?}", lang.code());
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
        let counts = |lang| [7, 1_204, 1_000_000].map(|n| count(lang, n).replace([NO_BREAK, NARROW], " "));
        assert_eq!(counts(Lang::En), ["7", "1,204", "1,000,000"]);
        assert_eq!([Lang::De, Lang::Es, Lang::Fr].map(|l| counts(l).join(" / ")), ["7 / 1.204 / 1.000.000", "7 / 1204 / 1 000 000", "7 / 1 204 / 1 000 000"]);
        assert_eq!(ago(Lang::Ko, 130), "2분");
        assert_eq!([812, 8 << 20, 5_583_457_485, 1_048_575].map(|n| bytes(Lang::En, n)), ["812B", "8.0MB", "5.2GB", "1.0MB"]);
        assert_eq!([Lang::De, Lang::Fr, Lang::Ru, Lang::Ja].map(|l| bytes(l, 5_583_457_485).replace(NO_BREAK, " ")), ["5,2 GB", "5,2 Go", "5,2 ГБ", "5.2GB"]);
    }

    /// The forms of a word go with its figure as the language says them.
    #[test]
    fn a_word_goes_with_its_figure() {
        let said = |lang, text: &str, n: &[&str]| fill(lang, text, n).replace(NO_BREAK, " ");
        let days = |n: &str| said(Lang::Ru, "{} {день|дня|дней}", &[n]);
        assert_eq!(
            ["1", "2", "5", "11", "12", "21", "104", "1\u{a0}111", "1,5"].map(days),
            ["1 день", "2 дня", "5 дней", "11 дней", "12 дней", "21 день", "104 дня", "1 111 дней", "1,5 дня"]
        );
        assert_eq!(["0", "1", "2"].map(|n| said(Lang::Fr, "{} {jour|jours}", &[n])), ["0 jour", "1 jour", "2 jours"]);
        assert_eq!(["0", "1", "1.001"].map(|n| said(Lang::De, "{} {Tag|Tage}", &[n])), ["0 Tage", "1 Tag", "1.001 Tage"]);
        assert_eq!(said(Lang::Ja, "{2}回のうち{1}回", &["3", "9"]), "9回のうち3回");
        assert_eq!(said(Lang::De, "Von {} Gläubigen {2:hat|haben} bisher {2} gebetet", &["12", "1"]), "Von 12 Gläubigen hat bisher 1 gebetet");
        assert_eq!(said(Lang::Es, "{2:Queda|Quedan} {2} de {1}", &["9", "1"]), "Queda 1 de 9");
    }

    /// The desktop's language is taken by its name, never by how it starts, and Chinese
    /// by the characters of its place.
    #[test]
    fn a_locale_names_its_language() {
        let of = |name: &str| Lang::of_locale(name).map(Lang::code);
        assert_eq!(["de-AT", "es_419.UTF-8", "ru", "eo", "ja-JP"].map(of), [Some("de"), Some("es"), Some("ru"), Some("eo"), Some("ja")]);
        assert_eq!(["zh-CN", "zh_SG", "zh", "zh-Hans-HK"].map(of), [Some("zh-Hans"); 4]);
        assert_eq!(["zh-TW", "zh_HK.UTF-8", "zh-Hant", "zh-MO", "yue-HK"].map(of), [Some("zh-Hant"); 5]);
        assert_eq!(["C", "est-EE", "kok-IN", "", "POSIX"].map(of), [None; 5]);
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
