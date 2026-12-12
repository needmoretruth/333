//! The names card: the marks names carry (spec/stable.md 4.4). A name whose
//! hash starts with six 3s or more shows its step beside it: this node's own,
//! then the names it watches that carry one, most 3s first; and, while a
//! release names a switch, how the search for the name the crossing will make
//! stands. A mark gives no power; the card only shows it. No card while no
//! name carries one and nothing is searched.

use super::Cx;
use crate::catalog::{say, tr};
use crate::status::Name;
use crate::ui::fonts::strong;
use crate::ui::tokens;
use crate::ui::widgets::{self, card, divider, section};
use egui::{RichText, Ui};
use n333_wire::MARK_STEP;

/// How many marked names the card lists.
const SHOWN: usize = 10;

/// The step of a name's mark: one for every three 3s.
const fn step(threes: u8) -> u8 {
    threes / MARK_STEP
}

/// A name cut to what the window shows of it.
fn short(id: &str) -> String {
    let cut: String = id.chars().take(20).collect();
    if cut.len() < id.len() { cut + "…" } else { cut }
}

/// A row: the name at the left, its mark (if it carries one) at the right.
fn name_row(ui: &mut Ui, cx: &Cx<'_>, n: &Name) {
    let t = cx.t;
    let mark = (step(n.threes) >= 2).then(|| say(cx.lang, "name.threes", &[&(step(n.threes) * MARK_STEP).to_string()]));
    widgets::row(
        ui,
        30.0,
        |ui| {
            widgets::line(ui, RichText::new(short(&n.id)).family(egui::FontFamily::Monospace).size(tokens::META).color(t.ink));
        },
        |ui| {
            if let Some(m) = mark {
                ui.add(egui::Label::new(RichText::new(m).family(strong()).size(tokens::META).color(t.ink)).selectable(false));
            }
        },
    );
}

/// The names card, under the node's state.
pub(super) fn show(ui: &mut Ui, cx: &Cx<'_>) {
    let Some(s) = cx.snap.status.as_ref() else { return };
    let (lang, t) = (cx.lang, cx.t);
    let own: Vec<&Name> = s.names.iter().filter(|n| n.own).collect();
    let mut marked: Vec<&Name> = s.names.iter().filter(|n| !n.own && step(n.threes) >= 2).collect();
    marked.sort_by_key(|n| std::cmp::Reverse(n.threes));
    if marked.is_empty() && s.ahead.is_none() && own.iter().all(|n| step(n.threes) < 2) {
        return;
    }
    section(ui, &t, tr(lang, "names.title"));
    card(ui, &t, |ui| {
        if !own.is_empty() {
            ui.add_space(6.0);
            widgets::line(ui, RichText::new(tr(lang, "names.own")).size(tokens::META).color(t.faint));
        }
        for n in &own {
            name_row(ui, cx, n);
        }
        if let Some((want, threes, done)) = s.ahead {
            let text = if done {
                say(lang, "names.ahead.ready", &[&threes.to_string()])
            } else {
                say(lang, "names.ahead.looking", &[&want.to_string(), &threes.to_string()])
            };
            ui.add(egui::Label::new(RichText::new(text).size(tokens::META).color(t.dim)).wrap().selectable(false));
            ui.add_space(8.0);
        }
        if !marked.is_empty() {
            divider(ui, &t);
            ui.add_space(6.0);
            widgets::line(ui, RichText::new(tr(lang, "names.marked")).size(tokens::META).color(t.faint));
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
        assert_eq!(short("3331abc"), "3331abc");
        assert_eq!(short("3331xvenxpfpm6l6n7yhy345slpdvfnw7f624"), "3331xvenxpfpm6l6n7yh…");
    }
}
