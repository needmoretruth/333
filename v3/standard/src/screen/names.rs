//! The names card: the marks names carry (spec/stable.md 4.4). A name with six
//! 3s or more shows its step beside it: this node's own,
//! then the names it watches that carry one, most 3s first; and, while a
//! release names a switch, how the search for the name the crossing will make
//! stands. A mark gives no power; the card only shows it. No card while no
//! name carries one and nothing is searched.

use super::Cx;
use crate::catalog::{say, tr};
use crate::status::Name;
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

/// A row: the name from its start (`3331…`), as much of it as fits, and its
/// mark as a badge right after it, so the mark reads as the name's and not as a
/// figure of its own.
fn name_row(ui: &mut Ui, cx: &Cx<'_>, n: &Name) {
    let t = cx.t;
    let mark = (step(n.threes) >= 2).then(|| say(cx.lang, "name.threes", &[&(step(n.threes) * MARK_STEP).to_string()]));
    let room = mark.as_ref().map_or(0.0, |m| {
        let g = ui.painter().layout_no_wrap(m.clone(), egui::FontId::new(tokens::META, crate::ui::fonts::medium()), t.ink);
        g.size().x + 16.0 + 8.0
    });
    widgets::row(
        ui,
        32.0,
        |ui| {
            ui.scope(|ui| {
                ui.set_max_width((ui.available_width() - room).max(40.0));
                widgets::line(ui, RichText::new(&n.id).family(egui::FontFamily::Monospace).size(tokens::META).color(t.ink));
            });
            if let Some(m) = &mark {
                ui.add_space(8.0);
                widgets::tag(ui, &t, m, t.ink);
            }
        },
        |_| {},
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
    }
}
