//! Choices beside each other, each a ground of its own.

use super::{Rect, Tokens, focus_ring};
use crate::ui::fonts::{medium, strong};
use crate::ui::logo;
use egui::text::{LayoutJob, TextFormat};
use egui::{Color32, FontFamily, FontId, Id, Pos2, Sense, Stroke, StrokeKind, Ui, UiBuilder, pos2, vec2};

/// One of a few ways to go that are weighed against each other: an icon, a name, a
/// sentence, and a word for the one that is used now ([`tiles`]).
#[derive(Clone, Copy, Debug)]
pub struct Tile<'a> {
    /// Its icon.
    pub icon: &'a str,
    /// Its name.
    pub name: &'a str,
    /// What it means for whoever picks it, or why it cannot be picked.
    pub about: &'a str,
    /// The word of the one in use, empty for the others.
    pub tag: &'a str,
    /// Whether it is picked.
    pub picked: bool,
    /// Whether it can be.
    pub enabled: bool,
}

/// The room in a tile around its words, between two, and over the sentence.
const IN: f32 = 18.0;
const BETWEEN: f32 = 12.0;
const HEAD: f32 = 64.0;

fn words(ui: &Ui, text: &str, font: FontId, ink: Color32, width: f32) -> std::sync::Arc<egui::Galley> {
    let mut job = LayoutJob::single_section(text.into(), TextFormat { line_height: Some(font.size * 1.5), font_id: font, color: ink, ..TextFormat::default() });
    job.wrap.max_width = width;
    ui.painter().layout_job(job)
}

/// Two to four choices in `columns`, all as tall as the tallest of a line. For what is
/// picked once and weighed first (the ways to connect); a list of values takes
/// [`pick`](super::pick), two or three short words [`segments`](super::segments). The
/// one that was pressed, and where each stands.
pub fn tiles(ui: &mut Ui, t: &Tokens, columns: usize, all: &[Tile<'_>]) -> (Option<usize>, Vec<Rect>) {
    let (mut pressed, mut places) = (None, Vec::new());
    let columns = columns.max(1);
    #[expect(clippy::cast_precision_loss, reason = "a few columns")]
    let wide = ((ui.available_width() - BETWEEN * (columns - 1) as f32) / columns as f32).floor();
    for (line, few) in all.chunks(columns).enumerate() {
        if line > 0 {
            ui.add_space(BETWEEN);
        }
        let about: Vec<_> = few
            .iter()
            .map(|x| words(ui, x.about, FontId::new(t.look.label, FontFamily::Proportional), if x.enabled { t.dim } else { t.faint }, wide - 2.0 * IN))
            .collect();
        let tall = about.iter().map(|g| g.size().y).fold(0.0, f32::max) + 2.0 * IN + if columns > 1 { HEAD } else { 32.0 };
        let (whole, _) = ui.allocate_exact_size(vec2(ui.available_width(), tall), Sense::hover());
        let mut left = whole.left();
        for (i, (x, about)) in few.iter().zip(about).enumerate() {
            // The last one ends where everything else on the page ends.
            let right = if i + 1 == columns { whole.right() } else { left + wide };
            let rect = Rect::from_min_max(pos2(left, whole.top()), pos2(right, whole.bottom()));
            left += wide + BETWEEN;
            places.push(rect);
            if one(ui, t, rect, x, about, columns > 1) {
                pressed = Some(line * columns + i);
            }
        }
    }
    (pressed, places)
}

fn one(ui: &mut Ui, t: &Tokens, rect: Rect, x: &Tile<'_>, about: std::sync::Arc<egui::Galley>, tall: bool) -> bool {
    let r = ui.interact(rect, Id::unique(("tile", x.name)), if x.enabled { Sense::click() } else { Sense::hover() });
    let corner = t.look.card;
    let fill = if x.enabled && r.hovered() && !x.picked { t.raised } else { t.surface };
    corner.fill(ui.painter(), rect, fill);
    let (line, colour) = if x.picked { (2.0, t.seal) } else { (1.0, t.edge) };
    corner.line(ui.painter(), rect, Stroke::new(line, colour), StrokeKind::Inside);
    let ink = if x.enabled { t.ink } else { t.faint };
    let icon = Rect::from_min_size(rect.min + vec2(IN, IN), vec2(22.0, 22.0));
    logo::icon(&mut ui.new_child(UiBuilder::new().max_rect(icon)), x.icon, 22.0, if x.picked { t.seal_ink } else { ink });
    let name_at: Pos2 = if tall { pos2(rect.left() + IN, icon.bottom() + 9.0) } else { pos2(icon.right() + 10.0, icon.top() - 1.0) };
    let name = ui.painter().layout_no_wrap(x.name.into(), FontId::new(17.0, strong()), ink);
    let under = name_at.y + name.size().y + if tall { 5.0 } else { 7.0 };
    ui.painter().galley(name_at, name, ink);
    ui.painter().galley(pos2(rect.left() + IN, under), about, ink);
    if !x.tag.is_empty() {
        let tag = ui.painter().layout_no_wrap(x.tag.into(), FontId::new(t.look.meta, medium()), t.seal_ink);
        let size = tag.size() + vec2(18.0, 8.0);
        let at = Rect::from_min_size(pos2(rect.right() - IN - size.x, icon.center().y - size.y / 2.0), size);
        t.look.small.fill(ui.painter(), at, t.seal_tint);
        ui.painter().galley(at.min + vec2(9.0, 4.0), tag, t.seal_ink);
    }
    focus_ring(ui, rect, &r, t, corner);
    let said = [x.name, x.tag].join(" ");
    r.widget_info(|| egui::WidgetInfo::selected(egui::Role::RadioButton, x.enabled, x.picked, said.trim()));
    if x.enabled { r.on_hover_cursor(egui::CursorIcon::PointingHand).clicked() } else { false }
}
