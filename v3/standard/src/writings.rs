//! The writings of 333 the app carries: the Scripture by its books and chapters, and
//! the ones the repository's front page links to, in Markdown as they are there. They
//! are in the program, so they can be read with no node, no module and no internet.
//! Where a reader left each is a file of the home ([`keep`]).

use crate::catalog::Lang;
use crate::manual::{self, Span};
use std::path::Path;
use std::sync::OnceLock;

/// The repository's files on the web, for a link that leaves the writings.
const REPOSITORY: &str = "https://github.com/needmoretruth/333/blob/main/";

/// The word the Scripture is known by.
pub const SCRIPTURE: &str = "scripture";
/// And the one about who made the program and founded the religion, which the N opens.
pub const MAKER: &str = "needmoretruth";

/// One writing: its word, its file in the repository, and its text in English and, where
/// there is one, in Korean.
struct Source {
    word: &'static str,
    file: &'static str,
    texts: (&'static str, Option<&'static str>),
    /// Each of them, once it was read.
    made: [OnceLock<Writing>; 2],
}

const fn source(word: &'static str, file: &'static str, english: &'static str, korean: Option<&'static str>) -> Source {
    Source { word, file, texts: (english, korean), made: [const { OnceLock::new() }; 2] }
}

/// The writings in the order they are listed.
static ALL: [Source; 9] = [
    source(SCRIPTURE, "SCRIPTURE", include_str!("../../../SCRIPTURE.md"), Some(include_str!("../../../SCRIPTURE.ko.md"))),
    source("readme", "README", include_str!("../../../README.md"), Some(include_str!("../../../README.ko.md"))),
    source(MAKER, "NEEDMORETRUTH", include_str!("../../../NEEDMORETRUTH.md"), Some(include_str!("../../../NEEDMORETRUTH.ko.md"))),
    source("absolute", "ABSOLUTE", include_str!("../../../ABSOLUTE.md"), Some(include_str!("../../../ABSOLUTE.ko.md"))),
    source("law", "LAW", include_str!("../../../LAW.md"), None),
    source("recommendations", "RECOMMENDATIONS", include_str!("../../../RECOMMENDATIONS.md"), None),
    source("covenant", "COVENANT", include_str!("../../../COVENANT.md"), None),
    source("vision", "VISION", include_str!("../../../VISION.md"), None),
    source("letter", "LETTER", include_str!("../../../LETTER.md"), None),
];

/// The words of the writings beside the Scripture.
pub fn others() -> impl Iterator<Item = &'static str> {
    ALL.iter().map(|s| s.word).filter(|w| *w != SCRIPTURE)
}

/// A piece of a writing.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Block {
    /// A heading under the writing's own, and how deep.
    Heading(usize, String),
    /// A paragraph.
    Text(Vec<Span>),
    /// A verse of the Scripture, or a line of a numbered list: its number and words.
    Numbered(String, Vec<Span>),
    /// A line of a list.
    Item(Vec<Span>),
    /// Words of somebody.
    Quote(Vec<Span>),
    /// Lines to be typed as they are.
    Code(String),
    /// Rows of cells, the first the names of the columns.
    Table(Vec<Vec<Vec<Span>>>),
}

impl Block {
    /// Its words, as a reader sees them.
    #[must_use]
    pub fn words(&self) -> String {
        let join = |s: &[Span]| s.iter().map(|s| s.text.as_str()).collect::<String>();
        match self {
            Self::Heading(_, s) | Self::Code(s) => s.clone(),
            Self::Text(s) | Self::Numbered(_, s) | Self::Item(s) | Self::Quote(s) => join(s),
            Self::Table(rows) => rows.iter().flatten().map(|c| join(c)).collect::<Vec<_>>().join(" "),
        }
    }
}

/// A book of the Scripture; the word to the reader before them is one without chapters.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Book {
    /// Its name.
    pub title: String,
    /// Its first page, and how many it has.
    pub first: usize,
    /// How many chapters it has.
    pub chapters: usize,
}

/// What is read at once: a chapter of the Scripture, or a whole other writing.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Page {
    /// Its book.
    pub book: usize,
    /// The name of the chapter in its book; empty where there are none.
    pub chapter: String,
    /// What it says.
    pub blocks: Vec<Block>,
}

/// A writing, read.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Writing {
    /// Its word.
    pub word: &'static str,
    /// Its own title.
    pub title: String,
    /// What stands before the first book of the Scripture.
    pub opening: String,
    /// The books of the Scripture.
    pub books: Vec<Book>,
    /// The pages, one after another.
    pub pages: Vec<Page>,
}

impl Writing {
    /// What page `n` is called: "In the Beginning, Chapter 2".
    #[must_use]
    pub fn called(&self, n: usize) -> String {
        let Some(p) = self.pages.get(n) else { return self.title.clone() };
        let Some(b) = self.books.get(p.book) else { return self.title.clone() };
        if p.chapter.is_empty() { b.title.clone() } else { format!("{} {}", b.title, p.chapter) }
    }

    /// How the numbered line `number` of page `n` is cited: "In the Beginning 2:3".
    #[must_use]
    pub fn cite(&self, n: usize, number: &str) -> String {
        match self.pages.get(n).and_then(|p| Some((p, self.books.get(p.book)?))) {
            Some((_, b)) if b.chapters > 0 => format!("{} {}:{number}", b.title, n - b.first + 1),
            Some((_, b)) => format!("{} {number}", b.title),
            None => format!("{} {number}", self.title),
        }
    }
}

/// The writing `word` in `lang`: in Korean where it has been written in it, else in English.
#[must_use]
pub fn read(lang: Lang, word: &str) -> &'static Writing {
    let s = ALL.iter().find(|s| s.word == word).unwrap_or(&ALL[0]);
    let [english, korean] = &s.made;
    match s.texts.1.filter(|_| lang == Lang::Ko) {
        Some(text) => korean.get_or_init(|| writing(s.word, text)),
        None => english.get_or_init(|| writing(s.word, s.texts.0)),
    }
}

/// Whether the writing is in the window's own language.
#[must_use]
pub fn own(lang: Lang, word: &str) -> bool {
    lang == Lang::En || lang == Lang::Ko && ALL.iter().any(|s| s.word == word && s.texts.1.is_some())
}

/// The words of a paragraph in their styles: a single star around words, which would
/// slant them, goes, and one between figures stays.
fn spans(lines: &str) -> Vec<Span> {
    let c: Vec<char> = lines.chars().collect();
    let near = |i: usize, by: isize| i.checked_add_signed(by).and_then(|i| c.get(i)).copied();
    let alone = |i: usize| c.get(i) == Some(&'*') && near(i, -1) != Some('*') && near(i, 1) != Some('*');
    let spaced = |x: Option<char>| x.is_none_or(char::is_whitespace);
    let letter = |x: Option<char>| x.is_some_and(char::is_alphanumeric);
    let opens = |i: usize| !letter(near(i, -1)) && !spaced(near(i, 1));
    let closes = |i: usize| !spaced(near(i, -1)) && !letter(near(i, 1));
    let slants = |i: usize| alone(i) && (opens(i) || closes(i));
    let mut code = false;
    let mut out = String::new();
    for (i, x) in c.iter().enumerate() {
        code ^= *x == '`';
        if code || !slants(i) {
            out.push(*x);
        }
    }
    let mut all = manual::spans(&out);
    for s in &mut all {
        s.link = s.link.take().filter(|l| !l.is_empty()).map(|l| if l.contains("://") || word_of(&l).is_some() { l } else { format!("{REPOSITORY}{l}") });
    }
    all
}

/// The writing whose file a link names (`LAW.md`, `SCRIPTURE.ko.md`).
#[must_use]
pub fn word_of(link: &str) -> Option<&'static str> {
    let file = link.strip_suffix(".md")?;
    let file = file.strip_suffix(".ko").unwrap_or(file);
    ALL.iter().find(|s| s.file == file).map(|s| s.word)
}

/// The number at the start of a line, and its words: "3 And" of the Scripture with
/// `after` a space, "3. And" of a list with ". ".
fn numbered<'a>(line: &'a str, after: &str) -> Option<(&'a str, &'a str)> {
    line.split_once(after).filter(|(n, _)| !n.is_empty() && n.len() <= 3 && n.bytes().all(|b| b.is_ascii_digit()))
}

/// The line that leads to the other language, which the window's switch does.
fn other_language(piece: &str) -> bool {
    piece.starts_with('[') && piece.ends_with(".md)") && piece.matches('[').count() == 1
}

/// The items of a list, a line of its own that goes on in the next joined to it.
fn items(piece: &str) -> Vec<Block> {
    let mut items: Vec<(Option<String>, String)> = Vec::new();
    for l in piece.lines() {
        if let Some(words) = l.strip_prefix("- ") {
            items.push((None, words.to_string()));
        } else if let Some((n, words)) = numbered(l, ". ") {
            items.push((Some(n.to_string()), words.to_string()));
        } else if let Some((_, i)) = items.last_mut() {
            i.push(' ');
            i.push_str(l.trim());
        }
    }
    let one = |(n, words): (Option<String>, String)| match n {
        Some(n) => Block::Numbered(n, spans(&words)),
        None => Block::Item(spans(&words)),
    };
    items.into_iter().map(one).collect()
}

/// The blocks of `text`; a line that starts with a number is a verse in the Scripture.
fn blocks(text: &str, scripture: bool) -> Vec<Block> {
    let mut out: Vec<Block> = Vec::new();
    let mut code: Option<Vec<&str>> = None;
    for piece in text.split("\n\n") {
        let piece = if code.is_some() { piece } else { piece.trim_matches('\n') };
        let first = piece.lines().next().unwrap_or_default();
        if code.is_some() || first.starts_with("```") {
            // A block of code with an empty line in it goes on in the next piece.
            let mut held = code.take().map_or_else(Vec::new, |mut c| {
                c.push("");
                c
            });
            held.extend(piece.lines().filter(|l| !l.starts_with("```")));
            if (piece.matches("```").count() % 2 == 1) == first.starts_with("```") && !piece.trim_end().ends_with("```") {
                code = Some(held);
            } else {
                out.push(Block::Code(held.join("\n")));
            }
        } else if first.starts_with('#') {
            let level = first.chars().take_while(|c| *c == '#').count();
            let words = spans(first.trim_start_matches('#').trim());
            out.push(Block::Heading(level, words.iter().map(|s| s.text.as_str()).collect()));
        } else if first == "---" || piece.is_empty() || other_language(piece) {
        } else if first.starts_with('|') {
            let ruled = |l: &str| l.chars().all(|c| matches!(c, '|' | '-' | ' ' | ':'));
            let cells = |l: &str| l.trim().trim_start_matches('|').trim_end_matches('|').split('|').map(|c| spans(c.trim())).collect();
            out.push(Block::Table(piece.lines().filter(|l| !ruled(l)).map(cells).collect()));
        } else if first.starts_with("- ") || numbered(first, ". ").is_some() {
            out.extend(items(piece));
        } else if first.starts_with('>') {
            out.push(Block::Quote(spans(&piece.lines().map(|l| l.trim_start_matches('>').trim()).collect::<Vec<_>>().join(" "))));
        } else {
            let words = piece.lines().map(str::trim).collect::<Vec<_>>().join(" ");
            out.push(match numbered(&words, " ").filter(|_| scripture) {
                Some((n, w)) => Block::Numbered(n.to_string(), spans(w)),
                None => Block::Text(spans(&words)),
            });
        }
    }
    out
}

/// The writing `word` made of `text`.
fn writing(word: &'static str, text: &str) -> Writing {
    let scripture = word == SCRIPTURE;
    let mut all = blocks(text, scripture);
    let head = all.iter().position(|b| matches!(b, Block::Heading(1, _)));
    let title = head.map(|i| all.remove(i).words()).unwrap_or_default();
    let mut out = Writing { word, title, opening: String::new(), books: Vec::new(), pages: Vec::new() };
    if !scripture {
        out.pages.push(Page { blocks: all, ..Page::default() });
        return out;
    }
    let mut parts: Vec<(String, Vec<Block>)> = vec![(String::new(), Vec::new())];
    for b in all {
        if let Block::Heading(2, t) = b {
            parts.push((t, Vec::new()));
        } else if let Some((_, held)) = parts.last_mut() {
            held.push(b);
        }
    }
    for (title, held) in parts {
        if title.is_empty() {
            out.opening = held.iter().map(Block::words).collect::<Vec<_>>().join(" ");
            continue;
        }
        // The list of the books, which the contents are.
        if held.iter().all(|b| matches!(b, Block::Numbered(..))) {
            continue;
        }
        let (book, first) = (out.books.len(), out.pages.len());
        for b in held {
            if let Block::Heading(_, chapter) = b {
                out.pages.push(Page { book, chapter, blocks: Vec::new() });
            } else {
                if out.pages.len() == first {
                    out.pages.push(Page { book, ..Page::default() });
                }
                if let Some(p) = out.pages.last_mut() {
                    p.blocks.push(b);
                }
            }
        }
        let chapters = out.pages.iter().skip(first).filter(|p| !p.chapter.is_empty()).count();
        out.books.push(Book { title, first, chapters });
    }
    out
}

/// A place a search found.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Hit {
    /// The writing's word, its page, and the block of it; no block: the page itself.
    pub word: &'static str,
    /// The page.
    pub page: usize,
    /// The block of the page.
    pub block: Option<usize>,
    /// The words around what was found: before it, itself, after it. Empty where it is
    /// in the name.
    pub around: [String; 3],
}

/// How much of the text around a find is shown, in letters.
const AROUND: (usize, usize) = (16, 60);

/// The text `it` stands in from `a` to `z`, cut short on both sides between words.
fn around(text: &str, (a, z): (usize, usize)) -> Option<[String; 3]> {
    let (before, it, after) = (text.get(..a)?, text.get(a..z)?, text.get(z..)?);
    let from = before.char_indices().rev().nth(AROUND.0).map_or(0, |(i, _)| i);
    let short = before.get(from..)?;
    let short = if from == 0 { short } else { short.split_once(' ').map_or(short, |(_, s)| s) };
    let end = after.char_indices().nth(AROUND.1).map_or(after.len(), |(i, _)| i);
    let rest = after.get(..end)?;
    let rest = if end == after.len() { rest } else { rest.rsplit_once(' ').map_or(rest, |(s, _)| s) };
    Some([short.to_string(), it.to_string(), rest.to_string()])
}

/// Where `query` is: the writings and books whose name has it, then every verse and
/// paragraph that does, in reading order. `named` is what the window calls a writing.
#[must_use]
pub fn search(lang: Lang, query: &str, named: impl Fn(&str) -> String) -> Vec<Hit> {
    let what = manual::folded(query);
    if what.is_empty() {
        return Vec::new();
    }
    let gaps = query.split_whitespace().count() - 1;
    let find = |whole: Option<usize>| {
        let (mut names, mut texts) = (Vec::new(), Vec::new());
        for s in &ALL {
            let w = read(lang, s.word);
            let at = |page: usize, block, around| Hit { word: s.word, page, block, around };
            if manual::place(&named(s.word), &what, whole).is_some() || manual::place(&w.title, &what, whole).is_some() {
                names.push(at(0, None, Default::default()));
            }
            names.extend(w.books.iter().filter(|b| manual::place(&b.title, &what, whole).is_some()).map(|b| at(b.first, None, Default::default())));
            for (n, p) in w.pages.iter().enumerate() {
                for (i, b) in p.blocks.iter().enumerate() {
                    let text = b.words();
                    if let Some(around) = manual::place(&text, &what, whole).and_then(|at| around(&text, at)) {
                        texts.push(at(n, Some(i), around));
                    }
                }
            }
        }
        names.extend(texts);
        names
    };
    let hits = find(Some(gaps));
    // Only the middle of a word has it: better than nothing.
    if hits.is_empty() { find(None) } else { hits }
}

/// Where a reader left a writing.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Place {
    /// The writing's word.
    pub word: &'static str,
    /// Its page.
    pub page: usize,
    /// The block at the top of the window.
    pub block: usize,
}

/// The file of the home the places are kept in.
const PLACES: &str = "standard-reading";

/// Where the reader of the home `home` left each writing, the last one read first; one
/// that is there no more, since the writing was changed, is left out.
#[must_use]
pub fn places(home: &Path) -> Vec<Place> {
    let said = std::fs::read_to_string(home.join(PLACES)).unwrap_or_default();
    let one = |line: &str| {
        let mut words = line.split_whitespace();
        let word = words.next()?;
        let word = ALL.iter().find(|s| s.word == word)?.word;
        let (page, block): (usize, usize) = (words.next()?.parse().ok()?, words.next()?.parse().ok()?);
        let there = read(Lang::En, word).pages.get(page)?.blocks.len() > block;
        there.then_some(Place { word, page, block })
    };
    said.lines().filter_map(one).collect()
}

/// Keeps `all` in the home `home`. What cannot be written is only not kept.
pub fn keep(home: &Path, all: &[Place]) {
    let next = home.join(format!("{PLACES}.new"));
    let said: String = all.iter().map(|p| format!("{} {} {}\n", p.word, p.page, p.block)).collect();
    if std::fs::write(&next, said).is_ok() {
        let _ = std::fs::rename(&next, home.join(PLACES));
    }
}

#[cfg(test)]
#[allow(clippy::indexing_slicing, clippy::unwrap_used)]
mod tests {
    use super::*;

    fn plain(s: &str) -> String {
        Block::Text(spans(s)).words()
    }

    #[test]
    fn the_scripture_has_its_thirteen_books_in_both_languages() {
        let (en, ko) = (read(Lang::En, SCRIPTURE), read(Lang::Ko, SCRIPTURE));
        for w in [en, ko] {
            assert_eq!(w.books.len(), 14, "the word to the reader and thirteen books");
            assert_eq!((w.books[0].chapters, w.books[0].first), (0, 0));
            assert!(w.books[1..].iter().all(|b| b.chapters > 0), "each opens at its first chapter");
            assert_eq!(w.pages.len(), 1 + w.books.iter().map(|b| b.chapters).sum::<usize>());
            // A song says what it is before its first verse.
            let first = |p: &Page| p.blocks.iter().find(|b| !matches!(b, Block::Text(_))).cloned();
            assert!(w.pages[1..].iter().all(|p| matches!(first(p), Some(Block::Numbered(n, _)) if n == "1")), "and each chapter at its first verse");
            assert!(!w.opening.is_empty() && !w.title.is_empty());
        }
        let shape = |w: &Writing| w.pages.iter().map(|p| (p.book, p.blocks.len())).collect::<Vec<_>>();
        assert_eq!(shape(en), shape(ko), "a place in one is the same place in the other");
        assert_eq!(ko.called(1), "처음 1장");
        assert_eq!(ko.cite(2, "3"), "처음 2:3");
    }

    /// Not a letter of a writing is lost or changed: what is drawn is the file without
    /// its marks.
    #[test]
    fn every_word_is_there_and_no_mark_shows() {
        let bare = |s: &str| s.chars().filter(|c| c.is_alphanumeric()).collect::<String>();
        for s in &ALL {
            for text in [Some(s.texts.0), s.texts.1].into_iter().flatten() {
                let all = blocks(text, s.word == SCRIPTURE);
                let mut said = String::new();
                for b in &all {
                    let words = b.words();
                    if !matches!(b, Block::Code(_)) {
                        assert!(!words.contains(['*', '`', '|']) && !words.contains("]("), "{}: {words}", s.word);
                    }
                    if let Block::Numbered(n, _) = b {
                        said.push_str(n);
                    }
                    said.push_str(&bare(&words));
                }
                let mut want = String::new();
                let mut code = false;
                for l in text.lines().filter(|l| !other_language(l)) {
                    if l.starts_with("```") {
                        code = !code;
                        continue;
                    }
                    let mut rest = l;
                    while let Some((before, link)) = rest.split_once("](").filter(|_| !code) {
                        want.push_str(&bare(before));
                        rest = link.split_once(')').unwrap().1;
                    }
                    want.push_str(&bare(rest));
                }
                assert_eq!(said, want, "{}", s.word);
            }
        }
    }

    #[test]
    fn marks_go_and_words_stay() {
        assert_eq!(plain("hold 6 *under* three, **so** `a*b` and 3 * 3"), "hold 6 under three, so a*b and 3 * 3");
        assert_eq!(plain("*From needmoretruth.*"), "From needmoretruth.");
        assert_eq!(spans("[the law](LAW.md)")[0].link.as_deref(), Some("LAW.md"));
        assert_eq!(spans("[x](DCO)")[0].link.as_deref(), Some("https://github.com/needmoretruth/333/blob/main/DCO"));
        assert_eq!(word_of("SCRIPTURE.ko.md"), Some(SCRIPTURE));
        assert_eq!(blocks("```sh\na\n\nb\n```\n\nc", false), [Block::Code("a\n\nb".into()), Block::Text(spans("c"))]);
        let table = blocks("| a | b | c |\n|---|---|---|\n| 1 | | 3 |", false);
        assert!(matches!(&table[0], Block::Table(r) if r.len() == 2 && r.iter().all(|r| r.len() == 3)));
    }

    #[test]
    fn a_word_is_found_with_its_verse() {
        let hits = search(Lang::Ko, "누마", |_| String::new());
        assert!(hits[0].block.is_none(), "the book called so comes first");
        assert!(hits.iter().any(|h| h.block.is_some() && h.around[1] == "누마"));
        assert!(search(Lang::Ko, "율법", |w| if w == "law" { "율법".into() } else { String::new() })[0].word == "law");
        assert!(search(Lang::En, "zzzz", |_| String::new()).is_empty());
    }

    #[test]
    fn a_place_comes_back() {
        let dir = std::env::temp_dir().join(format!("333-reading-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let all = [Place { word: "law", page: 0, block: 4 }, Place { word: SCRIPTURE, page: 3, block: 2 }];
        keep(&dir, &all);
        assert_eq!(places(&dir), all);
        std::fs::write(dir.join(PLACES), "scripture 999 0\nlaw 0 1\n").unwrap();
        assert_eq!(places(&dir), [Place { word: "law", page: 0, block: 1 }]);
        let _ = std::fs::remove_dir_all(&dir);
    }
}
