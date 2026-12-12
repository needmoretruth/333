//! The controls the screen is made of, so the screen says what it shows and
//! not how each thing is drawn. Each is drawn as the NMT ecosystem's shared
//! part of the same name is on its sites (`~/nmt/ui`, `components.css`): the
//! button, the switch, the field, the tray of choices, the list and the card.

use super::fonts::{medium, strong};
use super::tokens::{self, Tokens};
use egui::{
    Align, Color32, CornerRadius, FontFamily, FontId, Frame, Id, Label, Layout, Margin, Rect, Response, RichText, Sense, Stroke, StrokeKind, TextEdit, Ui,
    UiBuilder, pos2, vec2,
};

/// A focus ring for keyboard users, outside the control, in the shared ring colour.
fn focus_ring(ui: &Ui, rect: Rect, response: &Response, t: &Tokens, radius: u8) {
    if response.has_focus() {
        ui.painter().rect_stroke(rect.expand(2.0), CornerRadius::same(radius.saturating_add(2)), Stroke::new(2.0, t.ring), StrokeKind::Outside);
    }
}

/// A colour at `share` of its strength, as the shared parts draw what cannot
/// be pressed (opacity .45).
fn faded(c: Color32, share: f32) -> Color32 {
    c.gamma_multiply(share)
}

/// An on/off switch, 48 by 28, as the shared switch: off a grey track with a
/// hairline, on the ecosystem's orange; a white knob that slides. `enabled`
/// false draws it faded and it cannot be pressed.
pub fn switch(ui: &mut Ui, t: &Tokens, id: Id, on: bool, enabled: bool, label: &str) -> Response {
    let (rect, _) = ui.allocate_exact_size(vec2(48.0, 28.0), Sense::hover());
    let sense = if enabled { Sense::click() } else { Sense::hover() };
    let response = ui.interact(rect.expand(4.0), id, sense);
    let how_far = ui.ctx().animate_bool_with_time(id, on, tokens::DUR);
    let round = CornerRadius::same(14);
    let share = if enabled { 1.0 } else { 0.45 };
    let p = ui.painter();
    let off_track = if response.hovered() && enabled { t.raised_strong.gamma_multiply(1.4) } else { t.raised_strong };
    p.rect_filled(rect, round, faded(lerp_colour(off_track, t.seal, how_far), share));
    p.rect_stroke(rect, round, Stroke::new(1.0, faded(lerp_colour(t.control, t.seal_edge, how_far), share)), StrokeKind::Inside);
    let knob = pos2(egui::lerp(rect.left() + 14.0..=rect.right() - 14.0, how_far), rect.center().y);
    p.circle_filled(knob + vec2(0.0, 1.0), 11.5, faded(Color32::from_black_alpha(36), share));
    p.circle_filled(knob, 11.0, faded(Color32::WHITE, share));
    focus_ring(ui, rect, &response, t, 14);
    response.widget_info(|| egui::WidgetInfo::selected(egui::Role::Switch, enabled, on, label));
    if enabled { response.on_hover_cursor(egui::CursorIcon::PointingHand) } else { response }
}

fn lerp_colour(a: Color32, b: Color32, t: f32) -> Color32 {
    a.lerp_to_gamma(b, t.clamp(0.0, 1.0))
}

/// The small round "i" that opens and closes an explanation.
pub fn info(ui: &mut Ui, t: &Tokens, id: Id, open: bool, name: &str) -> Response {
    let (rect, _) = ui.allocate_exact_size(vec2(20.0, 20.0), Sense::hover());
    let response = ui.interact(rect.expand(6.0), id, Sense::click());
    let c = rect.center();
    let colour = if open || response.hovered() { t.ink } else { t.faint };
    if open || response.hovered() {
        ui.painter().circle_filled(c, 10.0, t.raised_strong);
    }
    ui.painter().circle_stroke(c, 8.0, Stroke::new(1.3, colour));
    let g = ui.painter().layout_no_wrap("i".into(), FontId::new(11.0, strong()), colour);
    ui.painter().galley(c - g.size() / 2.0 + vec2(0.0, 0.5), g, colour);
    focus_ring(ui, rect, &response, t, 10);
    response.widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, true, open, name));
    response.on_hover_cursor(egui::CursorIcon::PointingHand)
}

/// A short state word, as the shared badge: the word on a soft ground of its
/// tone (a warning on yellow, a failure on red, the rest on grey).
pub fn tag(ui: &mut Ui, t: &Tokens, text: &str, colour: Color32) {
    let g = ui.painter().layout_no_wrap(text.into(), FontId::new(tokens::META, medium()), colour);
    let (rect, _) = ui.allocate_exact_size(vec2(g.size().x + 16.0, 24.0), Sense::hover());
    let ground = if colour == t.bad {
        t.bad_soft
    } else if colour == t.quiet {
        t.quiet_soft
    } else {
        t.raised
    };
    ui.painter().rect_filled(rect, CornerRadius::same(tokens::RADIUS_SM), ground);
    ui.painter().galley(rect.center() - g.size() / 2.0, g, colour);
}

/// A button, as the shared one: `main` is the one thing the screen asks for,
/// filled in the ecosystem's orange; the others are the shared secondary
/// button, a grey fill. One that cannot be pressed is drawn faded.
pub fn button(ui: &mut Ui, t: &Tokens, text: &str, main: bool, enabled: bool) -> Response {
    let font = FontId::new(tokens::TEXT, medium());
    let share = if enabled { 1.0 } else { 0.45 };
    let ink = faded(if main { t.on_seal } else { t.ink }, share);
    let g = ui.painter().layout_no_wrap(text.into(), font, ink);
    let sense = if enabled { Sense::click() } else { Sense::hover() };
    let (rect, response) = ui.allocate_exact_size(vec2(g.size().x + 2.0 * f32::from(tokens::CARD_X), tokens::CONTROL), sense);
    let round = CornerRadius::same(tokens::RADIUS_CONTROL);
    let hover = response.hovered() && enabled;
    let p = ui.painter();
    if main {
        let fill = if hover { lerp_colour(t.seal, t.seal_edge, 0.5) } else { t.seal };
        p.rect_filled(rect, round, faded(fill, share));
        p.rect_stroke(rect, round, Stroke::new(1.0, faded(t.seal_edge, share)), StrokeKind::Inside);
    } else {
        p.rect_filled(rect, round, faded(if hover { t.raised_strong } else { t.raised }, share));
    }
    p.galley(rect.center() - g.size() / 2.0, g, ink);
    focus_ring(ui, rect, &response, t, tokens::RADIUS_CONTROL);
    response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, enabled, text));
    if enabled { response.on_hover_cursor(egui::CursorIcon::PointingHand) } else { response }
}

/// A small quiet button, as the shared ghost button of size sm: words on no
/// fill, the fill showing under the pointer. For a second action beside a
/// list (show more, show fewer).
pub fn quiet_button(ui: &mut Ui, t: &Tokens, text: &str) -> Response {
    let g = ui.painter().layout_no_wrap(text.into(), FontId::new(tokens::LABEL, medium()), t.ink);
    let (rect, response) = ui.allocate_exact_size(vec2(g.size().x + 2.0 * tokens::PAD_SM, tokens::CONTROL_SM), Sense::click());
    let round = CornerRadius::same(tokens::RADIUS_SM);
    if response.hovered() {
        ui.painter().rect_filled(rect, round, t.raised);
    }
    ui.painter().galley(rect.center() - g.size() / 2.0, g, t.ink);
    focus_ring(ui, rect, &response, t, tokens::RADIUS_SM);
    response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, text));
    response.on_hover_cursor(egui::CursorIcon::PointingHand)
}

/// A box that opens a list to pick from, as the shared select: the current
/// choice and a chevron in a field, `open` while its list shows.
pub fn picker(ui: &mut Ui, t: &Tokens, text: &str, width: f32, open: bool) -> Response {
    let (rect, response) = ui.allocate_exact_size(vec2(width, tokens::CONTROL), Sense::click());
    let p = ui.painter();
    let round = CornerRadius::same(tokens::RADIUS_CONTROL);
    p.rect_filled(rect, round, if response.hovered() { t.raised_strong } else { t.raised });
    let edge = if open { Stroke::new(1.0, t.ring) } else { Stroke::new(1.0, t.control) };
    p.rect_stroke(rect, round, edge, StrokeKind::Inside);
    let room = width - 48.0;
    let mut job = egui::text::LayoutJob::simple_singleline(text.into(), FontId::new(tokens::TEXT, FontFamily::Proportional), t.ink);
    job.wrap = egui::text::TextWrapping::truncate_at_width(room);
    let g = p.layout_job(job);
    p.galley(pos2(rect.left() + 14.0, rect.center().y - g.size().y / 2.0), g, t.ink);
    let c = pos2(rect.right() - 20.0, rect.center().y);
    let (dy, w) = (if open { -2.5 } else { 2.5 }, 5.0);
    let points = vec![pos2(c.x - w, c.y - dy), pos2(c.x, c.y + dy), pos2(c.x + w, c.y - dy)];
    p.add(egui::Shape::line(points, Stroke::new(1.6, t.dim)));
    focus_ring(ui, rect, &response, t, tokens::RADIUS_CONTROL);
    response.widget_info(|| egui::WidgetInfo::selected(egui::Role::ComboBox, true, open, text));
    response.on_hover_cursor(egui::CursorIcon::PointingHand)
}

/// One choice of a list, as the shared menu's item: its name, and a second
/// word at the right (a code), across the width. Returns its response; clicked
/// picks it.
pub fn choice(ui: &mut Ui, t: &Tokens, name: &str, second: &str, picked: bool) -> Response {
    let (rect, response) = ui.allocate_exact_size(vec2(ui.available_width(), tokens::CONTROL_SM), Sense::click());
    let p = ui.painter();
    if picked || response.hovered() {
        p.rect_filled(rect, CornerRadius::same(tokens::RADIUS_SM), if picked { t.raised_strong } else { t.raised });
    }
    // Regular weight: the heavier faces keep only the window's own words,
    // not every name of the lists.
    let g = p.layout_no_wrap(name.into(), FontId::new(tokens::LABEL, FontFamily::Proportional), t.ink);
    p.galley(pos2(rect.left() + 10.0, rect.center().y - g.size().y / 2.0), g, t.ink);
    let g = p.layout_no_wrap(second.into(), FontId::new(tokens::META, FontFamily::Proportional), t.faint);
    p.galley(pos2(rect.right() - 10.0 - g.size().x, rect.center().y - g.size().y / 2.0), g, t.faint);
    focus_ring(ui, rect, &response, t, tokens::RADIUS_SM);
    response.widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, true, picked, name));
    response.on_hover_cursor(egui::CursorIcon::PointingHand)
}

/// One of a few ways to pick from, as the shared choice row: a box across the
/// width with a round mark, the name, and under it one line of what picking it
/// means. Picked, the mark is filled in the ecosystem's orange and the box takes
/// the picked edge. Clicked picks it.
pub fn option(ui: &mut Ui, t: &Tokens, name: &str, about: &str, picked: bool) -> Response {
    let (pad, dot, gap) = (16.0, 22.0, 12.0);
    let width = ui.available_width();
    let wrap = (width - 2.0 * pad - dot - gap).max(40.0);
    let name_g = ui.painter().layout(name.into(), FontId::new(tokens::TEXT, medium()), t.ink, wrap);
    let about_g = ui.painter().layout(about.into(), FontId::new(tokens::LABEL, FontFamily::Proportional), t.dim, wrap);
    let name_h = name_g.size().y;
    let (rect, response) = ui.allocate_exact_size(vec2(width, pad + name_h + 4.0 + about_g.size().y + pad), Sense::click());
    let p = ui.painter();
    let round = CornerRadius::same(tokens::RADIUS_CONTROL);
    p.rect_filled(rect, round, if response.hovered() && !picked { t.raised } else { t.surface });
    let edge = if picked { Stroke::new(1.5, t.picked_edge) } else { Stroke::new(1.0, t.edge) };
    p.rect_stroke(rect, round, edge, StrokeKind::Inside);
    let centre = pos2(rect.left() + pad + dot / 2.0, rect.top() + pad + name_h / 2.0);
    if picked {
        p.circle_filled(centre, dot / 2.0, t.seal);
        p.circle_stroke(centre, dot / 2.0 - 0.5, Stroke::new(1.0, t.seal_edge));
        p.circle_filled(centre, 4.0, t.on_seal);
    } else {
        p.circle_filled(centre, dot / 2.0, t.surface);
        p.circle_stroke(centre, dot / 2.0 - 0.75, Stroke::new(1.5, t.control));
    }
    let x = rect.left() + pad + dot + gap;
    p.galley(pos2(x, rect.top() + pad), name_g, t.ink);
    p.galley(pos2(x, rect.top() + pad + name_h + 4.0), about_g, t.dim);
    focus_ring(ui, rect, &response, t, tokens::RADIUS_CONTROL);
    response.widget_info(|| egui::WidgetInfo::selected(egui::Role::RadioButton, true, picked, name));
    response.on_hover_cursor(egui::CursorIcon::PointingHand)
}

/// Choices side by side in one tray, as the shared segmented control: a grey
/// tray, the picked choice raised on it with a hairline. Returns the one
/// clicked. Laid out by hand, left to right, so the order holds inside a row
/// that fills from the right.
pub fn segments<T: Copy + PartialEq>(ui: &mut Ui, t: &Tokens, id: Id, items: &[(T, &str)], current: T) -> Option<T> {
    let (pad, gap) = (3.0, 2.0);
    let height = tokens::CONTROL_SM - 2.0 * pad;
    let galleys: Vec<_> = items
        .iter()
        .map(|(v, label)| {
            let here = *v == current;
            let font = FontId::new(tokens::LABEL, if here { strong() } else { medium() });
            ui.painter().layout_no_wrap((*label).into(), font, if here { t.ink } else { t.dim })
        })
        .collect();
    let total = galleys.iter().map(|g| g.size().x + 24.0 + gap).sum::<f32>() - gap + 2.0 * pad;
    let (tray, _) = ui.allocate_exact_size(vec2(total, tokens::CONTROL_SM), Sense::hover());
    ui.painter().rect_filled(tray, CornerRadius::same(tokens::RADIUS_CONTROL), t.raised);
    let inner = CornerRadius::same(tokens::RADIUS_SM);
    let mut x = tray.left() + pad;
    let mut chosen = None;
    for (i, ((value, label), g)) in items.iter().zip(galleys).enumerate() {
        let rect = Rect::from_min_size(pos2(x, tray.top() + pad), vec2(g.size().x + 24.0, height));
        x = rect.right() + gap;
        let here = *value == current;
        let r = ui.interact(rect, id.with(i), Sense::click());
        if here {
            ui.painter().rect_filled(rect, inner, t.picked);
            ui.painter().rect_stroke(rect, inner, Stroke::new(1.0, t.picked_edge), StrokeKind::Inside);
        } else if r.hovered() {
            ui.painter().rect_filled(rect, inner, t.raised);
        }
        let colour = if here { t.ink } else { t.dim };
        ui.painter().galley(rect.center() - g.size() / 2.0, g, colour);
        focus_ring(ui, rect, &r, t, tokens::RADIUS_SM);
        r.widget_info(|| egui::WidgetInfo::selected(egui::Role::Tab, true, here, *label));
        if r.on_hover_cursor(egui::CursorIcon::PointingHand).clicked() && !here {
            chosen = Some(*value);
        }
    }
    chosen
}

/// A section's rows, as the shared list: a raised card with a hairline edge,
/// the rows inside it separated by hairlines (see [`divider`]).
pub fn card<R>(ui: &mut Ui, t: &Tokens, add: impl FnOnce(&mut Ui) -> R) -> R {
    let frame = Frame::new().fill(t.surface).stroke(Stroke::new(1.0, t.edge)).corner_radius(CornerRadius::same(tokens::RADIUS_CARD)).inner_margin(Margin {
        left: tokens::CARD_X,
        right: tokens::CARD_X,
        top: 4,
        bottom: 4,
    });
    frame
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.spacing_mut().item_spacing.y = 0.0;
            add(ui)
        })
        .inner
}

/// A block of its own, as the shared card: raised, a hairline edge, its
/// content inset all round (the state, a first-run step).
pub fn panel<R>(ui: &mut Ui, t: &Tokens, add: impl FnOnce(&mut Ui) -> R) -> R {
    let frame = Frame::new()
        .fill(t.surface)
        .stroke(Stroke::new(1.0, t.edge))
        .corner_radius(CornerRadius::same(tokens::RADIUS_CARD))
        .inner_margin(Margin::same(tokens::CARD_X));
    frame
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            add(ui)
        })
        .inner
}

/// A notice to read before going on, as the shared banner: the warning's soft
/// yellow ground, its content inset.
pub fn banner<R>(ui: &mut Ui, t: &Tokens, add: impl FnOnce(&mut Ui) -> R) -> R {
    let frame = Frame::new().fill(t.quiet_soft).corner_radius(CornerRadius::same(tokens::RADIUS_CONTROL)).inner_margin(Margin::same(16));
    frame
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            add(ui)
        })
        .inner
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

/// A hairline across the width, between rows.
pub fn divider(ui: &mut Ui, t: &Tokens) {
    let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), 1.0), Sense::hover());
    ui.painter().hline(rect.x_range(), rect.center().y, Stroke::new(1.0, t.edge));
}

/// A section's name over its card, as the shared section head.
pub fn section(ui: &mut Ui, t: &Tokens, text: &str) {
    ui.add_space(tokens::GAP_CARD);
    ui.add(Label::new(RichText::new(text).family(strong()).size(tokens::SECTION).color(t.ink)).selectable(false));
    ui.add_space(12.0);
}

/// Text in one line, cut with an ellipsis when it does not fit.
pub fn line(ui: &mut Ui, text: RichText) -> Response {
    ui.add(Label::new(text).truncate().selectable(false))
}

/// Text that wraps, for explanations, as the shared row's description.
pub fn para(ui: &mut Ui, t: &Tokens, text: &str) {
    ui.add(Label::new(RichText::new(text).size(tokens::LABEL).color(t.dim)).wrap().selectable(false));
}

/// The inline padding of a field's words, as the shared input's.
const FIELD_X: f32 = 14.0;

/// A text field (one line or several), `width` wide, as the shared input.
pub fn field(ui: &mut Ui, t: &Tokens, text: &mut String, hint: &str, width: f32, rows: usize) -> Response {
    // A short field is at least as wide as its hint, in every language
    // ("번호" and "Number" alike), so the hint is never cut.
    let font = FontId::new(tokens::TEXT, FontFamily::Proportional);
    let width = if hint.chars().count() > 24 {
        width
    } else {
        width.max(ui.fonts_mut(|f| f.layout_no_wrap(hint.into(), font.clone(), t.faint)).size().x + 2.0 * FIELD_X + 2.0)
    };
    let edit = if rows > 1 { TextEdit::multiline(text).desired_rows(rows) } else { TextEdit::singleline(text) };
    let edit =
        edit.hint_text(RichText::new(hint).color(t.faint)).font(font).desired_width(width).margin(vec2(FIELD_X, 11.0)).min_size(vec2(width, tokens::CONTROL));
    let r = ui.add(edit);
    // A long hint (a path) is cut in the field; the pointer shows it whole.
    if text.is_empty() && hint.chars().count() > 24 { r.on_hover_text_at_pointer(hint) } else { r }
}

/// The 333 mark, the site's: three numerals drawn as one stroke each (a flat top,
/// a diagonal, a round bowl), `height` tall in `colour`. The geometry is the
/// path of `site/favicon.svg` in its 42 by 18 box, stroke 3.6.
pub fn mark(ui: &mut Ui, height: f32, colour: Color32) -> Response {
    let k = height / 18.0;
    let (rect, response) = ui.allocate_exact_size(vec2(42.0 * k, height), Sense::hover());
    let (s, r) = (3.6_f32, 4.032_f32);
    for i in 0..3 {
        let o = rect.min + vec2(15.0 * i as f32 * k, 0.0);
        let at = |x: f32, y: f32| o + vec2(x * k, y * k);
        let mut points = vec![at(s / 2.0, s / 2.0), at(12.0 - s / 2.0, s / 2.0)];
        let (cx, cy) = (12.0 - s / 2.0 - r, 18.0 - s / 2.0 - r);
        // The bowl, clockwise from its top to 160 degrees.
        let steps = 40;
        for n in 0..=steps {
            let a = (-90.0 + 250.0 * n as f32 / steps as f32).to_radians();
            points.push(at(cx + r * a.cos(), cy + r * a.sin()));
        }
        ui.painter().add(egui::Shape::line(points, Stroke::new(s * k, colour)));
    }
    response
}

/// The header's mark: the drawn 333 in ink, 18 high.
pub fn seal(ui: &mut Ui, t: &Tokens) -> Response {
    mark(ui, 18.0, t.ink)
}

/// The light or dark switch, as the shared theme toggle: a sun in the light
/// theme, a moon in the dark, in a round button that greys when pointed at.
pub fn theme_switch(ui: &mut Ui, t: &Tokens, name: &str) -> Response {
    let (rect, response) = ui.allocate_exact_size(vec2(tokens::CONTROL_SM, tokens::CONTROL_SM), Sense::click());
    let p = ui.painter();
    let ground = if response.hovered() { lerp_colour(t.ground, t.ink, 0.08) } else { t.ground };
    if response.hovered() {
        p.circle_filled(rect.center(), rect.width() / 2.0, ground);
    }
    let c = rect.center();
    let ink = if response.hovered() { t.ink } else { t.dim };
    let line = Stroke::new(1.6, ink);
    if t.dark {
        moon(p, c, ink, ground);
    } else {
        p.circle_stroke(c, 3.6, line);
        for n in 0..8 {
            let a = (n as f32 * 45.0).to_radians();
            let d = vec2(a.cos(), a.sin());
            p.line_segment([c + d * 6.4, c + d * 8.4], line);
        }
    }
    focus_ring(ui, rect, &response, t, 18);
    response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, name));
    response.on_hover_text(name).on_hover_cursor(egui::CursorIcon::PointingHand)
}

/// A crescent around `c`: a disc of 7 in ink, less a disc of 6 in the ground
/// moved up and to the right.
fn moon(p: &egui::Painter, c: egui::Pos2, ink: Color32, ground: Color32) {
    p.circle_filled(c, 7.0, ink);
    p.circle_filled(c + vec2(3.4, -3.4), 6.0, ground);
}

/// The state light: a dot, and once the state changes a ring that grows from it
/// and fades (`ring` runs 0 to 1).
pub fn light(ui: &mut Ui, colour: Color32, ring: Option<f32>) {
    let (rect, _) = ui.allocate_exact_size(vec2(14.0, 14.0), Sense::hover());
    let c = rect.center();
    ui.painter().circle_filled(c, 5.0, colour);
    if let Some(r) = ring {
        let eased = 1.0 - (1.0 - r).powi(3);
        ui.painter().circle_stroke(c, 5.0 + 13.0 * eased, Stroke::new(1.5, colour.gamma_multiply(1.0 - r)));
    }
}
