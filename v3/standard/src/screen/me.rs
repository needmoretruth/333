//! The window's first card: who this node is. Its name's 3s large, then the name,
//! then the affiliation, number and message it shows the others (`super::tag`),
//! and the way to its backup.
//!
//! A name's 3s are the hex digits its hash starts with (spec/stable.md 4.4);
//! its text begins `3331` whatever their count. So the digits themselves are
//! drawn, with the hash going on behind them: a count beside the text read as
//! a mistake, for the text shows three.

use super::Cx;
use crate::catalog::{count, say, tr};
use crate::status::Name;
use crate::ui::fonts;
use crate::ui::widgets::{self, divider, info, para};
use egui::text::{LayoutJob, TextFormat, TextWrapping};
use egui::{FontFamily, FontId, Id, Label, RichText, Ui};
use n333_wire::Identity;
use std::fmt::Write as _;

/// The hash of `n` as hex after its 3s, `letters` of it.
fn rest_of_hash(n: &Name, letters: usize) -> String {
    let hex = Identity::parse(&n.id).map_or_else(String::new, |i| {
        i.0.iter().fold(String::new(), |mut s, b| {
            let _ = write!(s, "{b:02x}");
            s
        })
    });
    hex.chars().skip(usize::from(n.threes)).take(letters).collect()
}

/// The 3s of a name, as many as its hash starts with.
pub(super) fn threes(n: u8) -> String {
    "3".repeat(usize::from(n))
}

/// The 3s of `n` in the ecosystem's orange at `size`, the hash going on faint.
fn hash_line(ui: &mut Ui, cx: &Cx<'_>, n: &Name, size: f32) {
    let t = cx.t;
    let mut job = LayoutJob::default();
    let format = |color| TextFormat { font_id: FontId::new(size, fonts::figure()), color, ..TextFormat::default() };
    job.append(&threes(n.threes), 0.0, format(t.seal_ink));
    job.append(&rest_of_hash(n, 24), 2.0, format(t.edge_strong));
    job.wrap = TextWrapping { max_width: ui.available_width(), max_rows: 1, break_anywhere: true, overflow_character: None };
    ui.add(Label::new(job).selectable(false));
}

fn about_id() -> Id {
    Id::unique("about-my-name")
}

/// The "i" of this node's name.
pub(super) fn ask(ui: &mut Ui, cx: &Cx<'_>) {
    let open = ui.data(|d| d.get_temp::<bool>(about_id())).unwrap_or(false);
    if info(ui, &cx.t, about_id().with("i"), open, tr(cx.lang, "info")).clicked() {
        ui.data_mut(|d| d.insert_temp(about_id(), !open));
    }
}

/// What the "i" of this node's name opens.
pub(super) fn answer(ui: &mut Ui, cx: &Cx<'_>) {
    if ui.data(|d| d.get_temp::<bool>(about_id())).unwrap_or(false) {
        ui.add_space(8.0);
        para(ui, &cx.t, tr(cx.lang, "name.hash"));
    }
}

/// One of this node's names.
fn name(ui: &mut Ui, cx: &Cx<'_>, n: &Name, first: bool) {
    let (lang, t) = (cx.lang, cx.t);
    // Under a title of its own the page has said what this is.
    let first = first && t.look.heads == crate::ui::look::Heads::Card;
    if first {
        let tall = widgets::tall(ui, 30.0, t.look.meta, FontFamily::Proportional);
        widgets::row(
            ui,
            tall,
            |ui| {
                widgets::line(ui, RichText::new(tr(lang, "names.own")).size(t.look.meta).color(t.faint));
                ask(ui, cx);
            },
            |_| (),
        );
    } else {
        ui.add_space(14.0);
    }
    hash_line(ui, cx, n, t.look.figure);
    widgets::row(
        ui,
        t.look.control_sm,
        |ui| {
            widgets::line(ui, RichText::new(&n.id).family(FontFamily::Monospace).size(t.look.meta).color(t.ink));
        },
        |ui| widgets::copy(ui, &t, &n.id, (tr(lang, "copy"), tr(lang, "copied"))),
    );
    if n.threes > n333_wire::MARK_STEP {
        ui.add_space(4.0);
        let tries = count(16_u64.saturating_pow(u32::from(n.threes)));
        widgets::note(ui, RichText::new(say(lang, "name.rare", &[&tries])).size(t.look.meta).color(t.dim));
    }
    if first {
        answer(ui, cx);
    }
}

/// The card, over the node's state.
pub(super) fn show(ui: &mut Ui, cx: &mut Cx<'_>) {
    let t = cx.t;
    let own: Vec<Name> = cx.snap.status.iter().flat_map(|s| s.names.iter().filter(|n| n.own).cloned()).collect();
    ui.add_space(f32::from(t.look.card_x));
    widgets::card(ui, &t, |ui| {
        if !own.is_empty() {
            ui.add_space(10.0);
            for (i, n) in own.iter().enumerate() {
                name(ui, cx, n, i == 0);
            }
            ui.add_space(14.0);
            divider(ui, &t);
        }
        if cx.has("tags") {
            super::tag::rows(ui, cx);
        }
        super::backup::door(ui, cx);
        super::away::rows(ui, cx);
    });
    super::plugins::name_trouble(ui, cx);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_digits_shown_are_the_hash_itself() {
        let id = "3331xvulpnmqgfu0zy9hkqwqauf9vt08fzks64939j8lvudcjlr9qdws79uh5k";
        let threes_of = Identity::parse(id).map_or(0, |i| i.threes());
        let n = Name { id: id.into(), threes: threes_of, own: true, ..Name::default() };
        assert!(threes_of >= 3);
        let rest = rest_of_hash(&n, 24);
        assert_eq!(rest.len(), 24);
        assert!(!rest.starts_with('3'), "every 3 is drawn as one of the name's: {rest}");
        assert_eq!(threes(6), "333333");
    }
}
