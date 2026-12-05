//! The controls the screen is made of, so the screen says what it shows and
//! not how each thing is drawn.

use super::fonts::strong;
use super::surface;
use super::tokens::{self, Tokens};
use egui::{
    Align, Color32, CornerRadius, FontFamily, FontId, Frame, Id, Label, Layout, Margin, Rect, Response, RichText, Sense, Stroke, StrokeKind, TextEdit, Ui,
    UiBuilder, pos2, vec2,
};

/// A focus ring for keyboard users, outside the control.
fn focus_ring(ui: &Ui, rect: Rect, response: &Response, t: &Tokens, radius: u8) {
    if response.has_focus() {
        ui.painter().rect_stroke(rect.expand(2.0), CornerRadius::same(radius + 2), Stroke::new(1.5, t.ink), StrokeKind::Outside);
    }
}

/// An on/off switch, 40 by 22. On is drawn in ink (white on dark, black on
/// light): 333's colour for "yes" is the text colour, not a brand colour.
/// `enabled` false draws a hollow track that cannot be pressed.
pub fn switch(ui: &mut Ui, t: &Tokens, id: Id, on: bool, enabled: bool, label: &str) -> Response {
    let (rect, _) = ui.allocate_exact_size(vec2(40.0, 22.0), Sense::hover());
    let sense = if enabled { Sense::click() } else { Sense::hover() };
    let response = ui.interact(rect.expand(4.0), id, sense);
    let how_far = ui.ctx().animate_bool_with_time(id, on, 0.14);
    let radius = rect.height() / 2.0;
    let round = CornerRadius::same(11);
    let knob_x = egui::lerp(rect.left() + radius..=rect.right() - radius, how_far);
    let p = ui.painter();
    if !enabled {
        p.rect_stroke(rect, round, Stroke::new(1.0, t.edge_strong), StrokeKind::Inside);
        p.circle_stroke(pos2(knob_x, rect.center().y), radius - 5.0, Stroke::new(1.0, t.edge_strong));
    } else {
        let off_track = if response.hovered() { t.faint } else { t.edge_strong };
        p.rect_filled(rect, round, lerp_colour(off_track, t.on, how_far));
        // Off, the knob is the lightest thing on the track in both themes.
        let off_knob = if t.dark { t.ink } else { Color32::WHITE };
        let knob = lerp_colour(off_knob, t.on_ink, how_far);
        p.circle_filled(pos2(knob_x, rect.center().y), radius - 4.0, knob);
    }
    focus_ring(ui, rect, &response, t, 11);
    response.widget_info(|| egui::WidgetInfo::selected(egui::Role::Switch, enabled, on, label));
    if enabled { response.on_hover_cursor(egui::CursorIcon::PointingHand) } else { response }
}

fn lerp_colour(a: Color32, b: Color32, t: f32) -> Color32 {
    a.lerp_to_gamma(b, t.clamp(0.0, 1.0))
}

/// The small round "i" that opens and closes an explanation.
pub fn info(ui: &mut Ui, t: &Tokens, id: Id, open: bool, name: &str) -> Response {
    let (rect, _) = ui.allocate_exact_size(vec2(18.0, 18.0), Sense::hover());
    let response = ui.interact(rect.expand(6.0), id, Sense::click());
    let c = rect.center();
    let colour = if open || response.hovered() { t.ink } else { t.faint };
    if open {
        ui.painter().circle_filled(c, 8.5, t.edge_strong);
    }
    ui.painter().circle_stroke(c, 8.0, Stroke::new(1.2, colour));
    let g = ui.painter().layout_no_wrap("i".into(), FontId::new(12.0, strong()), colour);
    ui.painter().galley(c - g.size() / 2.0 + vec2(0.0, 0.5), g, colour);
    focus_ring(ui, rect, &response, t, 9);
    response.widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, true, open, name));
    response.on_hover_cursor(egui::CursorIcon::PointingHand)
}

/// A short state word in a hairline box.
pub fn tag(ui: &mut Ui, t: &Tokens, text: &str, colour: Color32) {
    let g = ui.painter().layout_no_wrap(text.into(), FontId::new(12.0, FontFamily::Proportional), colour);
    let (rect, _) = ui.allocate_exact_size(vec2(g.size().x + 14.0, 22.0), Sense::hover());
    ui.painter().rect_stroke(rect, CornerRadius::same(6), Stroke::new(1.0, t.edge_strong), StrokeKind::Inside);
    ui.painter().galley(rect.center() - g.size() / 2.0, g, colour);
}

/// A button; `main` is the one thing the screen asks for, drawn in ink.
pub fn button(ui: &mut Ui, t: &Tokens, text: &str, main: bool, enabled: bool) -> Response {
    let font = FontId::new(tokens::TEXT, strong());
    let colour = match (main, enabled) {
        (_, false) => t.faint,
        (true, true) => t.on_ink,
        (false, true) => t.ink,
    };
    let g = ui.painter().layout_no_wrap(text.into(), font, colour);
    let sense = if enabled { Sense::click() } else { Sense::hover() };
    let (rect, response) = ui.allocate_exact_size(vec2(g.size().x + 28.0, tokens::CONTROL), sense);
    let round = CornerRadius::same(tokens::RADIUS_CONTROL);
    let hover = response.hovered() && enabled;
    let p = ui.painter();
    match (main, enabled) {
        (true, true) => {
            let (top, low) = if hover { (t.main_low, t.main_low) } else { (t.main_top, t.main_low) };
            p.add(surface::lifted(rect, tokens::RADIUS_CONTROL, t));
            p.add(egui::Shape::mesh(surface::shaded(rect, f32::from(tokens::RADIUS_CONTROL), |q| top.lerp_to_gamma(low, (q.y - rect.top()) / rect.height()))));
        }
        (false, true) => {
            p.rect_stroke(rect, round, Stroke::new(1.0, if hover { t.faint } else { t.edge_strong }), StrokeKind::Inside);
        }
        (_, false) => {
            p.rect_stroke(rect, round, Stroke::new(1.0, t.edge), StrokeKind::Inside);
        }
    }
    p.galley(rect.center() - g.size() / 2.0, g, colour);
    focus_ring(ui, rect, &response, t, tokens::RADIUS_CONTROL);
    response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, enabled, text));
    if enabled { response.on_hover_cursor(egui::CursorIcon::PointingHand) } else { response }
}

/// A box that opens a list to pick from: the current choice and a chevron,
/// drawn like a field, `open` while its list shows.
pub fn picker(ui: &mut Ui, t: &Tokens, text: &str, width: f32, open: bool) -> Response {
    let (rect, response) = ui.allocate_exact_size(vec2(width, tokens::CONTROL), Sense::click());
    let p = ui.painter();
    p.rect_filled(rect, CornerRadius::same(tokens::RADIUS_CONTROL), t.raised);
    let edge = if open || response.hovered() { t.faint } else { t.edge_strong };
    p.rect_stroke(rect, CornerRadius::same(tokens::RADIUS_CONTROL), Stroke::new(1.0, edge), StrokeKind::Inside);
    let room = width - 40.0;
    let mut job = egui::text::LayoutJob::simple_singleline(text.into(), FontId::new(tokens::TEXT, FontFamily::Proportional), t.ink);
    job.wrap = egui::text::TextWrapping::truncate_at_width(room);
    let g = p.layout_job(job);
    p.galley(pos2(rect.left() + 10.0, rect.center().y - g.size().y / 2.0), g, t.ink);
    let c = pos2(rect.right() - 16.0, rect.center().y);
    let (dy, w) = (if open { -2.0 } else { 2.0 }, 4.0);
    let points = vec![pos2(c.x - w, c.y - dy), pos2(c.x, c.y + dy), pos2(c.x + w, c.y - dy)];
    p.add(egui::Shape::line(points, Stroke::new(1.5, t.dim)));
    focus_ring(ui, rect, &response, t, tokens::RADIUS_CONTROL);
    response.widget_info(|| egui::WidgetInfo::selected(egui::Role::ComboBox, true, open, text));
    response.on_hover_cursor(egui::CursorIcon::PointingHand)
}

/// One choice of a list: its name, and a second word at the right (a code),
/// across the width. Returns its response; clicked picks it.
pub fn choice(ui: &mut Ui, t: &Tokens, name: &str, second: &str, picked: bool) -> Response {
    let (rect, response) = ui.allocate_exact_size(vec2(ui.available_width(), 30.0), Sense::click());
    let p = ui.painter();
    if picked || response.hovered() {
        p.rect_filled(rect, CornerRadius::same(6), t.raised);
    }
    // Regular weight: the semibold face keeps only the window's own words,
    // not every name of the lists.
    let g = p.layout_no_wrap(name.into(), FontId::new(tokens::TEXT, FontFamily::Proportional), t.ink);
    p.galley(pos2(rect.left() + 8.0, rect.center().y - g.size().y / 2.0), g, t.ink);
    let g = p.layout_no_wrap(second.into(), FontId::new(tokens::META, FontFamily::Proportional), t.faint);
    p.galley(pos2(rect.right() - 8.0 - g.size().x, rect.center().y - g.size().y / 2.0), g, t.faint);
    focus_ring(ui, rect, &response, t, 6);
    response.widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, true, picked, name));
    response.on_hover_cursor(egui::CursorIcon::PointingHand)
}

/// Choices side by side in one tray. Returns the one clicked.
/// Laid out by hand, left to right, so the order holds inside a row that fills
/// from the right.
pub fn segments<T: Copy + PartialEq>(ui: &mut Ui, t: &Tokens, id: Id, items: &[(T, &str)], current: T) -> Option<T> {
    let (pad, gap, height) = (2.0, 2.0, 26.0);
    let font = FontId::new(tokens::META, strong());
    let galleys: Vec<_> =
        items.iter().map(|(v, label)| ui.painter().layout_no_wrap((*label).into(), font.clone(), if *v == current { t.ink } else { t.dim })).collect();
    let total = galleys.iter().map(|g| g.size().x + 20.0 + gap).sum::<f32>() - gap + 2.0 * pad;
    let (tray, _) = ui.allocate_exact_size(vec2(total, height + 2.0 * pad), Sense::hover());
    let round = CornerRadius::same(tokens::RADIUS_CONTROL);
    ui.painter().rect_filled(tray, round, t.raised);
    ui.painter().rect_stroke(tray, round, Stroke::new(1.0, t.edge), StrokeKind::Inside);
    let inner = CornerRadius::same(tokens::RADIUS_CONTROL - 2);
    let mut x = tray.left() + pad;
    let mut chosen = None;
    for (i, ((value, label), g)) in items.iter().zip(galleys).enumerate() {
        let rect = Rect::from_min_size(pos2(x, tray.top() + pad), vec2(g.size().x + 20.0, height));
        x = rect.right() + gap;
        let here = *value == current;
        let r = ui.interact(rect, id.with(i), Sense::click());
        if here {
            ui.painter().add(surface::lifted(rect, tokens::RADIUS_CONTROL - 2, t));
            ui.painter().rect_filled(rect, inner, t.face_top);
            ui.painter().rect_stroke(rect, inner, Stroke::new(1.0, t.edge_strong), StrokeKind::Inside);
        } else if r.hovered() {
            ui.painter().rect_filled(rect, inner, t.edge);
        }
        let colour = if here { t.ink } else { t.dim };
        ui.painter().galley(rect.center() - g.size() / 2.0, g, colour);
        focus_ring(ui, rect, &r, t, tokens::RADIUS_CONTROL);
        r.widget_info(|| egui::WidgetInfo::selected(egui::Role::Tab, true, here, *label));
        if r.on_hover_cursor(egui::CursorIcon::PointingHand).clicked() && !here {
            chosen = Some(*value);
        }
    }
    chosen
}

/// A card: a shaded face lifted off the ground (see [`surface::face`]).
pub fn card<R>(ui: &mut Ui, t: &Tokens, add: impl FnOnce(&mut Ui) -> R) -> R {
    card_lit(ui, t, None, add)
}

/// A card with a light of a meaning colour on its face; `glow` gives where it
/// shines from, from the card's top left corner.
pub fn card_lit<R>(ui: &mut Ui, t: &Tokens, glow: Option<(egui::Vec2, Color32, f32)>, add: impl FnOnce(&mut Ui) -> R) -> R {
    // The face is known only once the content is laid out, so its place in the
    // painting order is kept first and filled after.
    let under = ui.painter().add(egui::Shape::Noop);
    let frame = Frame::new().inner_margin(Margin { left: tokens::CARD_X, right: tokens::CARD_X, top: 4, bottom: 4 });
    let shown = frame.show(ui, |ui| {
        ui.set_width(ui.available_width());
        ui.spacing_mut().item_spacing.y = 0.0;
        add(ui)
    });
    let rect = shown.response.rect;
    let glow = glow.map(|(at, colour, strength)| surface::Glow { at: rect.min + at, colour, strength });
    ui.painter().set(under, egui::Shape::Vec(surface::face(rect, t, glow)));
    shown.inner
}

/// A row `height` tall: `right` is laid out first from the right edge, then
/// `left` fills what is left, so a long name is cut instead of covering the
/// control.
pub fn row<R>(ui: &mut Ui, height: f32, left: impl FnOnce(&mut Ui), right: impl FnOnce(&mut Ui) -> R) -> R {
    let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), height), Sense::hover());
    let mut r = ui.new_child(UiBuilder::new().max_rect(rect).layout(Layout::right_to_left(Align::Center)));
    let out = right(&mut r);
    let used = r.min_rect();
    let left_edge = if used.width() > 0.0 { used.left() - tokens::GAP * 1.5 } else { rect.right() };
    let left_rect = Rect::from_min_max(rect.min, pos2(left_edge.max(rect.left()), rect.bottom()));
    let mut l = ui.new_child(UiBuilder::new().max_rect(left_rect).layout(Layout::left_to_right(Align::Center)));
    l.set_clip_rect(left_rect.intersect(ui.clip_rect()));
    left(&mut l);
    out
}

/// A hairline across the card, between rows, fading at its ends.
pub fn divider(ui: &mut Ui, t: &Tokens) {
    let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), 1.0), Sense::hover());
    ui.painter().add(surface::fade_line(rect.left(), rect.right(), rect.center().y, t.edge, 32.0));
}

/// The name of a group of cards, above them.
pub fn section(ui: &mut Ui, t: &Tokens, text: &str) {
    ui.add_space(tokens::GAP_CARD + 4.0);
    ui.horizontal(|ui| {
        ui.add_space(4.0);
        ui.add(Label::new(RichText::new(text).family(strong()).size(tokens::SECTION).color(t.dim)).selectable(false));
    });
    ui.add_space(6.0);
}

/// Text in one line, cut with an ellipsis when it does not fit.
pub fn line(ui: &mut Ui, text: RichText) -> Response {
    ui.add(Label::new(text).truncate().selectable(false))
}

/// Text that wraps, for explanations.
pub fn para(ui: &mut Ui, t: &Tokens, text: &str) {
    ui.add(Label::new(RichText::new(text).size(tokens::META).color(t.dim)).wrap().selectable(false));
}

/// A text field (one line or several), `width` wide.
pub fn field(ui: &mut Ui, t: &Tokens, text: &mut String, hint: &str, width: f32, rows: usize) -> Response {
    let edit = if rows > 1 { TextEdit::multiline(text).desired_rows(rows) } else { TextEdit::singleline(text) };
    let edit = edit.hint_text(RichText::new(hint).color(t.faint)).desired_width(width).margin(vec2(10.0, 8.0)).min_size(vec2(width, tokens::CONTROL));
    let r = ui.add(edit);
    // A long hint (a path) is cut in the field; the pointer shows it whole.
    if text.is_empty() && hint.chars().count() > 24 { r.on_hover_text_at_pointer(hint) } else { r }
}

/// The state light: a dot, and once the state changes a ring that grows from it
/// and fades (`ring` runs 0 to 1).
pub fn light(ui: &mut Ui, colour: Color32, ring: Option<f32>) {
    let (rect, _) = ui.allocate_exact_size(vec2(14.0, 14.0), Sense::hover());
    let c = rect.center();
    ui.painter().circle_filled(c, 7.0, colour.gamma_multiply(0.2));
    ui.painter().circle_filled(c, 4.5, colour);
    if let Some(r) = ring {
        let eased = 1.0 - (1.0 - r).powi(3);
        ui.painter().circle_stroke(c, 5.0 + 13.0 * eased, Stroke::new(1.5, colour.gamma_multiply(1.0 - r)));
    }
}
