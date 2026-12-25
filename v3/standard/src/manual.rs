//! The manual the window carries: one Markdown file a page and language
//! (`manual/CODE`), each written for its readers, not translated. `manual/from.txt`
//! marks the English page each language wrote its own after; one that says something
//! else since is shown in English until it is written again.
//!
//! A page is its title, what stands under it, and its sections. A heading that
//! ends in `<!-- KEY -->` explains the row of the window named by the catalogue
//! key KEY, and says that row's name word for word. Under it comes the short
//! explanation the row's "i" opens, then after a line `<!-- more -->` what
//! really happens, which the manual alone shows. A picture is
//! `![what it shows](figure:NAME)`, drawn by the window; a link to another page
//! is `[words](page.md)`, one to the specification `[stable.md 5.1](../../../spec/stable.md)`.

use crate::catalog::{Lang, tr};
use std::borrow::Cow;
use std::path::PathBuf;
use std::sync::{Arc, Mutex, OnceLock, PoisonError};

/// The repository's files on the web, for a link that leaves the manual.
const REPOSITORY: &str = "https://github.com/needmoretruth/333/blob/main/v3/spec/";

/// A page's file name without its ending, and its text in each language of [`Lang::ALL`].
type Source = (&'static str, [&'static str; Lang::ALL.len()]);

/// The mark of each English page that the other languages wrote theirs after.
const FROM: &str = include_str!("../manual/from.txt");

/// The mark of an English page's text.
fn mark(text: &str) -> String {
    n333_modkit::copy::File::of("", text.as_bytes()).sha256().chars().take(16).collect()
}

/// Whether `lang` has the page `id` as it is in `english` now.
fn has(lang: Lang, id: &str, english: &str) -> bool {
    !lang.follows() || FROM.lines().filter_map(|l| l.split_once(' ')).any(|(page, of)| page == id && of == mark(english))
}

/// `manual/from.txt` as the English pages are now.
#[cfg(test)]
pub(crate) fn marks() -> String {
    PARTS.iter().flat_map(|(_, all)| all.iter()).map(|(id, texts)| format!("{id} {}\n", mark(texts[0]))).collect()
}

macro_rules! page {
    ($id:literal) => {
        page!($id, "en" "ko" "de" "es" "eo" "fr" "ru" "ja" "zh-Hans" "zh-Hant")
    };
    ($id:literal, $($code:literal)*) => {
        ($id, [$(include_str!(concat!("../manual/", $code, "/", $id, ".md"))),*])
    };
}

/// How the Scripture is read; in English where it has no text of its own yet.
const SCRIPTURE: Source = ("scripture", [include_str!("../manual/en/scripture.md"), include_str!("../manual/ko/scripture.md"), "", "", "", "", "", "", "", ""]);

/// The pages in reading order, under the catalogue key of their part.
const PARTS: [(&str, &[Source]); 4] = [
    ("manual.part.start", &[page!("what"), page!("prayer"), page!("believer"), SCRIPTURE]),
    (
        "manual.part.computer",
        &[page!("connection"), page!("running"), page!("name"), page!("backup"), page!("offline"), page!("tags"), page!("machine"), page!("reset")],
    ),
    (
        "manual.part.extras",
        &[page!("update"), page!("export"), page!("letters"), page!("archive"), page!("esp32"), page!("meeting-point"), page!("plugins"), page!("modules")],
    ),
    ("manual.part.network", &[page!("node"), page!("finding"), page!("encryption"), page!("duties"), page!("tools")]),
];

/// Words in one style.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Span {
    /// The words.
    pub text: String,
    /// Set strong.
    pub bold: bool,
    /// Set as code.
    pub code: bool,
    /// Where they lead: a page's file (`finding.md`) or a web address.
    pub link: Option<String>,
}

/// A piece of a section.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Block {
    /// A paragraph.
    Text(Vec<Span>),
    /// A line of a list, with its number in a numbered one.
    Item(Option<String>, Vec<Span>),
    /// Two columns: what, and what it is.
    Table(Vec<[Vec<Span>; 2]>),
    /// A picture the window draws, and what it shows in words.
    Figure(String, String),
    /// A picture of a plugin: its plain pixels, and what it shows in words.
    Picture(PathBuf, String),
}

/// A heading and what stands under it; a page's first is the page itself.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Section {
    /// The heading.
    pub title: String,
    /// The row of the window it explains, by its catalogue key.
    pub key: Option<String>,
    /// The short explanation, which the row's "i" opens.
    pub brief: Vec<Block>,
    /// What only the manual says.
    pub more: Vec<Block>,
}

/// A page of the manual.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Page {
    /// Its file's name without the ending; a plugin's, `plugin/module`.
    pub id: Cow<'static, str>,
    /// The catalogue key of the part it belongs to; of a plugin's, the plugin's name.
    pub part: Cow<'static, str>,
    /// Whether a plugin brought it.
    pub added: bool,
    /// Its sections, the page's own first.
    pub sections: Vec<Section>,
}

impl Page {
    /// The name of its part.
    #[must_use]
    pub fn part_in(&self, lang: Lang) -> &str {
        if self.added { &self.part } else { tr(lang, &self.part) }
    }

    /// The page's title.
    #[must_use]
    pub fn title(&self) -> &str {
        self.sections.first().map_or("", |s| s.title.as_str())
    }
}

/// A line's words in their styles.
pub(crate) fn spans(line: &str) -> Vec<Span> {
    let mut out: Vec<Span> = Vec::new();
    let mut put = |text: &str, bold: bool, code: bool, link: Option<String>| {
        if !text.is_empty() {
            out.push(Span { text: text.to_string(), bold, code, link });
        }
    };
    let (mut rest, mut bold) = (line, false);
    while let Some(at) = rest.find(['*', '`', '[']) {
        let (before, from) = rest.split_at(at);
        put(before, bold, false, None);
        rest = if let Some(after) = from.strip_prefix("**") {
            bold = !bold;
            after
        } else if let Some((code, after)) = from.strip_prefix('`').and_then(|f| f.split_once('`')) {
            put(code, bold, true, None);
            after
        } else if let Some((words, to, after)) =
            from.strip_prefix('[').and_then(|f| f.split_once("](")).and_then(|(w, f)| f.split_once(')').map(|(to, after)| (w, to, after)))
        {
            put(words, bold, false, Some(address(to)));
            after
        } else {
            let mark = from.len() - from.char_indices().nth(1).map_or("", |(i, _)| from.get(i..).unwrap_or_default()).len();
            let (mark, after) = from.split_at(mark);
            put(mark, bold, false, None);
            after
        };
    }
    put(rest, bold, false, None);
    out
}

/// Where a link leads: a page stays its file, the specification is on the web.
fn address(to: &str) -> String {
    to.strip_prefix("../../../spec/").map_or_else(|| to.to_string(), |f| format!("{REPOSITORY}{f}"))
}

/// The number that starts a numbered list's line, and the rest.
fn numbered(l: &str) -> Option<(&str, &str)> {
    l.split_once(". ").filter(|(n, _)| !n.is_empty() && n.len() <= 2 && n.bytes().all(|b| b.is_ascii_digit()))
}

/// The lines of one piece (text between empty lines) as blocks.
fn blocks(piece: &str, out: &mut Vec<Block>) {
    if let Some((alt, name)) = piece.strip_prefix("![").and_then(|p| p.strip_suffix(')')).and_then(|p| p.split_once("](figure:")) {
        out.push(Block::Figure(name.to_string(), alt.to_string()));
        return;
    }
    // A picture of a plugin's own, by its place in it.
    if let Some((alt, file)) = piece.strip_prefix("![").and_then(|p| p.strip_suffix(')')).and_then(|p| p.split_once("](")) {
        if n333_plugin::manifest::is_inside(file) {
            out.push(Block::Picture(file.into(), alt.to_string()));
        }
        return;
    }
    if piece.starts_with('|') {
        let cells = |l: &str| {
            let mut c = l.trim_matches('|').splitn(2, '|').map(|c| spans(c.trim()));
            [c.next().unwrap_or_default(), c.next().unwrap_or_default()]
        };
        let ruled = |l: &str| l.chars().all(|c| matches!(c, '|' | '-' | ' '));
        out.push(Block::Table(piece.lines().filter(|l| !ruled(l)).map(cells).collect()));
        return;
    }
    for l in piece.lines() {
        if let Some(rest) = l.strip_prefix("- ") {
            out.push(Block::Item(None, spans(rest)));
        } else if let Some((n, rest)) = numbered(l) {
            out.push(Block::Item(Some(n.to_string()), spans(rest)));
        } else {
            out.push(Block::Text(spans(l)));
        }
    }
}

/// The sections of a page's text.
fn sections(text: &str) -> Vec<Section> {
    let mut out: Vec<Section> = Vec::new();
    let mut deep = false;
    for piece in text.split("\n\n").map(|p| p.trim_matches('\n')) {
        if let Some(h) = piece.strip_prefix("# ").or_else(|| piece.strip_prefix("## ")) {
            let (title, key) = h.split_once("<!--").map_or((h, None), |(t, k)| (t, Some(k.trim_end_matches("-->").trim().to_string())));
            out.push(Section { title: title.trim().to_string(), key, ..Section::default() });
            deep = false;
        } else if piece == "<!-- more -->" {
            deep = true;
        } else if let Some(s) = out.last_mut().filter(|_| !piece.is_empty()) {
            blocks(piece, if deep { &mut s.more } else { &mut s.brief });
        }
    }
    out
}

/// A page a plugin brings.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Added {
    /// `plugin/module`.
    pub path: String,
    /// The plugin's name, by the language's code.
    pub plugin: n333_plugin::manifest::Text,
    /// The folder of the plugin's files.
    pub dir: PathBuf,
    /// The page's file in it, by the language's code.
    pub file: n333_plugin::manifest::Text,
}

/// What plugins make of the manual, and what it reads as with that.
#[derive(Default)]
struct Made {
    added: Vec<Added>,
    away: bool,
    /// The pages of features that are away.
    without: Vec<&'static str>,
    read: Vec<(Lang, Arc<Vec<Page>>)>,
}

static MADE: Mutex<Option<Made>> = Mutex::new(None);

/// Puts the pages of plugins behind the manual's own, those of `without` left out;
/// `away` leaves no manual.
pub fn put(added: Vec<Added>, away: bool, without: Vec<&'static str>) {
    *MADE.lock().unwrap_or_else(PoisonError::into_inner) = Some(Made { added, away, without, read: Vec::new() });
}

/// The manual in `lang` with the pages plugins bring.
#[must_use]
pub fn pages(lang: Lang) -> Arc<Vec<Page>> {
    let mut made = MADE.lock().unwrap_or_else(PoisonError::into_inner);
    let made = made.get_or_insert_default();
    if let Some((_, p)) = made.read.iter().find(|(l, _)| *l == lang) {
        return Arc::clone(p);
    }
    let mut all = if made.away { Vec::new() } else { own_pages(lang).to_vec() };
    all.retain(|p| !made.without.iter().any(|w| *w == &*p.id));
    if !made.away {
        all.extend(made.added.iter().filter_map(|a| read_added(lang, a)));
    }
    let all = Arc::new(all);
    made.read.push((lang, Arc::clone(&all)));
    all
}

/// The page `a`; `None` when its file is not there any more.
fn read_added(lang: Lang, a: &Added) -> Option<Page> {
    let text = std::fs::read_to_string(a.dir.join(a.file.get(lang.code()))).ok()?;
    let mut sections = sections(&text.replace("\r\n", "\n"));
    for s in &mut sections {
        // Only 333 explains its own rows.
        s.key = None;
        for b in s.brief.iter_mut().chain(&mut s.more) {
            if let Block::Picture(p, _) = b {
                *p = crate::plugins::pixels(&a.dir, &p.display().to_string());
            }
        }
    }
    (!sections.is_empty()).then(|| Page { id: a.path.clone().into(), part: a.plugin.get(lang.code()).to_string().into(), added: true, sections })
}

/// The app's own manual in `lang`, read once.
fn own_pages(lang: Lang) -> &'static [Page] {
    static PAGES: [OnceLock<Vec<Page>>; Lang::ALL.len()] = [const { OnceLock::new() }; Lang::ALL.len()];
    // One a plugin adds has no pages of ours: they are in English.
    let at = Lang::ALL.iter().position(|l| *l == lang).unwrap_or(0);
    let read = || {
        let of = |part: &'static str, (id, texts): &Source| {
            let [english, ..] = *texts;
            let own = texts.get(at).copied().filter(|t| !t.is_empty() && has(lang, id, english));
            Page { id: (*id).into(), part: part.into(), added: false, sections: sections(own.unwrap_or(english)) }
        };
        PARTS.iter().flat_map(|(part, all)| all.iter().map(move |s| of(part, s))).collect()
    };
    PAGES.get(at).map_or(&[], |p| p.get_or_init(read))
}

/// Where the row of the window named by `key` is explained: the page and the section.
#[must_use]
pub fn find(lang: Lang, key: &str) -> Option<(usize, usize)> {
    pages(lang).iter().enumerate().find_map(|(p, page)| Some((p, page.sections.iter().position(|s| s.key.as_deref() == Some(key))?)))
}

/// The page whose file a link names (`finding.md`).
#[must_use]
pub fn linked(lang: Lang, to: &str) -> Option<usize> {
    let id = to.strip_suffix(".md")?;
    pages(lang).iter().position(|p| p.id == id)
}

/// A place a search found.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Hit {
    /// The page.
    pub page: usize,
    /// Its section.
    pub section: usize,
    /// The words around what was found: before it, itself, after it. Empty when
    /// the heading has it.
    pub around: [String; 3],
}

/// `text` without its spaces, in small letters, each letter with where it began.
pub(crate) fn folded(text: &str) -> Vec<(char, usize)> {
    text.char_indices().filter(|(_, c)| !c.is_whitespace()).flat_map(|(i, c)| c.to_lowercase().map(move |l| (l, i))).collect()
}

/// Whether `c` is of a script that writes a word between spaces and says nothing within
/// it: Latin, Greek or Cyrillic. Korean, Japanese and Chinese join words.
fn of_word(c: char) -> bool {
    c.is_alphanumeric() && c < '\u{1100}'
}

/// Where `what` stands in `text`, spaces and capitals aside, as bytes. With
/// `whole`, the gaps between the words asked for, words in Latin letters are found
/// as words: "Tor" is neither in "BitTorrent" nor in "to reveal".
pub(crate) fn place(text: &str, what: &[(char, usize)], whole: Option<usize>) -> Option<(usize, usize)> {
    let all = folded(text);
    let latin = what.first().is_some_and(|x| of_word(x.0));
    let fits = |at: usize| {
        let Some(gaps) = whole.filter(|_| latin) else { return true };
        let (Some(a), Some(z)) = (all.get(at), all.get(at + what.len() - 1)) else { return false };
        let before = text.get(..a.1).and_then(|s| s.chars().next_back());
        !before.is_some_and(of_word) && text.get(a.1..z.1).is_some_and(|s| s.matches(char::is_whitespace).count() <= gaps)
    };
    let same = |w: &[(char, usize)]| w.iter().map(|x| x.0).eq(what.iter().map(|x| x.0));
    let at = all.windows(what.len().max(1)).enumerate().find(|(at, w)| same(w) && fits(*at))?.0;
    let start = all.get(at)?.1;
    let last = all.get(at + what.len().saturating_sub(1))?.1;
    Some((start, last + text.get(last..)?.chars().next()?.len_utf8()))
}

/// The words of `b`, as a reader sees them.
#[must_use]
pub fn words(b: &Block) -> String {
    let join = |s: &[Span]| s.iter().map(|s| s.text.as_str()).collect::<String>();
    match b {
        Block::Text(s) | Block::Item(_, s) => join(s),
        Block::Table(rows) => rows.iter().map(|[a, b]| format!("{} {}", join(a), join(b))).collect::<Vec<_>>().join(" "),
        Block::Figure(_, alt) | Block::Picture(_, alt) => alt.clone(),
    }
}

/// How much of the text around a find is shown, in letters.
const AROUND: (usize, usize) = (14, 44);

/// The sections that hold `query`: those whose heading does first, then the rest
/// in reading order, each once.
#[must_use]
pub fn search(lang: Lang, query: &str) -> Vec<Hit> {
    let what = folded(query);
    if what.is_empty() {
        return Vec::new();
    }
    let hits = holding(lang, &what, Some(query.split_whitespace().count() - 1));
    // Only the middle of a word has it, as "torrent" in BitTorrent: better than nothing.
    if hits.is_empty() { holding(lang, &what, None) } else { hits }
}

fn holding(lang: Lang, what: &[(char, usize)], whole: Option<usize>) -> Vec<Hit> {
    let (mut heads, mut texts) = (Vec::new(), Vec::new());
    for (page, p) in pages(lang).iter().enumerate() {
        for (section, s) in p.sections.iter().enumerate() {
            if place(&s.title, what, whole).is_some() {
                heads.push(Hit { page, section, around: [const { String::new() }; 3] });
                continue;
            }
            let found = s.brief.iter().chain(&s.more).find_map(|b| {
                let text = words(b);
                let (a, z) = place(&text, what, whole)?;
                let (before, it, after) = (text.get(..a)?, text.get(a..z)?, text.get(z..)?);
                let from = before.char_indices().rev().nth(AROUND.0).map_or(0, |(i, _)| i);
                let short = before.get(from..)?;
                // From the next whole word, so it does not start in the middle of one.
                let short = if from == 0 || !lang.spaced() { short } else { short.split_once(' ').map_or(short, |(_, s)| s) };
                let end = after.char_indices().nth(AROUND.1).map_or(after.len(), |(i, _)| i);
                let rest = after.get(..end)?;
                let rest = if end == after.len() || !lang.spaced() { rest } else { rest.rsplit_once(' ').map_or(rest, |(s, _)| s) };
                Some([short.to_string(), it.to_string(), rest.to_string()])
            });
            if let Some(around) = found {
                texts.push(Hit { page, section, around });
            }
        }
    }
    heads.extend(texts);
    heads
}

#[cfg(test)]
#[allow(clippy::indexing_slicing, clippy::unwrap_used, clippy::panic)]
mod tests {
    // The app's own pages: what a plugin brings is its maker's to look after.
    use super::*;
    use crate::catalog::{bytes, count, still};

    /// Rows of the window that need no explanation of their own: the name and
    /// the line under it say all, or another task holds their screen.
    const PLAIN: [&str; 4] = ["mod.share", "mod.update", "mod.arti", "tor.vpn"];

    /// The pages `lang` has of its own; the others are in English.
    fn pages(lang: Lang) -> impl Iterator<Item = &'static Page> {
        let english = PARTS.iter().flat_map(|(_, all)| all.iter());
        own_pages(lang).iter().zip(english).filter(move |(_, (id, texts))| has(lang, id, texts[0])).map(|(p, _)| p)
    }

    fn keys(lang: Lang) -> Vec<&'static str> {
        own_pages(lang).iter().flat_map(|p| p.sections.iter().filter_map(|s| s.key.as_deref())).collect()
    }

    fn all(lang: Lang) -> impl Iterator<Item = (&'static Page, &'static Section, &'static Block)> {
        pages(lang).flat_map(|p| p.sections.iter().flat_map(move |s| s.brief.iter().chain(&s.more).map(move |b| (p, s, b))))
    }

    fn links(b: &Block) -> Vec<(&str, &str)> {
        match b {
            Block::Text(s) | Block::Item(_, s) => s.iter().filter_map(|s| Some((s.text.as_str(), s.link.as_deref()?))).collect(),
            Block::Table(_) | Block::Figure(..) | Block::Picture(..) => Vec::new(),
        }
    }

    #[test]
    fn a_page_reads_as_its_sections() {
        let s = sections(
            "# One <!-- way.title -->\n\nShort **strong** `code`.\n\n![A map](figure:map)\n\n<!-- more -->\n\n1. a [b](c.md)\n2. d\n\n## Two\n\n| x | y |\n|---|---|\n| 1 | 2 |\n",
        );
        assert_eq!((s[0].title.as_str(), s[0].key.as_deref(), s[0].brief.len(), s[0].more.len()), ("One", Some("way.title"), 2, 2));
        assert_eq!(s[0].brief[1], Block::Figure("map".into(), "A map".into()));
        assert_eq!(links(&s[0].more[0]), [("b", "c.md")]);
        assert_eq!(s[1].key, None);
        assert_eq!(words(&s[1].brief[0]), "x y 1 2");
        assert_eq!(words(&s[0].brief[0]), "Short strong code.");
    }

    /// Every language has the same pages explaining the same rows in the same order, and
    /// a keyed heading is the row's own name.
    #[test]
    fn every_language_explains_the_same_rows_by_their_names() {
        for lang in Lang::ALL {
            assert_eq!(keys(Lang::En), keys(lang), "{}", lang.code());
            for p in pages(lang) {
                assert!(!p.title().is_empty(), "{} has no title in {}", p.id, lang.code());
                for s in &p.sections {
                    assert!(!s.brief.is_empty(), "{}: {} says nothing", p.id, s.title);
                    if let Some(k) = &s.key {
                        assert_eq!(s.title, tr(lang, k), "{} in {}", p.id, lang.code());
                    }
                }
            }
        }
        for lang in Lang::ALL {
            let here: Vec<&str> = pages(lang).map(|p| &*p.id).collect();
            still(lang, "pages of the manual", &own_pages(lang).iter().map(|p| &*p.id).filter(|id| !here.contains(id)).collect::<Vec<_>>());
            for own in pages(lang) {
                let en = own_pages(Lang::En).iter().find(|p| p.id == own.id).unwrap();
                assert_eq!(en.sections.len(), own.sections.len(), "{} in {}: a section only one language has", en.id, lang.code());
                for (e, o) in en.sections.iter().zip(&own.sections) {
                    let pictures = |s: &Section| {
                        s.brief.iter().chain(&s.more).filter_map(|b| if let Block::Figure(f, _) = b { Some(f.clone()) } else { None }).collect::<Vec<_>>()
                    };
                    assert_eq!(pictures(e), pictures(o), "{} in {}: {}", en.id, lang.code(), o.title);
                    if lang != Lang::En {
                        for text in o.brief.iter().chain(&o.more).map(words).filter(|t| t.split(' ').count() > 4 && !t.starts_with("333-nano ")) {
                            assert!(!e.brief.iter().chain(&e.more).any(|b| words(b) == text), "{} in {}: still in English: {text}", en.id, lang.code());
                        }
                    }
                }
            }
        }
    }

    /// Every key the screen hands to an "i" is explained.
    #[test]
    fn every_i_of_the_screen_has_its_explanation() {
        let source = [
            include_str!("screen/way.rs"),
            include_str!("screen/backup.rs"),
            include_str!("screen/extra.rs"),
            include_str!("screen/expert.rs"),
            include_str!("screen/tag.rs"),
            include_str!("screen/names.rs"),
            include_str!("screen/name.rs"),
            include_str!("screen/machine.rs"),
            include_str!("screen/reset.rs"),
        ];
        let mut seen = 0;
        for text in source {
            for (i, _) in text.match_indices("/* i */ \"") {
                let key = text[i + 9..].split('"').next().unwrap_or_default();
                assert!(find(Lang::En, key).is_some(), "no page explains {key}");
                seen += 1;
            }
        }
        assert!(seen >= 6, "the scan found the marks ({seen})");
        // The rows whose key is made as they are drawn: every setting and module.
        let english = include_str!("../catalog.txt").split("\n[ko]").next().unwrap_or_default();
        let rows = english.lines().filter_map(|l| l.split_once(" = ")?.0.trim().strip_suffix(".about"));
        for row in rows.filter(|r| (r.starts_with("set.") || r.starts_with("mod.")) && !PLAIN.contains(r)) {
            assert!(find(Lang::En, row).is_some(), "no page explains {row}");
        }
    }

    /// A link leads to a page there is; one to the specification names a file and
    /// a section it has.
    #[test]
    fn every_link_and_picture_is_there() {
        let spec = concat!(env!("CARGO_MANIFEST_DIR"), "/../spec/");
        for lang in Lang::ALL {
            for (p, _, b) in all(lang) {
                for (text, to) in links(b) {
                    if let Some(file) = to.strip_prefix(REPOSITORY) {
                        let (name, n) = text.split_once(' ').unwrap_or((text, ""));
                        assert_eq!(name, file, "{}: the link's words name another file", p.id);
                        let body = std::fs::read_to_string(format!("{spec}{file}")).unwrap();
                        let has = body.lines().any(|l| l.starts_with(&format!("## {n}.")) || l.starts_with(&format!("### {n} ")));
                        assert!(has, "{}: {file} has no section {n}", p.id);
                    } else {
                        assert!(linked(lang, to).is_some(), "{}: no page {to}", p.id);
                    }
                }
                if let Block::Figure(name, alt) = b {
                    assert!(crate::screen::FIGURES.contains(&name.as_str()), "{}: no picture {name}", p.id);
                    assert!(!alt.is_empty(), "{}: {name} says nothing to who cannot see it", p.id);
                }
            }
        }
    }

    /// What the manual quotes of the window, in the quotes of its language, stands in the
    /// window's words.
    #[test]
    fn quoted_words_are_the_windows_own() {
        for lang in Lang::ALL {
            let (open, close) = match lang {
                Lang::En | Lang::Added(_) => ('"', '"'),
                Lang::Ko | Lang::Ja | Lang::Hant => ('「', '」'),
                Lang::Es | Lang::Fr | Lang::Ru => ('«', '»'),
                Lang::De | Lang::Eo => ('„', '“'),
                Lang::Hans => ('“', '”'),
            };
            let table: Vec<&str> = crate::catalog::texts(lang);
            for (p, _, b) in all(lang) {
                let text = words(b);
                let mut rest = text.as_str();
                while let Some((_, from)) = rest.split_once(open) {
                    let Some((quoted, after)) = from.split_once(close) else { panic!("{}: an open quote in {text}", p.id) };
                    // French sets its quotes apart from what they hold.
                    let quoted = quoted.trim();
                    assert!(table.contains(&quoted), "{} in {}: the window does not say {quoted}", p.id, lang.code());
                    rest = after;
                }
            }
        }
    }

    /// How the manual of `lang` says a setting is on until it is turned off.
    fn from_the_start(lang: Lang) -> &'static str {
        match lang {
            Lang::En | Lang::Added(_) => "on from the start",
            Lang::Ko => "처음부터 켜져 있습니다",
            Lang::De => "von Anfang an",
            Lang::Es => "desde el principio",
            Lang::Eo => "de la komenco",
            Lang::Fr => "dès le départ",
            Lang::Ru => "с самого начала",
            Lang::Ja => "最初からオン",
            Lang::Hans => "默认开启",
            Lang::Hant => "預設開啟",
        }
    }

    /// The figures the manual states are the program's.
    #[test]
    fn stated_defaults_are_the_programs() {
        let d = n333_run_std::Settings::default();
        let minutes = n333_rules::MAIN_EPOCH_SECONDS / 60;
        let days = n333_rules::ATTENDANCE_WINDOW * u64::from(n333_rules::MAIN_EPOCH_SECONDS) / 86_400;
        for lang in Lang::ALL {
            let here: Vec<&str> = pages(lang).map(|p| &*p.id).collect();
            let said: Vec<(&str, String)> = vec![
                ("prayer", minutes.to_string()),
                ("believer", days.to_string()),
                ("believer", n333_rules::ATTENDANCE_WINDOW.to_string()),
                ("node", count(lang, d.watch as u64)),
                ("node", d.neighbours.to_string()),
                ("connection", d.neighbours.to_string()),
                ("archive", bytes(lang, n333_engine::SERVE_NODE)),
                ("archive", bytes(lang, n333_engine::SERVE_PEER)),
                ("archive", n333_engine::HISTORY_STANDARD.to_string()),
                ("esp32", n333_engine::WATCH_SMALL.to_string()),
            ];
            let text = |id: &str| all(lang).filter(|(p, ..)| p.id == id).map(|(_, _, b)| words(b)).collect::<Vec<_>>().join("\n");
            for (page, figure) in said.iter().filter(|(page, _)| here.contains(page)) {
                // A size may stand without its idle decimal.
                let short = figure.replace(".0", "").replace(",0", "");
                assert!(text(page).contains(figure.as_str()) || text(page).contains(&short), "{page} in {} does not say {figure}", lang.code());
            }
            let on = from_the_start(lang);
            for (key, is) in [
                ("set.nearby", d.nearby),
                ("set.mainline", d.mainline_dht),
                ("set.defaults", d.default_sources),
                ("set.encrypt", true),
                ("set.push", d.push),
                ("set.relay", d.relay),
                ("set.lookups", d.lookups),
                ("set.serve", d.serve),
                ("kill", true),
                ("update.by_itself", crate::modules::default_on("update")),
                ("mod.archive", crate::modules::default_on("archive")),
                ("mod.esp32", crate::modules::default_on("esp32")),
                ("mod.meet", crate::modules::default_on("meet")),
            ] {
                let (p, s) = find(lang, key).unwrap();
                let page = &own_pages(lang)[p];
                if !here.contains(&&*page.id) {
                    continue;
                }
                let brief = page.sections[s].brief.iter().map(words).collect::<Vec<_>>().join("\n");
                assert_eq!(brief.contains(on), is, "{key} in {}: on from the start or not", lang.code());
            }
        }
    }

    /// The Korean pages read as people write: the catalogue's rules hold here too.
    #[test]
    fn korean_pages_read_as_people_write() {
        for (p, _, b) in all(Lang::Ko) {
            let text = words(b);
            assert!(!crate::catalog::machine_korean(&text), "{}: {text}", p.id);
            for word in ["지키", "세어", "센다", "셉니다", "셈"] {
                assert!(!text.contains(word), "{}: {word} in {text}", p.id);
            }
        }
    }

    #[test]
    fn a_search_finds_headings_first_and_text_whatever_the_spaces() {
        let hits = search(Lang::Ko, "역사보관");
        assert_eq!(own_pages(Lang::Ko)[hits[0].page].id, "archive");
        assert_eq!(hits[0].section, 0);
        let hits = search(Lang::En, "ONION");
        assert!(hits.iter().any(|h| own_pages(Lang::En)[h.page].id == "connection" && h.around[1].eq_ignore_ascii_case("onion")));
        let tor = search(Lang::En, "tor");
        assert!(!tor.is_empty() && tor.iter().all(|h| !h.around[0].ends_with(char::is_alphabetic) && !h.around[1].contains(' ')));
        assert!(!search(Lang::En, "kill switch").is_empty() && !search(Lang::En, "killswitch").is_empty());
        assert!(!search(Lang::En, "torrent").is_empty());
        assert!(search(Lang::En, "  ").is_empty() && search(Lang::En, "zzzzz").is_empty());
    }
}
