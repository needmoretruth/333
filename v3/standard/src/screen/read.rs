//! The writings of 333 in the window: the Scripture by its books, then what the
//! repository's front page links to. The share module holds the texts
//! (`333-nano share --lines read NAME [ko]`), in Markdown.

use super::Cx;
use super::pages::to_top;
use super::share::job;
use crate::catalog::{Lang, tr};
use crate::ui::fonts::strong;
use crate::ui::tokens::Tokens;
use crate::ui::widgets::{card, divider, edge_button, para, section};
use egui::text::{LayoutJob, TextFormat};
use egui::{Align, FontFamily, FontId, Id, Label, RichText, Sense, Ui, pos2, vec2};
use std::sync::Arc;

/// The writings beside the Scripture: the module's word, the title's key, and
/// whether there is a Korean text.
const OTHERS: [(&str, &str, bool); 7] = [
    ("absolute", "read.absolute", true),
    ("readme", "read.readme", true),
    ("law", "read.law", false),
    ("recommendations", "read.recommendations", false),
    ("covenant", "read.covenant", false),
    ("vision", "read.vision", false),
    ("letter", "read.letter", false),
];

/// The size of a writing's text and the height of its lines.
const BODY: f32 = 17.0;
const LEADING: f32 = 29.0;

/// A piece of a writing.
#[derive(Clone, Debug, PartialEq, Eq)]
enum Block {
    Heading(usize, String),
    Text(String),
    /// A verse of the Scripture: its number and words.
    Verse(String, String),
    Item(String),
    Quote(String),
    Code(String),
    Rule,
}

/// A part of a writing under one second-level heading; the first may have none.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
struct Part {
    title: String,
    blocks: Vec<Block>,
}

/// Which writing is open: the module's word and the part (the Scripture opens
/// one book at a time).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
struct Open {
    word: &'static str,
    part: Option<usize>,
}

fn open_id() -> Id {
    Id::unique("read-open")
}

/// Closes the open writing; `false` when the list shows already.
pub(super) fn close(ui: &Ui) -> bool {
    let was = ui.data_mut(|d| d.remove_temp::<Open>(open_id())).is_some();
    if was {
        to_top(ui);
    }
    was
}

/// Markdown's marks inside a line taken out: a link keeps its words.
fn plain(s: &str) -> String {
    let mut out = String::new();
    let mut rest = s;
    while let Some(i) = rest.find('[') {
        let (before, from) = rest.split_at(i);
        let link =
            from.find("](").and_then(|m| from.get(m + 2..)?.find(')').map(|e| (from.get(1..m).unwrap_or_default(), from.get(m + 3 + e..).unwrap_or_default())));
        out.push_str(before);
        match link {
            Some((words, after)) => {
                out.push_str(words);
                rest = after;
            }
            None => {
                out.push('[');
                rest = from.get(1..).unwrap_or_default();
            }
        }
    }
    out.push_str(rest);
    out.replace("**", "").replace('`', "")
}

/// The number at the start of a verse, and its words.
fn verse(s: &str) -> Option<(String, String)> {
    let (n, words) = s.split_once(' ')?;
    (n.len() <= 3 && !n.is_empty() && n.bytes().all(|b| b.is_ascii_digit())).then(|| (n.to_string(), words.to_string()))
}

/// The parts of a writing in Markdown, as far as 333's writings use it.
fn parts(text: &str, scripture: bool) -> Vec<Part> {
    let mut out = vec![Part::default()];
    let mut code = false;
    let mut put = |b: Block| {
        if let Block::Heading(2, title) = &b {
            out.push(Part { title: title.clone(), blocks: Vec::new() });
        } else if let Some(p) = out.last_mut() {
            p.blocks.push(b);
        }
    };
    for piece in text.split("\n\n") {
        let piece = piece.trim_matches('\n');
        let first = piece.lines().next().unwrap_or_default();
        if code || first.starts_with("```") {
            // A block of code with an empty line in it goes on in the next piece.
            let marks = piece.matches("```").count();
            put(Block::Code(piece.lines().filter(|l| !l.starts_with("```")).collect::<Vec<_>>().join("\n")));
            code ^= marks % 2 == 1;
        } else if let Some(h) = first.strip_prefix('#') {
            let level = 1 + h.chars().take_while(|c| *c == '#').count();
            put(Block::Heading(level, plain(h.trim_start_matches('#').trim())));
        } else if first == "---" {
            put(Block::Rule);
        } else if first.starts_with("- ") || verse_list(first) {
            let mut items: Vec<String> = Vec::new();
            for l in piece.lines() {
                if l.starts_with("- ") || verse_list(l) {
                    items.push(l.trim_start_matches("- ").to_string());
                } else if let Some(i) = items.last_mut() {
                    i.push(' ');
                    i.push_str(l.trim());
                }
            }
            items.iter().for_each(|i| put(Block::Item(plain(i))));
        } else if first.starts_with('>') {
            put(Block::Quote(plain(&piece.lines().map(|l| l.trim_start_matches('>').trim()).collect::<Vec<_>>().join(" "))));
        } else if !piece.is_empty() && !language_link(piece) {
            let words = plain(&piece.lines().map(str::trim).collect::<Vec<_>>().join(" "));
            match verse(&words).filter(|_| scripture) {
                Some((n, w)) => put(Block::Verse(n, w)),
                None => put(Block::Text(words)),
            }
        }
    }
    out.retain(|p| !p.title.is_empty() || !p.blocks.is_empty());
    out
}

/// A numbered list's line (`1. `).
fn verse_list(l: &str) -> bool {
    l.split_once(". ").is_some_and(|(n, _)| !n.is_empty() && n.len() <= 3 && n.bytes().all(|b| b.is_ascii_digit()))
}

/// The line that leads to the other language, which the window's switch does.
fn language_link(piece: &str) -> bool {
    piece.starts_with('[') && piece.ends_with(".md)") && piece.matches('[').count() == 1
}

/// The Scripture's parts a reader opens: without the contents, which the list is.
fn books(all: &[Part]) -> Vec<Part> {
    all.iter().filter(|p| !p.title.is_empty() && !p.blocks.iter().all(|b| matches!(b, Block::Item(_) | Block::Rule))).cloned().collect()
}

/// The writing `word` in `lang`, once the module has said it.
fn text(ui: &Ui, cx: &mut Cx<'_>, word: &'static str) -> Option<Arc<Vec<Part>>> {
    let ko = cx.lang == Lang::Ko && (word == "scripture" || OTHERS.iter().any(|(w, _, ko)| *w == word && *ko));
    let kind = format!("share.read.{word}{}", if ko { ".ko" } else { "" });
    let id = Id::unique(("read-text", &kind));
    if let Some(p) = ui.data(|d| d.get_temp::<Arc<Vec<Part>>>(id)) {
        return Some(p);
    }
    match cx.snap.jobs.iter().find(|j| j.kind == kind) {
        Some(j) if !j.running && j.ok => {
            let p = Arc::new(parts(&j.said, word == "scripture"));
            ui.data_mut(|d| d.insert_temp(id, Arc::clone(&p)));
            Some(p)
        }
        Some(_) => None,
        None => {
            let words = ["read", word, "ko"];
            cx.orders.push(job(&kind, if ko { &words } else { &words[..2] }));
            ui.ctx().request_repaint_after(std::time::Duration::from_millis(50));
            None
        }
    }
}

/// A line of the list that opens a writing.
fn entry(ui: &mut Ui, t: &Tokens, name: &str, second: &str) -> bool {
    let (rect, r) = ui.allocate_exact_size(vec2(ui.available_width(), t.look.row), Sense::click());
    let p = ui.painter();
    let ink = if r.hovered() || r.has_focus() { t.seal_ink } else { t.ink };
    let g = p.layout_no_wrap(name.into(), FontId::new(t.look.text, FontFamily::Proportional), ink);
    p.galley(pos2(rect.left(), rect.center().y - g.size().y / 2.0), g, ink);
    let g = p.layout_no_wrap(second.into(), FontId::new(t.look.meta, FontFamily::Proportional), t.dim);
    p.galley(pos2(rect.right() - g.size().x, rect.center().y - g.size().y / 2.0), g, t.dim);
    r.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, name));
    r.on_hover_cursor(egui::CursorIcon::PointingHand).clicked()
}

fn title(ui: &mut Ui, t: &Tokens, text: &str) {
    ui.add(Label::new(RichText::new(text).family(strong()).size(t.look.hero).color(t.ink)).wrap());
}

/// Whether a writing is in the window's own language: each is in English, some (`ko`) in
/// Korean too.
fn own(lang: Lang, ko: bool) -> bool {
    lang == Lang::En || lang == Lang::Ko && ko
}

/// The page: the list, or the writing opened from it.
pub(super) fn show(ui: &mut Ui, cx: &mut Cx<'_>) {
    let (lang, t) = (cx.lang, cx.t);
    let open: Option<Open> = ui.data(|d| d.get_temp(open_id()));
    if let Some(o) = open {
        let Some(all) = text(ui, cx, o.word) else { return };
        match o.part {
            Some(n) => book(ui, &t, lang, &books(&all), n),
            None => {
                title(ui, &t, OTHERS.iter().find(|(w, ..)| *w == o.word).map_or("", |(_, key, _)| tr(lang, key)));
                ui.add_space(16.0);
                for p in all.iter() {
                    part(ui, &t, p, true);
                }
            }
        }
        return;
    }
    if let Some(o) = list(ui, cx) {
        ui.data_mut(|d| d.insert_temp(open_id(), o));
        to_top(ui);
    }
}

/// The books of the Scripture and the other writings, and the one pressed.
fn list(ui: &mut Ui, cx: &mut Cx<'_>) -> Option<Open> {
    let (lang, t) = (cx.lang, cx.t);
    let mut pick = None;
    title(ui, &t, tr(lang, "read.scripture"));
    ui.add_space(8.0);
    para(ui, &t, tr(lang, "read.by"));
    if !own(lang, true) {
        para(ui, &t, tr(lang, "read.english"));
    }
    ui.add_space(20.0);
    if let Some(all) = text(ui, cx, "scripture") {
        card(ui, &t, |ui| {
            for (i, b) in books(&all).iter().enumerate() {
                if i > 0 {
                    divider(ui, &t);
                }
                if entry(ui, &t, &b.title, "") {
                    pick = Some(Open { word: "scripture", part: Some(i) });
                }
            }
        });
    }
    section(ui, &t, tr(lang, "read.others"));
    card(ui, &t, |ui| {
        for (i, (word, key, ko)) in OTHERS.iter().enumerate() {
            if i > 0 {
                divider(ui, &t);
            }
            let second = if own(lang, *ko) { "" } else { tr(lang, "read.english") };
            if entry(ui, &t, tr(lang, key), second) {
                pick = Some(Open { word, part: None });
            }
        }
    });
    pick
}

/// One book of the Scripture, and the ways to the ones beside it.
fn book(ui: &mut Ui, t: &Tokens, lang: Lang, books: &[Part], n: usize) {
    let Some(b) = books.get(n) else { return };
    title(ui, t, &b.title);
    ui.add_space(12.0);
    part(ui, t, b, false);
    ui.add_space(12.0);
    divider(ui, t);
    ui.add_space(12.0);
    let mut to = None;
    ui.horizontal(|ui| {
        for (i, key) in [(n.checked_sub(1), "read.before"), (Some(n + 1), "read.next")] {
            if let Some((i, b)) = i.and_then(|i| Some((i, books.get(i)?)))
                && edge_button(ui, t, &crate::catalog::say(lang, key, &[&b.title])).clicked()
            {
                to = Some(i);
            }
        }
    });
    if to.is_some() {
        ui.data_mut(|d| d.insert_temp(open_id(), Open { word: "scripture", part: to }));
        to_top(ui);
    }
}

/// The blocks of a part, under its title when `titled`.
fn part(ui: &mut Ui, t: &Tokens, p: &Part, titled: bool) {
    // A line stays short enough to read in a wide window.
    ui.set_max_width(ui.available_width().min(680.0));
    let body = |s: &str, size: f32| RichText::new(s).size(size).line_height(Some(LEADING)).color(t.ink);
    if titled && !p.title.is_empty() {
        ui.add_space(20.0);
        ui.add(Label::new(RichText::new(&p.title).family(strong()).size(t.look.section + 2.0).color(t.ink)).wrap());
        ui.add_space(10.0);
    }
    for b in &p.blocks {
        match b {
            // The page's own title says it already.
            Block::Heading(1, _) | Block::Rule => continue,
            Block::Heading(_, s) => {
                ui.add_space(14.0);
                ui.add(Label::new(RichText::new(s).size(t.look.text).color(t.faint)).wrap());
            }
            Block::Text(s) => drop(ui.add(Label::new(body(s, BODY)).wrap())),
            Block::Verse(n, s) => {
                let mut job = LayoutJob::default();
                let form = |size: f32, color, valign| TextFormat {
                    font_id: FontId::proportional(size),
                    color,
                    line_height: Some(LEADING),
                    valign,
                    ..TextFormat::default()
                };
                job.append(n, 0.0, form(11.5, t.seal_ink, Align::TOP));
                job.append(s, 7.0, form(BODY, t.ink, Align::BOTTOM));
                ui.add(Label::new(job).wrap());
            }
            Block::Item(s) => {
                ui.horizontal_top(|ui| {
                    let (r, _) = ui.allocate_exact_size(vec2(14.0, LEADING), Sense::hover());
                    t.look.dot(ui.painter(), pos2(r.left() + 4.0, r.center().y), 2.0, t.faint);
                    ui.vertical(|ui| ui.add(Label::new(body(s, BODY)).wrap()));
                });
            }
            Block::Quote(s) => drop(ui.add(Label::new(body(s, BODY).color(t.dim)).wrap())),
            Block::Code(s) => {
                crate::ui::widgets::boxed(ui, t, t.look.knob, [t.raised, egui::Color32::TRANSPARENT], egui::Margin::same(11), false, |ui| {
                    ui.set_width(ui.available_width());
                    ui.add(Label::new(RichText::new(s).monospace().size(t.look.meta).color(t.ink)).wrap());
                });
            }
        }
        ui.add_space(10.0);
    }
}

#[cfg(test)]
#[allow(clippy::indexing_slicing)]
mod tests {
    use super::*;

    #[test]
    fn a_book_is_its_chapters_and_verses() {
        let text = "[한국어](SCRIPTURE.ko.md)\n\n# The Scripture\n\nIn the name\n\n## To the Reader\n\nI am one\n\n## The Books\n\n1. One (two)\n2. Two\n\n---\n\n## One\n\n### Chapter 1\n\n1 In the beginning\nwas three.\n\n2 And more\n";
        let all = parts(text, true);
        assert_eq!(all[0].blocks, [Block::Heading(1, "The Scripture".into()), Block::Text("In the name".into())]);
        let b = books(&all);
        assert_eq!(b.iter().map(|p| p.title.as_str()).collect::<Vec<_>>(), ["To the Reader", "One"]);
        assert_eq!(b[1].blocks[1], Block::Verse("1".into(), "In the beginning was three.".into()));
    }

    #[test]
    fn the_carried_scripture_has_its_thirteen_books_in_both_languages() {
        for text in [include_str!("../../../../SCRIPTURE.md"), include_str!("../../../../SCRIPTURE.ko.md")] {
            let b = books(&parts(text, true));
            assert_eq!(b.len(), 14, "the word to the reader and thirteen books");
            assert!(b.iter().skip(1).all(|p| p.blocks.iter().any(|b| matches!(b, Block::Verse(..)))));
        }
    }

    #[test]
    fn marks_go_and_words_stay() {
        assert_eq!(plain("**333 Standard**: [here](https://x/y) and `run` [a"), "333 Standard: here and run [a");
        let p = parts("- one\n  more\n- two\n\n```sh\na\n\nb\n```\n\n333 is a word\n", false);
        let want =
            [Block::Item("one more".into()), Block::Item("two".into()), Block::Code("a".into()), Block::Code("b".into()), Block::Text("333 is a word".into())];
        assert_eq!(p[0].blocks, want);
    }
}
