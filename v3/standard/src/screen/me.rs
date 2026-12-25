//! The window's first card: who this node is. Its name whole, the 3s it starts
//! with in the ecosystem's orange, then the affiliation, number and message it
//! shows the others (`super::tag`), and the way to its backup.

use super::Cx;
use crate::catalog::{count, say, tr};
use crate::status::Name;
use crate::ui::widgets::{self, divider, info, para};
use egui::text::{LayoutJob, TextFormat};
use egui::{Color32, FontFamily, FontId, Id, Label, RichText, Ui};

/// So many 3s, as the digits themselves.
pub(super) fn threes(n: u8) -> String {
    "3".repeat(usize::from(n))
}

/// A name as text: the 3s it starts with in the ecosystem's orange, the rest in `rest`.
pub(super) fn written(id: &str, font: &FontId, orange: Color32, rest: Color32) -> LayoutJob {
    let (front, behind) = id.split_at(id.bytes().take_while(|b| *b == b'3').count());
    let mut job = LayoutJob::default();
    for (part, color) in [(front, orange), (behind, rest)] {
        job.append(part, 0.0, TextFormat { font_id: font.clone(), color, ..TextFormat::default() });
    }
    job
}

/// The rows a whole name takes where it is shown large.
const ROWS: f32 = 2.0;

/// A whole name over two rows, as large as the width allows up to a figure's size.
pub(super) fn whole(ui: &mut Ui, cx: &Cx<'_>, id: &str) {
    let t = cx.t;
    let font = |size| FontId::new(size, FontFamily::Monospace);
    let digit = ui.fonts_mut(|f| f.glyph_width(&font(t.look.figure), '3')) / t.look.figure;
    #[expect(clippy::cast_precision_loss, reason = "64 digits")]
    let across = (id.len() as f32 / ROWS).ceil();
    // A hair less than the room, so that rounding never pushes the last digit over the edge.
    let size = (ui.available_width() / (across * digit) - 0.1).clamp(t.look.meta, t.look.figure);
    let (upper, lower) = id.split_at_checked(id.len().div_ceil(2)).unwrap_or((id, ""));
    ui.add(Label::new(written(&format!("{upper}\n{lower}"), &font(size), t.seal_ink, t.ink)).selectable(false));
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

/// What `n` was called before it moved to the name it has, if it did
/// (spec/stable.md 12.9).
pub(super) fn was(cx: &Cx<'_>, n: &Name) -> Option<String> {
    let old = n.was.first()?;
    Some(say(cx.lang, "name.was", &[&super::home::short(old)]))
}

/// This node's name.
fn name(ui: &mut Ui, cx: &Cx<'_>, n: &Name) {
    let (lang, t) = (cx.lang, cx.t);
    // Under a title of its own the page has said what this is.
    let first = t.look.heads == crate::ui::look::Heads::Card;
    if first {
        let tall = widgets::tall(ui, t.look.control_sm, t.look.meta, FontFamily::Proportional);
        widgets::row(
            ui,
            tall,
            |ui| {
                widgets::line(ui, RichText::new(tr(lang, "names.own")).size(t.look.meta).color(t.faint));
                ask(ui, cx);
            },
            |ui| widgets::copy(ui, &t, &n.id, (tr(lang, "copy"), tr(lang, "copied"))),
        );
    } else {
        ui.add_space(14.0);
    }
    whole(ui, cx, &n.id);
    if n.threes > n333_wire::MARK_STEP {
        let tries = count(lang, 16_u64.saturating_pow(u32::from(n.threes)));
        ui.add_space(4.0);
        widgets::note(ui, RichText::new(say(lang, "name.rare", &[&tries])).size(t.look.meta).color(t.dim));
    }
    if !first {
        widgets::row(ui, t.look.control_sm, |_| (), |ui| widgets::copy(ui, &t, &n.id, (tr(lang, "copy"), tr(lang, "copied"))));
    }
    if let Some(was) = was(cx, n) {
        widgets::note(ui, RichText::new(was).size(t.look.meta).color(t.dim));
    }
    if first {
        answer(ui, cx);
    }
}

/// The name of a computer kept without a network: no node runs there that says it.
fn unsaid(cx: &Cx<'_>) -> Option<Name> {
    let id = cx.snap.names.own.first().filter(|_| cx.snap.offline)?.clone();
    let threes = u8::try_from(id.bytes().take_while(|b| *b == b'3').count()).unwrap_or(u8::MAX);
    Some(Name { id, threes, own: true, ..Name::default() })
}

/// This node's own name; the others of its home are its nodes ([`super::nodes`]).
fn own(cx: &Cx<'_>) -> Option<Name> {
    cx.snap.status.as_ref().and_then(|s| s.names.iter().find(|n| n.own).cloned()).or_else(|| unsaid(cx))
}

/// This node's name in a card of its own, where the settings of the name begin.
pub(super) fn card(ui: &mut Ui, cx: &Cx<'_>) {
    let Some(n) = own(cx) else { return };
    widgets::card(ui, &cx.t, |ui| {
        ui.add_space(10.0);
        name(ui, cx, &n);
        ui.add_space(14.0);
    });
}

/// The name over its nodes: the name, what it shows the others, and the way to its backup.
pub(super) fn show(ui: &mut Ui, cx: &mut Cx<'_>) {
    let (lang, t) = (cx.lang, cx.t);
    let own = own(cx);
    ui.add_space(8.0);
    let mut keep = false;
    widgets::card(ui, &t, |ui| {
        if let Some(n) = own {
            ui.add_space(10.0);
            name(ui, cx, &n);
            ui.add_space(14.0);
            divider(ui, &t);
        }
        if cx.has("tags") {
            super::tag::rows(ui, cx);
            divider(ui, &t);
        }
        if super::files::door(ui, cx) {
            divider(ui, &t);
        }
        keep = widgets::Item::new(tr(lang, "settings.name")).icon("key-round").open(ui, &t);
    });
    if keep {
        super::pages::open(ui, super::pages::Page::Set(super::settings::Group::Name));
    }
    super::plugins::name_trouble(ui, cx);
}

#[cfg(test)]
#[allow(clippy::indexing_slicing)]
mod tests {
    use super::*;

    #[test]
    fn a_name_is_written_whole_with_its_threes_apart() {
        let id = "333333333a07c4b1e95d2f86a0c3b7e418fd59260ab1c7e83f4d06b952ea8c1f";
        let job = written(id, &FontId::monospace(12.0), Color32::RED, Color32::BLACK);
        assert_eq!(job.text, id);
        let parts: Vec<_> = job.sections.iter().map(|s| (&job.text[s.byte_range.start.0..s.byte_range.end.0], s.format.color)).collect();
        assert_eq!(parts, [("333333333", Color32::RED), (&id[9..], Color32::BLACK)]);
    }
}
