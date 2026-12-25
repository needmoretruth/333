//! Tags: the affiliation and message this node's identities say
//! (spec/stable.md 11), picked from the built-in lists and set without a
//! restart, and what the node's sample says, each ranked under its own
//! heading. The first is part of the top card (`super::me`), the second a card of
//! its own. Empty by default. The window has no word for a tag: it is what a
//! believer says of itself, and both parts have names of their own.

use super::{Cx, explained};
use crate::catalog::{Lang, count, say, tr};
use crate::link::Order;
use crate::status::Rank;
use crate::ui::tokens::Tokens;
use crate::ui::widgets::{self, button, card, choice, divider, field, picker, section};
use egui::{FontFamily, Id, RichText, ScrollArea, Ui};
use n333_tags::{List, affiliation_code, affiliation_name, parse_affiliation, parse_word, places, word_code, word_name, words};
use std::collections::HashMap;
use std::sync::OnceLock;

/// How many entries of each ranking the card shows; `333-nano status` and the
/// API `tags` request list them all.
const SHOWN: usize = 3;

/// The two lists, read once.
fn lists() -> &'static (List, List) {
    static LISTS: OnceLock<(List, List)> = OnceLock::new();
    LISTS.get_or_init(|| (places(), words()))
}

/// The two lists as `lang` says them. Those of the network name each entry in English and
/// Korean; of the other languages the names are in `words/names`, in the place of the
/// English ones, which a search still finds.
fn said(lang: Lang) -> &'static (List, List) {
    static SAID: [OnceLock<(List, List)>; 8] = [const { OnceLock::new() }; 8];
    let (at, names) = match lang {
        Lang::En | Lang::Ko | Lang::Added(_) => return lists(),
        Lang::De => (0, include_str!("../../words/names/de.txt")),
        Lang::Es => (1, include_str!("../../words/names/es.txt")),
        Lang::Eo => (2, include_str!("../../words/names/eo.txt")),
        Lang::Fr => (3, include_str!("../../words/names/fr.txt")),
        Lang::Ru => (4, include_str!("../../words/names/ru.txt")),
        Lang::Ja => (5, include_str!("../../words/names/ja.txt")),
        Lang::Hans => (6, include_str!("../../words/names/zh-Hans.txt")),
        Lang::Hant => (7, include_str!("../../words/names/zh-Hant.txt")),
    };
    let read = || {
        let names: HashMap<&str, &str> = names.lines().filter_map(|l| l.split_once(" = ")).collect();
        let (mut places, mut words) = lists().clone();
        for e in &mut places.entries {
            (e.ko, e.en) = (e.en, names.get(e.code).copied().unwrap_or(e.en));
        }
        for e in &mut words.entries {
            (e.ko, e.en) = (e.en, names.get(format!("word.{}", e.code).as_str()).copied().unwrap_or(e.en));
        }
        (places, words)
    };
    SAID.get(at).map_or_else(lists, |s| s.get_or_init(read))
}

/// What the message `code` is called; the code itself where the list lacks it.
pub(super) fn message(lang: Lang, code: &str) -> String {
    let w = &lists().1;
    parse_word(code, w).ok().map_or_else(|| code.to_string(), |id| word_name(id, w, lang_of(lang)))
}

/// Which list is open under its row.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Open {
    Place,
    Word,
}

/// What the card holds while edited: the place and word picked (ids, 0 for
/// none), the number as typed, the list open and its search, and the saved
/// codes they were filled from.
#[derive(Clone, Default)]
struct Typed {
    place: u32,
    number: String,
    word: u32,
    open: Option<Open>,
    search: String,
    from: (String, String),
}

impl Typed {
    /// Filled from the saved codes.
    fn of(saved: (String, String)) -> Self {
        let (p, w) = lists();
        let (place, number) = parse_affiliation(&saved.0, p).unwrap_or((0, None));
        let word = parse_word(&saved.1, w).unwrap_or(0);
        Self { place, number: number.map(|n| n.to_string()).unwrap_or_default(), word, open: None, search: String::new(), from: saved }
    }

    /// The number typed, `Some(None)` when empty, `None` when it does not read.
    fn number(&self) -> Option<Option<u32>> {
        if self.number.trim().is_empty() {
            return Some(None);
        }
        match parse_affiliation(&self.number, &List::default()) {
            Ok((0, n @ Some(_))) => Some(n),
            _ => None,
        }
    }
}

fn lang_of(lang: Lang) -> n333_tags::Lang {
    if lang == Lang::Ko { n333_tags::Lang::Ko } else { n333_tags::Lang::En }
}

/// A list entry's name in `lang`, or "none" for 0.
fn name_of(id: u32, list: &List, lang: Lang) -> String {
    match list.get(id) {
        Some(e) => (if lang == Lang::Ko { e.ko } else { e.en }).to_string(),
        None if id == 0 => tr(lang, "tag.none").to_string(),
        None => format!("#{id}"),
    }
}

/// The entries whose code or a name holds `search` (any case): those it
/// names exactly first, then those that start with it, then the rest, each in
/// list order. All of them for an empty search.
fn matches<'a>(list: &'a List, search: &str) -> Vec<&'a n333_tags::Entry> {
    let s = search.trim().to_lowercase();
    let rank = |e: &n333_tags::Entry| {
        let names = [e.code, e.en, e.ko].map(str::to_lowercase);
        if names.contains(&s) {
            Some(0)
        } else if names.iter().any(|n| n.starts_with(&s)) {
            Some(1)
        } else {
            names.iter().any(|n| n.contains(&s)).then_some(2)
        }
    };
    let mut hits: Vec<(u8, &n333_tags::Entry)> = list.entries.iter().filter_map(|e| rank(e).map(|r| (r, e))).collect();
    hits.sort_by_key(|(r, e)| (*r, e.id));
    hits.into_iter().map(|(_, e)| e).collect()
}

/// The open list: a search field, "none", and the entries [`matches`] finds.
/// Returns the id picked.
fn list_panel(ui: &mut Ui, cx: &Cx<'_>, typed: &mut Typed, list: &List, picked: u32) -> Option<u32> {
    let (lang, t) = (cx.lang, cx.t);
    ui.add_space(4.0);
    let r = field(ui, &t, &mut typed.search, tr(lang, "tag.search"), ui.available_width(), 1);
    if !r.has_focus() && typed.search.is_empty() {
        r.request_focus();
    }
    let empty = typed.search.trim().is_empty();
    let hits = matches(list, &typed.search);
    let mut out = None;
    ui.add_space(4.0);
    ScrollArea::vertical().min_scrolled_height(220.0).max_height(220.0).id_salt(("tags-list", list.entries.len())).show(ui, |ui| {
        if empty && choice(ui, &t, tr(lang, "tag.none"), "", picked == 0).clicked() {
            out = Some(0);
        }
        for e in hits {
            let name = if lang == Lang::Ko { e.ko } else { e.en };
            if choice(ui, &t, name, e.code, picked == e.id).clicked() {
                out = Some(e.id);
            }
        }
    });
    ui.add_space(8.0);
    out
}

/// How wide both pickers are: what the longer row, the affiliation's, leaves
/// beside its whole label.
fn picker_width(ui: &Ui, t: &Tokens, lang: Lang) -> f32 {
    let font = egui::FontId::proportional(t.look.text);
    let label = ui.painter().layout_no_wrap(tr(lang, "tag.affiliation").to_string(), font, egui::Color32::WHITE).size().x;
    (ui.available_width() - label - 24.0).clamp(96.0, 200.0)
}

/// The width of the number's field.
const NUMBER: f32 = 120.0;

/// The number a group within the place goes by, under the open list of places,
/// with how the two read together.
fn group(ui: &mut Ui, cx: &Cx<'_>, typed: &mut Typed) {
    let (lang, t) = (cx.lang, cx.t);
    // With no place picked, one everyone knows shows how it reads.
    let place = if typed.place == 0 { SHOWN_PLACE } else { typed.place };
    let example = affiliation_name(place, Some(3), &said(lang).0, lang_of(lang));
    let about = say(lang, "tag.number.about", &[&example]);
    explained(ui, cx, /* i */ "tag.number", tr(lang, "tag.number"), &about, |ui| field(ui, &t, &mut typed.number, tr(lang, "tag.number.hint"), NUMBER, 1));
}

/// The place the example of a group shows while none is picked: the Earth.
const SHOWN_PLACE: u32 = 254;

/// The picker row of `which`; its list opens under it, the place's with the
/// number of a group.
fn pick_row(ui: &mut Ui, cx: &Cx<'_>, typed: &mut Typed, which: Open) {
    let (lang, t) = (cx.lang, cx.t);
    let (p, w) = said(lang);
    let (key, about, list, id) = match which {
        Open::Place => ("tag.affiliation", "tag.affiliation.about", p, typed.place),
        Open::Word => ("tag.message", "tag.message.about", w, typed.word),
    };
    let open = typed.open == Some(which);
    let number = typed.number().flatten().filter(|_| which == Open::Place);
    let shown = match (id, number) {
        (0, None) => tr(lang, "tag.pick").to_string(),
        (0, Some(n)) => n.to_string(),
        (_, Some(n)) if list.get(id).is_some() => affiliation_name(id, Some(n), list, lang_of(lang)),
        _ => name_of(id, list, lang),
    };
    let width = picker_width(ui, &cx.t, lang);
    if explained(ui, cx, key, tr(lang, key), tr(lang, about), |ui| picker(ui, &t, &shown, width, open).clicked()) {
        typed.open = if open { None } else { Some(which) };
        typed.search.clear();
    }
    if typed.open != Some(which) {
        return;
    }
    let picked = list_panel(ui, cx, typed, list, id);
    match (which, picked) {
        // The list of places stays: a number can go with the one picked.
        (Open::Place, Some(picked)) => typed.place = picked,
        (Open::Word, Some(picked)) => (typed.word, typed.open) = (picked, None),
        _ => {}
    }
    if which == Open::Place {
        group(ui, cx, typed);
        if typed.number().is_none() {
            widgets::note(ui, RichText::new(tr(lang, "tag.bad_number")).size(t.look.meta).color(t.bad));
            ui.add_space(8.0);
        }
    }
}

/// One row of a ranking: the name at the left, how many believers show it at the
/// right, in `expert` mode with the sample's own figures.
fn rank_row(ui: &mut Ui, lang: Lang, t: &Tokens, r: &Rank, expert: bool) {
    let ((p, w), (places, words)) = (lists(), said(lang));
    let name = match r.kind.as_str() {
        "message" => parse_word(&r.code, w).map(|id| word_name(id, words, lang_of(lang))),
        _ => parse_affiliation(&r.code, p).map(|(place, n)| affiliation_name(place, n, places, lang_of(lang))),
    }
    .unwrap_or_else(|_| r.code.clone());
    let figures = if expert { say(lang, "tag.figures", &[&count(lang, r.count), &r.share, &count(lang, r.weight)]) } else { count(lang, r.weight) };
    let tall = widgets::tall(ui, 30.0, t.look.text, FontFamily::Proportional);
    widgets::row(
        ui,
        tall,
        |ui| {
            widgets::line(ui, RichText::new(name).size(t.look.text));
        },
        |ui| {
            ui.add(egui::Label::new(RichText::new(figures).size(t.look.meta).color(t.dim)).selectable(false));
        },
    );
}

/// What others say: the affiliations and the messages most believers of the
/// sample show, with how many do; in expert mode also how many it holds. No card
/// before one of them says something, which leaves nothing to show.
pub(super) fn sample(ui: &mut Ui, cx: &Cx<'_>) {
    let (lang, t) = (cx.lang, cx.t);
    let Some(s) = cx.snap.status.as_ref().filter(|_| cx.has("tags")) else { return };
    let (counted, tagged) = s.tags;
    if counted == 0 || (tagged == 0 && !*cx.expert) {
        return;
    }
    section(ui, &t, tr(lang, "section.tags"));
    card(ui, &t, |ui| ranks(ui, cx, s));
}

/// What the sample's card holds.
fn ranks(ui: &mut Ui, cx: &Cx<'_>, s: &crate::status::Status) {
    let (lang, t) = (cx.lang, cx.t);
    let (counted, tagged) = s.tags;
    ui.add_space(10.0);
    if *cx.expert {
        let head = if tagged == 0 { tr(lang, "tag.none_yet").to_string() } else { say(lang, "tag.sample", &[&count(lang, counted), &count(lang, tagged)]) };
        widgets::para(ui, &t, &head);
        ui.add_space(6.0);
    }
    for (kind, key) in [("affiliation", "tag.ranks"), ("message", "tag.message")] {
        let rows: Vec<&Rank> = s.ranks.iter().filter(|r| r.kind == kind && r.code != "none").take(SHOWN).collect();
        if rows.is_empty() {
            continue;
        }
        ui.add_space(2.0);
        // The figures of expert mode are said in the sentence above.
        let small = |key: &str| RichText::new(tr(lang, key)).size(t.look.meta).color(t.dim);
        let left = |ui: &mut Ui| drop(widgets::line(ui, small(key)));
        let tall = widgets::tall(ui, 20.0, t.look.meta, FontFamily::Proportional);
        widgets::row(ui, tall, left, |ui| {
            if !*cx.expert {
                widgets::line(ui, small("tag.believers"));
            }
        });
        for r in rows {
            rank_row(ui, lang, &t, r, *cx.expert);
        }
        ui.add_space(6.0);
    }
    ui.add_space(4.0);
}

/// The rows that set this node's own tags.
pub(super) fn rows(ui: &mut Ui, cx: &mut Cx<'_>) {
    let (lang, t) = (cx.lang, cx.t);
    let id = Id::unique("tags.typed");
    let saved = (cx.snap.settings.affiliation.clone(), cx.snap.settings.message.clone());
    let mut typed: Typed = ui.data(|d| d.get_temp(id)).unwrap_or_default();
    if typed.from != saved {
        typed = Typed::of(saved.clone());
    }
    ui.scope(|ui| {
        pick_row(ui, cx, &mut typed, Open::Place);
        let number = typed.number();
        divider(ui, &t);
        pick_row(ui, cx, &mut typed, Open::Word);
        let (p, w) = lists();
        if let Some(number) = number {
            let codes = (affiliation_code(typed.place, number, p), word_code(typed.word, w));
            if codes != saved {
                let mut save = false;
                widgets::row(
                    ui,
                    52.0,
                    |ui| {
                        widgets::note(ui, RichText::new(tr(lang, "tag.save.note")).size(t.look.meta).color(t.dim));
                    },
                    |ui| save = button(ui, &t, tr(lang, "tag.save"), true, true).clicked(),
                );
                if save {
                    typed.open = None;
                    cx.orders.push(Order::Tag(codes.0, codes.1));
                }
            }
        }
    });
    ui.data_mut(|d| d.insert_temp(id, typed));
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::catalog::still;

    #[test]
    fn a_search_finds_what_it_names_first() {
        let (p, w) = lists();
        let codes = |list: &List, s: &str| matches(list, s).iter().map(|e| e.code).collect::<Vec<_>>();
        assert_eq!(codes(p, "").len(), p.entries.len());
        assert_eq!(codes(p, "moon").first(), Some(&"MOON"));
        assert_eq!(codes(p, "달").first(), Some(&"MOON"));
        assert_eq!(codes(p, " 중국 ").first(), Some(&"CN"));
        assert_eq!(codes(p, "kr").first(), Some(&"KR"));
        let mo = codes(p, "mo");
        let at = |c: &str| mo.iter().position(|x| *x == c);
        assert!(at("MOON").is_some() && at("KM") > at("MC"), "{mo:?}");
        assert_eq!(codes(w, "진실"), ["TRUTH"]);
        assert!(codes(p, "atlantis").is_empty());
        assert_eq!(codes(&said(Lang::De).0, "deutschland").first(), Some(&"DE"));
        assert_eq!(codes(&said(Lang::Ja).0, "germany").first(), Some(&"DE"));
    }

    /// Every place and word has a name in every language; one a language has not named yet
    /// is told, and is in English until then.
    #[test]
    fn every_entry_has_a_name_in_every_language() {
        for lang in Lang::ALL {
            let (p, w) = said(lang);
            if !lang.spaced() {
                let left = p.entries.iter().chain(&w.entries).filter(|e| e.code.chars().count() > 1 && e.en.is_ascii());
                still(lang, "places and messages", &left.map(|e| e.en).collect::<Vec<_>>());
            }
            for e in p.entries.iter().chain(&w.entries).filter(|e| e.code.chars().count() > 1) {
                let name = if lang == Lang::Ko { e.ko } else { e.en };
                assert!(!name.is_empty(), "{} in {}: {name}", e.code, lang.code());
                assert_ne!(name, e.code.to_string(), "{} in {}", e.code, lang.code());
            }
        }
    }
}
