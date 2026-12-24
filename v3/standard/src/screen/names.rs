//! The names card: the names this node watches whose hash starts with six 3s or
//! more (spec/stable.md 4.4), most first, each with those 3s before it; and, in
//! expert mode while a release names a switch, how the search for the name the crossing will make
//! stands. The 3s give no power; the card only shows them. No card while no
//! name carries them and nothing is searched. This node's own are on top
//! (`super::me`).

use super::me::threes;
use super::{Cx, section_explained};
use crate::catalog::{say, tr};
use crate::status::Name;
use crate::ui::widgets::{self, card, divider};
use egui::{RichText, Ui};
use n333_wire::MARK_STEP;

/// How many marked names the card lists.
const SHOWN: usize = 10;

/// The step of a name's mark: one for every three 3s.
const fn step(threes: u8) -> u8 {
    threes / MARK_STEP
}

/// A row: the 3s of the name's hash, then the name from its start (`3331…`), as
/// much of it as fits.
fn name_row(ui: &mut Ui, cx: &Cx<'_>, n: &Name) {
    let t = cx.t;
    let tall = widgets::tall(ui, 32.0, t.look.text, crate::ui::fonts::figure());
    widgets::row(
        ui,
        tall,
        |ui| {
            widgets::line(ui, RichText::new(threes(n.threes)).family(crate::ui::fonts::figure()).size(t.look.text).color(t.seal_ink));
            ui.add_space(4.0);
            widgets::line(ui, RichText::new(&n.id).family(egui::FontFamily::Monospace).size(t.look.meta).color(t.dim));
        },
        |ui| widgets::copy(ui, &t, &n.id, (tr(cx.lang, "copy"), tr(cx.lang, "copied"))),
    );
}

/// The names card, under the node's state.
pub(super) fn show(ui: &mut Ui, cx: &Cx<'_>) {
    let Some(s) = cx.snap.status.as_ref() else { return };
    let (lang, t) = (cx.lang, cx.t);
    // The search ahead is the node's own housekeeping: nothing to do about it.
    let ahead = s.ahead.filter(|_| *cx.expert);
    let mut marked: Vec<&Name> = s.names.iter().filter(|n| !n.own && step(n.threes) >= 2).collect();
    marked.sort_by_key(|n| std::cmp::Reverse(n.threes));
    if marked.is_empty() && ahead.is_none() {
        return;
    }
    section_explained(ui, cx, /* i */ "names.title");
    card(ui, &t, |ui| {
        if let Some((want, best, done)) = ahead {
            ui.add_space(8.0);
            let text = if done { say(lang, "names.ahead.ready", &[&threes(best)]) } else { say(lang, "names.ahead.looking", &[&threes(want), &threes(best)]) };
            ui.add(egui::Label::new(RichText::new(text).size(t.look.meta).color(t.dim)).wrap().selectable(false));
            ui.add_space(8.0);
        }
        if !marked.is_empty() {
            if ahead.is_some() {
                divider(ui, &t);
            }
            ui.add_space(12.0);
            widgets::para(ui, &t, tr(lang, "names.about"));
            ui.add_space(6.0);
            for n in marked.into_iter().take(SHOWN) {
                name_row(ui, cx, n);
            }
            ui.add_space(8.0);
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_mark_is_one_step_for_every_three_threes() {
        assert_eq!([3, 5, 6, 8, 9, 12].map(step), [1, 1, 2, 2, 3, 4]);
    }
}
