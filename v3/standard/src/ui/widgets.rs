//! The controls the screen is made of, so the screen says what it shows and
//! not how each thing is drawn. Each is drawn as the NMT ecosystem's shared
//! part of the same name is on its sites (`~/nmt/ui`, `components.css`): the
//! button, the switch, the field, the tray of choices, the list and the card.
//!
//! What to take when making a page:
//! - the page's own thing to do: [`button`] with `main`; any other: [`button`]; one that
//!   cannot be undone: [`danger_button`], and [`ask`] before it goes on
//! - beside a value or under a list: [`quiet_button`], [`copy`], [`icon_button`]
//! - a row of a list: [`Item`], inside a [`card`] under a [`section`]
//! - the ways down a side: [`way`]; a field to find things: [`search`]
//! - how a piece of work goes: [`stand`]; a value nobody should see over a shoulder:
//!   [`secret`]; the name of a page: [`page_title`]

mod item;
mod number;
mod tile;
mod work;
pub(crate) use item::badge;
pub use item::{Item, icon_button, page_title, search, way};
pub use number::{held, number};
pub use tile::{Tile, tiles};
pub use work::{Hidden, Work, secret, stand, stand_line};

use super::face::{Look, lifted_face, shadow_shapes};
use super::fonts::{medium, strong};
use super::look::{Corner, Fill, Hold};
use super::tokens::{self, Tokens};
use egui::{
    Align, Color32, CornerRadius, FontFamily, FontId, Frame, Id, Label, Layout, Margin, Rect, Response, RichText, Sense, Shape, Stroke, StrokeKind, TextEdit,
    Ui, UiBuilder, pos2, vec2,
};

/// Draws `add` with the picture behind the pages stepped back under it, where the
/// look has one: words on a pattern read badly.
pub(crate) fn clear<R>(ui: &mut Ui, t: &Tokens, add: impl FnOnce(&mut Ui) -> R) -> R {
    if t.look.backdrop.is_none() {
        return add(ui);
    }
    let under = ui.painter().add(Shape::Noop);
    let all = ui.scope(add);
    ui.painter().set(under, cleared(t, all.response.rect));
    all.inner
}

/// The page's own colour over `rect`, soft at its edges.
pub(crate) fn cleared(t: &Tokens, rect: Rect) -> Shape {
    let Some(back) = t.look.backdrop.filter(|b| b.clear > 0.0 && rect.is_positive()) else { return Shape::Noop };
    let (near, far, ink) = (rect.expand(6.0), rect.expand(34.0), t.ground.gamma_multiply(back.clear));
    let mut mesh = egui::Mesh::default();
    let lines = |a: [f32; 2], b: [f32; 2]| [b[0], a[0], a[1], b[1]];
    let across = lines([near.left(), near.right()], [far.left(), far.right()]);
    let down = lines([near.top(), near.bottom()], [far.top(), far.bottom()]);
    let within = |n: usize| (1..=2).contains(&n);
    for (j, y) in down.into_iter().enumerate() {
        for (i, x) in across.into_iter().enumerate() {
            mesh.colored_vertex(egui::pos2(x, y), if within(i) && within(j) { ink } else { Color32::TRANSPARENT });
        }
    }
    for j in 0..3_u32 {
        for i in 0..3_u32 {
            let a = j * 4 + i;
            // The corners are cut the way that leaves them round.
            if (i + j) % 2 == 0 && i == j {
                mesh.add_triangle(a, a + 1, a + 5);
                mesh.add_triangle(a, a + 5, a + 4);
            } else {
                mesh.add_triangle(a + 1, a + 4, a);
                mesh.add_triangle(a + 1, a + 5, a + 4);
            }
        }
    }
    Shape::mesh(mesh)
}

/// A focus ring for keyboard users, outside the control, in the shared ring colour.
pub(crate) fn focus_ring(ui: &Ui, rect: Rect, response: &Response, t: &Tokens, corner: Corner) {
    if response.has_focus() {
        corner.out(2).line(ui.painter(), rect.expand(2.0), Stroke::new(2.0, t.ring), StrokeKind::Outside);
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
    let round = t.look.end(14);
    let share = if enabled { 1.0 } else { 0.45 };
    let p = ui.painter();
    // Towards the ink, so the white knob stays seen on it in both themes.
    let off_track = if response.hovered() && enabled { t.raised_strong.lerp_to_gamma(t.ink, 0.12) } else { t.raised_strong };
    // Off a grey track; on the ecosystem's orange, fading in as the knob slides. A part this
    // small takes one flat colour: the N's planes read as a chipped corner on it.
    round.fill(p, rect, faded(off_track, share));
    if how_far > 0.0 {
        round.fill(p, rect, faded(t.seal, how_far * share));
    }
    round.line(p, rect, Stroke::new(t.look.line, faded(lerp_colour(t.control, t.seal_edge, how_far), share)), StrokeKind::Inside);
    let knob = pos2(egui::lerp(rect.left() + 14.0..=rect.right() - 14.0, how_far), rect.center().y);
    if t.look.round {
        p.circle_filled(knob + vec2(0.0, 1.0), 11.5, faded(Color32::from_black_alpha(36), share));
        p.circle_filled(knob, 11.0, faded(Color32::WHITE, share));
        if !enabled {
            p.circle_stroke(knob, 11.0, Stroke::new(t.look.line, faded(t.control, share)));
        }
    } else {
        // A bar that stands at one end or the other, dark on the light of a switch that is on.
        let bar = Rect::from_center_size(knob, vec2(12.0, 18.0));
        p.rect_filled(bar, 0.0, faded(lerp_colour(t.dim, t.on_seal, how_far), share));
    }
    focus_ring(ui, rect, &response, t, round);
    response.widget_info(|| egui::WidgetInfo::selected(egui::Role::Switch, enabled, on, label));
    if enabled { response.on_hover_cursor(egui::CursorIcon::PointingHand) } else { response }
}

fn lerp_colour(a: Color32, b: Color32, t: f32) -> Color32 {
    a.lerp_to_gamma(b, t.clamp(0.0, 1.0))
}

/// The small round "i" that opens and closes an explanation.
pub fn info(ui: &mut Ui, t: &Tokens, id: Id, open: bool, name: &str) -> Response {
    let (rect, _) = ui.allocate_exact_size(vec2(20.0, 20.0), Sense::hover());
    // As large as a finger wants, past the round it shows.
    let response = ui.interact(rect.expand(12.0), id, Sense::click());
    let c = rect.center();
    let colour = if open || response.hovered() { t.ink } else { t.faint };
    let box_ = Rect::from_center_size(c, vec2(18.0, 18.0));
    if open || response.hovered() {
        if t.look.round {
            ui.painter().circle_filled(c, 10.0, t.raised_strong);
        } else {
            t.look.nick(5).fill(ui.painter(), box_, t.raised_strong);
        }
    }
    if t.look.round {
        ui.painter().circle_stroke(c, 8.0, Stroke::new(1.3, colour));
    } else {
        t.look.nick(5).line(ui.painter(), box_, Stroke::new(1.0, colour), StrokeKind::Inside);
    }
    let g = ui.painter().layout_no_wrap("i".into(), FontId::new(11.0, strong()), colour);
    ui.painter().galley(c - g.size() / 2.0 + vec2(0.0, 0.5), g, colour);
    focus_ring(ui, rect, &response, t, t.look.end(10));
    response.widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, true, open, name));
    response.on_hover_cursor(egui::CursorIcon::PointingHand)
}

/// A short state word, as the shared badge: the word on a soft ground of its
/// tone (a warning on yellow, a failure on red, the rest on grey).
pub fn tag(ui: &mut Ui, t: &Tokens, text: &str, colour: Color32) {
    let g = ui.painter().layout_no_wrap(text.into(), FontId::new(t.look.meta, medium()), colour);
    let (rect, _) = ui.allocate_exact_size(vec2(g.size().x + 16.0, 24.0), Sense::hover());
    let ground = if colour == t.bad {
        t.bad_soft
    } else if colour == t.quiet {
        t.quiet_soft
    } else {
        t.raised
    };
    t.look.small.fill(ui.painter(), rect, ground);
    ui.painter().galley(rect.center() - g.size() / 2.0, g, colour);
}

/// The shared long wait's bar (`.nmt-wait-bar`): a 4 px pill track the width of
/// the column, filled to `done` (0 to 1) with the face's run of three facets
/// laid over the whole track (`--n-face-run`), so the colour under a point stays
/// put while the bar grows.
pub fn wait_bar(ui: &mut Ui, t: &Tokens, done: f32) {
    bar(ui, t, 0.0, done);
}

/// The same bar while nothing says how far the work is: a third of the run
/// passes along the track every second and a half, so a wait never reads as stuck.
pub fn wait_run(ui: &mut Ui, t: &Tokens) {
    #[expect(clippy::cast_possible_truncation, reason = "a share from 0 to 1")]
    let at = ((ui.input(|i| i.time) / 1.5) % 1.0) as f32;
    let head = at * 1.35;
    bar(ui, t, head - 0.35, head);
    ui.ctx().request_repaint_after(std::time::Duration::from_millis(33));
}

/// The track, filled from `start` to `end` (0 to 1).
fn bar(ui: &mut Ui, t: &Tokens, start: f32, end: f32) {
    let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), 4.0), Sense::hover());
    let p = ui.painter();
    let tip = if t.look.round { 2 } else { 0 };
    p.rect_filled(rect, CornerRadius::same(tip), t.raised_strong);
    let at = |share: f32| rect.left() + rect.width() * share.clamp(0.0, 1.0);
    let last = if t.dark { t.facets[3] } else { t.facets[4] };
    let runs = [(0.0, 0.30, t.facets[1]), (0.30, 0.68, t.facets[2]), (0.68, 1.0, last)];
    let clip = p.with_clip_rect(egui::Rect::from_min_max(egui::pos2(at(start), rect.min.y), egui::pos2(at(end), rect.max.y)));
    for (from, to, colour) in runs {
        let part = egui::Rect::from_x_y_ranges(rect.left() + rect.width() * from..=rect.left() + rect.width() * to, rect.y_range());
        // The ends of the run are the pill's own: round only the outer corners.
        let round = CornerRadius { nw: u8::from(from == 0.0) * tip, sw: u8::from(from == 0.0) * tip, ne: 0, se: 0 };
        clip.rect_filled(part, round, colour);
    }
}

/// A button, as the shared one: `main` is the one thing the screen asks for,
/// filled in the ecosystem's orange; the others are the shared secondary
/// button, a grey fill. One that cannot be pressed is drawn faded.
pub fn button(ui: &mut Ui, t: &Tokens, text: &str, main: bool, enabled: bool) -> Response {
    let font = FontId::new(t.look.text, medium());
    let share = if enabled { 1.0 } else { 0.45 };
    // The face's label stays the warm ink; off, it fades as the shared one does (--n-face-off-ink).
    let ink = if main && !enabled { lerp_colour(t.ground, t.ink, 0.46) } else { faded(if main { t.on_seal } else { t.ink }, share) };
    let g = ui.painter().layout_no_wrap(text.into(), font, ink);
    let sense = if enabled { Sense::click() } else { Sense::hover() };
    let (rect, response) = ui.allocate_exact_size(vec2(g.size().x + 2.0 * f32::from(t.look.card_x), t.look.control), sense);
    let round = t.look.knob;
    let hover = response.hovered() && enabled;
    let p = ui.painter();
    if main && t.look.fill == Fill::Flat {
        let [light, _, flat, deep, _] = t.facets;
        let fill = if !enabled {
            lerp_colour(t.ground, flat, 0.24)
        } else if response.is_pointer_button_down_on() {
            deep
        } else if hover {
            flat.lerp_to_gamma(light, 0.35)
        } else {
            flat
        };
        round.fill(p, rect, fill);
    } else if main {
        // The N's face: its planes, its light along the top, its orange shadow under it.
        let look = if !enabled {
            Look::Off
        } else if response.is_pointer_button_down_on() {
            Look::Press
        } else if hover {
            Look::Hover
        } else {
            Look::Rest
        };
        lifted_face(p, rect, f32::from(round.radius().nw), t, look);
    } else {
        round.fill(p, rect, faded(if hover { t.raised_strong } else { t.raised }, share));
        if !t.look.round {
            round.line(p, rect, Stroke::new(t.look.line, faded(t.edge_strong, share)), StrokeKind::Inside);
        }
    }
    p.galley(rect.center() - g.size() / 2.0, g, ink);
    focus_ring(ui, rect, &response, t, t.look.knob);
    response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, enabled, text));
    if enabled { response.on_hover_cursor(egui::CursorIcon::PointingHand) } else { response }
}

/// A button that deletes something, as the shared one of variant danger: red
/// words on a soft red fill, so it never looks like the next step.
pub fn danger_button(ui: &mut Ui, t: &Tokens, text: &str, enabled: bool) -> Response {
    let share = if enabled { 1.0 } else { 0.45 };
    let ink = faded(t.bad, share);
    let g = ui.painter().layout_no_wrap(text.into(), FontId::new(t.look.text, medium()), ink);
    let sense = if enabled { Sense::click() } else { Sense::hover() };
    let (rect, response) = ui.allocate_exact_size(vec2(g.size().x + 2.0 * f32::from(t.look.card_x), t.look.control), sense);
    let fill = if enabled && response.hovered() { lerp_colour(t.surface, t.dot_bad, 0.2) } else { t.bad_soft };
    t.look.knob.fill(ui.painter(), rect, faded(fill, share));
    ui.painter().galley(rect.center() - g.size() / 2.0, g, ink);
    focus_ring(ui, rect, &response, t, t.look.knob);
    response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, enabled, text));
    if enabled { response.on_hover_cursor(egui::CursorIcon::PointingHand) } else { response }
}

/// A small button for a second action beside a list or a value (show more, copy,
/// change). It stands on a ground of its own, so it reads as a button before it is
/// pointed at: words alone do not.
pub fn quiet_button(ui: &mut Ui, t: &Tokens, text: &str) -> Response {
    let g = ui.painter().layout_no_wrap(text.into(), FontId::new(t.look.label, medium()), t.ink);
    let (rect, response) = ui.allocate_exact_size(vec2(g.size().x + 2.0 * SMALL_X, t.look.control_sm), Sense::click());
    small_ground(ui, t, rect, response.hovered());
    ui.painter().galley(rect.center() - g.size() / 2.0, g, t.ink);
    focus_ring(ui, rect, &response, t, t.look.small);
    response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, text));
    response.on_hover_cursor(egui::CursorIcon::PointingHand)
}

/// The room beside the words of a small button.
const SMALL_X: f32 = 14.0;

/// What a small button stands on.
pub(crate) fn small_ground(ui: &Ui, t: &Tokens, rect: Rect, hovered: bool) {
    t.look.small.fill(ui.painter(), rect, if hovered { t.raised_strong } else { t.raised });
    if !t.look.round {
        t.look.small.line(ui.painter(), rect, Stroke::new(t.look.line, t.edge_strong), StrokeKind::Inside);
    }
}

/// How wide [`quiet_button`] draws `text`.
pub fn quiet_width(ui: &Ui, t: &Tokens, text: &str) -> f32 {
    ui.painter().layout_no_wrap(text.into(), FontId::new(t.look.label, medium()), Color32::PLACEHOLDER).size().x + 2.0 * SMALL_X
}

/// A word of the header that leads to a page, brighter while its page is open.
pub fn menu_word(ui: &mut Ui, t: &Tokens, text: &str, here: bool, pad: f32) -> Response {
    let g = ui.painter().layout_no_wrap(text.into(), FontId::new(t.look.label, medium()), Color32::PLACEHOLDER);
    let (rect, response) = ui.allocate_exact_size(vec2(g.size().x + 2.0 * pad, t.look.control), Sense::click());
    let ink = if here || response.hovered() { t.ink } else { t.dim };
    ui.painter().galley(rect.center() - g.size() / 2.0, g, ink);
    if here {
        let y = rect.center().y + 13.0;
        ui.painter().line_segment([pos2(rect.left() + pad, y), pos2(rect.right() - pad, y)], Stroke::new(1.5, t.seal));
    }
    focus_ring(ui, rect, &response, t, t.look.small);
    response.widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, true, here, text));
    response.on_hover_cursor(egui::CursorIcon::PointingHand)
}

/// A quiet button that copies `what`, and says so for two seconds. `words`: the
/// button's, then the ones that say it is done.
pub fn copy(ui: &mut Ui, t: &Tokens, what: &str, words: (&str, &str)) {
    copy_by(ui, what, words, |ui, text| quiet_button(ui, t, text));
}

/// [`copy`], with the button `draw` draws.
pub fn copy_by(ui: &mut Ui, what: &str, words: (&str, &str), draw: impl FnOnce(&mut Ui, &str) -> Response) {
    let id = Id::unique(("copied", what));
    let now = ui.input(|i| i.time);
    let left = ui.data(|d| d.get_temp::<f64>(id)).map_or(0.0, |at| at + 2.0 - now);
    if left > 0.0 {
        ui.ctx().request_repaint_after(std::time::Duration::from_secs_f64(left));
    }
    if draw(ui, if left > 0.0 { words.1 } else { words.0 }).clicked() {
        ui.ctx().copy_text(what.into());
        ui.data_mut(|d| d.insert_temp(id, now));
    }
}

/// A box that opens a list to pick from, as the shared select: the current
/// choice and a chevron in a field, `open` while its list shows.
pub fn picker(ui: &mut Ui, t: &Tokens, text: &str, width: f32, open: bool) -> Response {
    let (rect, response) = ui.allocate_exact_size(vec2(width, t.look.control), Sense::click());
    let p = ui.painter();
    let round = t.look.knob;
    round.fill(p, rect, if response.hovered() { t.raised_strong } else { t.raised });
    let edge = if open { Stroke::new(t.look.line, t.ring) } else { Stroke::new(t.look.line, t.control) };
    round.line(p, rect, edge, StrokeKind::Inside);
    let room = width - 48.0;
    let mut job = egui::text::LayoutJob::simple_singleline(text.into(), FontId::new(t.look.text, FontFamily::Proportional), t.ink);
    job.wrap = egui::text::TextWrapping::truncate_at_width(room);
    let g = p.layout_job(job);
    p.galley(pos2(rect.left() + 14.0, rect.center().y - g.size().y / 2.0), g, t.ink);
    let c = pos2(rect.right() - 20.0, rect.center().y);
    let (dy, w) = (if open { -2.5 } else { 2.5 }, 5.0);
    let points = vec![pos2(c.x - w, c.y - dy), pos2(c.x, c.y + dy), pos2(c.x + w, c.y - dy)];
    p.add(egui::Shape::line(points, Stroke::new(1.6, t.dim)));
    focus_ring(ui, rect, &response, t, t.look.knob);
    response.widget_info(|| egui::WidgetInfo::selected(egui::Role::ComboBox, true, open, text));
    response.on_hover_cursor(egui::CursorIcon::PointingHand)
}

/// One of a list too long to stand side by side: the current one as a quiet button with
/// a chevron, `label` its name for who hears the window, and under it the whole list
/// while it is open. The one picked, when another was.
pub fn pick<T: Copy + PartialEq>(ui: &mut Ui, t: &Tokens, label: &str, items: &[(T, &str)], current: T) -> Option<T> {
    const PAD: f32 = 12.0;
    let here = items.iter().find(|(v, _)| *v == current).map_or("", |(_, name)| *name);
    let line = |ui: &Ui, name: &str| ui.painter().layout_no_wrap(name.into(), FontId::new(t.look.label, FontFamily::Proportional), t.ink);
    let g = line(ui, here);
    let (rect, response) = ui.allocate_exact_size(vec2(g.size().x + 2.0 * PAD + 16.0, t.look.control_sm), Sense::click());
    response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::ComboBox, true, format!("{label}: {here}")));
    let response = response.on_hover_cursor(egui::CursorIcon::PointingHand);
    let open = egui::Popup::is_id_open(ui.ctx(), egui::Popup::default_response_id(&response));
    let p = ui.painter();
    t.look.knob.fill(p, rect, if open || response.hovered() { t.raised_strong } else { t.raised });
    let ink = t.ink;
    let c = pos2(rect.right() - PAD - 4.0, rect.center().y);
    p.galley(pos2(rect.left() + PAD, rect.center().y - g.size().y / 2.0), g, ink);
    let (dy, w) = (if open { -2.0 } else { 2.0 }, 4.0);
    p.add(egui::Shape::line(vec![pos2(c.x - w, c.y - dy), pos2(c.x, c.y + dy), pos2(c.x + w, c.y - dy)], Stroke::new(1.5, t.dim)));
    focus_ring(ui, rect, &response, t, t.look.knob);
    let widest = items.iter().map(|(_, name)| line(ui, name).size().x).fold(0.0, f32::max);
    let frame = Frame::new().corner_radius(if t.look.round { 12.0 } else { 0.0 }).fill(t.surface).stroke(Stroke::new(1.0, t.edge_strong));
    let mut picked = None;
    // As tall as the window has room for, the rest a scroll away.
    let room = (ui.ctx().content_rect().bottom() - rect.bottom() - 24.0).max(ui.ctx().content_rect().height() * 0.4);
    egui::Popup::menu(&response).align(egui::RectAlign::BOTTOM_END).frame(frame.inner_margin(Margin::same(6))).show(|ui| {
        ui.set_width((widest + 44.0).max(rect.width() - 12.0));
        ui.spacing_mut().item_spacing.y = 2.0;
        egui::ScrollArea::vertical().max_height(room).show(ui, |ui| {
            for (value, name) in items {
                if choice(ui, t, name, "", *value == current).clicked() {
                    picked = Some(*value);
                }
            }
        });
    });
    picked.filter(|v| *v != current)
}

/// One choice of a list, as the shared menu's item: its name, and a second
/// word at the right (a code), across the width. Returns its response; clicked
/// picks it.
pub fn choice(ui: &mut Ui, t: &Tokens, name: &str, second: &str, picked: bool) -> Response {
    let (rect, response) = ui.allocate_exact_size(vec2(ui.available_width(), t.look.control_sm), Sense::click());
    let p = ui.painter();
    if picked || response.hovered() {
        t.look.small.fill(p, rect, if picked { t.raised_strong } else { t.raised });
    }
    // Regular weight: the heavier faces keep only the window's own words,
    // not every name of the lists.
    let g = p.layout_no_wrap(name.into(), FontId::new(t.look.label, FontFamily::Proportional), t.ink);
    p.galley(pos2(rect.left() + 10.0, rect.center().y - g.size().y / 2.0), g, t.ink);
    // The muted text colour, not the hint's: on the picked row's grey the hint
    // read at 3.7:1 (light) and 4.0:1 (dark), under the 4.5:1 a line needs.
    let g = p.layout_no_wrap(second.into(), FontId::new(t.look.meta, FontFamily::Proportional), t.dim);
    p.galley(pos2(rect.right() - 10.0 - g.size().x, rect.center().y - g.size().y / 2.0), g, t.dim);
    focus_ring(ui, rect, &response, t, t.look.small);
    response.widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, true, picked, name));
    response.on_hover_cursor(egui::CursorIcon::PointingHand)
}

/// One of a few ways to pick from, as the shared choice row: a box across the
/// width with a round mark, the name, and under it one line of what picking it
/// means. Picked, the mark is filled in the ecosystem's orange and the box takes
/// the picked edge. Clicked picks it.
pub fn option(ui: &mut Ui, t: &Tokens, name: &str, about: &str, picked: bool) -> Response {
    option_beside(ui, t, name, about, "", picked)
}

/// [`option`] with a few words at the right of the name (a size, the room
/// left). Without an `about` it is one line high.
pub fn option_beside(ui: &mut Ui, t: &Tokens, name: &str, about: &str, beside: &str, picked: bool) -> Response {
    let (pad, dot, gap) = (16.0, 22.0, 12.0);
    let width = ui.available_width();
    let wrap = (width - 2.0 * pad - dot - gap).max(40.0);
    let small = FontId::new(t.look.label, FontFamily::Proportional);
    let beside_g = ui.painter().layout(beside.into(), small.clone(), t.dim, wrap / 2.0);
    let name_wrap = if beside.is_empty() { wrap } else { wrap - beside_g.size().x - gap };
    let name_g = ui.painter().layout(name.into(), FontId::new(t.look.text, medium()), t.ink, name_wrap);
    let about_g = ui.painter().layout(about.into(), small, t.dim, wrap);
    let name_h = name_g.size().y;
    let about_h = if about.is_empty() { 0.0 } else { 4.0 + about_g.size().y };
    let (rect, response) = ui.allocate_exact_size(vec2(width, pad + name_h + about_h + pad), Sense::click());
    let p = ui.painter();
    let round = t.look.knob;
    round.fill(p, rect, if response.hovered() && !picked { t.raised } else { t.surface });
    let edge = if picked { Stroke::new(1.5, t.picked_edge) } else { Stroke::new(t.look.line, t.edge) };
    round.line(p, rect, edge, StrokeKind::Inside);
    let centre = pos2(rect.left() + pad + dot / 2.0, rect.top() + pad + name_h / 2.0);
    if !t.look.round {
        // A slot that a light fills.
        let slot = Rect::from_center_size(centre, vec2(dot - 4.0, dot - 4.0));
        t.look.nick(5).line(p, slot, Stroke::new(1.5, if picked { t.seal } else { t.control }), StrokeKind::Inside);
        if picked {
            p.rect_filled(slot.shrink(5.0), 0.0, t.seal);
        }
    } else if picked {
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
    let size = beside_g.size();
    p.galley(pos2(rect.right() - pad - size.x, rect.top() + pad + (name_h - size.y) / 2.0), beside_g, t.dim);
    focus_ring(ui, rect, &response, t, t.look.knob);
    let said = if beside.is_empty() { name.to_string() } else { format!("{name}, {beside}") };
    response.widget_info(|| egui::WidgetInfo::selected(egui::Role::RadioButton, true, picked, &said));
    response.on_hover_cursor(egui::CursorIcon::PointingHand)
}

/// How wide `text` is in one line.
pub fn text_width(ui: &Ui, text: &str, size: f32, family: FontFamily) -> f32 {
    ui.painter().layout_no_wrap(text.into(), FontId::new(size, family), Color32::PLACEHOLDER).size().x
}

/// One more (`up`) or one fewer: a square button with a plus or a minus, `label` its
/// name for who hears the window.
pub fn step(ui: &mut Ui, t: &Tokens, up: bool, label: &str, enabled: bool) -> Response {
    let sense = if enabled { Sense::click() } else { Sense::hover() };
    let (rect, response) = ui.allocate_exact_size(vec2(t.look.control, t.look.control), sense);
    let share = if enabled { 1.0 } else { 0.45 };
    let p = ui.painter();
    let ground = if enabled && response.hovered() { t.raised_strong } else { t.raised };
    t.look.knob.fill(p, rect, faded(ground, share));
    if !t.look.round {
        t.look.knob.line(p, rect, Stroke::new(t.look.line, faded(t.edge_strong, share)), StrokeKind::Inside);
    }
    let (c, line) = (rect.center(), Stroke::new(1.8, faded(t.ink, share)));
    p.line_segment([c - vec2(6.5, 0.0), c + vec2(6.5, 0.0)], line);
    if up {
        p.line_segment([c - vec2(0.0, 6.5), c + vec2(0.0, 6.5)], line);
    }
    focus_ring(ui, rect, &response, t, t.look.knob);
    response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, enabled, label));
    if enabled { response.on_hover_cursor(egui::CursorIcon::PointingHand) } else { response }
}

/// A sentence the user should not pass over, on the soft ground of what is wrong.
pub fn warning(ui: &mut Ui, t: &Tokens, text: &str) {
    boxed(ui, t, t.look.small, [t.bad_soft, t.bad_soft], Margin::symmetric(14, 12), false, |ui| {
        ui.set_width(ui.available_width());
        note(ui, RichText::new(text).size(t.look.label).color(t.bad));
    });
}

/// Choices side by side in one tray, as the shared segmented control: a grey
/// tray, the picked choice raised on it with a hairline. Returns the one
/// clicked. Laid out by hand, left to right, so the order holds inside a row
/// that fills from the right.
pub fn segments<T: Copy + PartialEq>(ui: &mut Ui, t: &Tokens, id: Id, items: &[(T, &str)], current: T) -> Option<T> {
    let (pad, gap) = (3.0, 2.0);
    let height = t.look.control_sm - 2.0 * pad;
    let galleys: Vec<_> = items
        .iter()
        .map(|(v, label)| {
            let here = *v == current;
            let font = FontId::new(t.look.label, if here { strong() } else { medium() });
            ui.painter().layout_no_wrap((*label).into(), font, if here { t.ink } else { t.dim })
        })
        .collect();
    let total = galleys.iter().map(|g| g.size().x + 24.0 + gap).sum::<f32>() - gap + 2.0 * pad;
    // More than the window is wide, they are picked from a list.
    if total > ui.clip_rect().width() - 2.0 * f32::from(tokens::PAGE) {
        return pick(ui, t, "", items, current);
    }
    let (tray, _) = ui.allocate_exact_size(vec2(total, t.look.control_sm), Sense::hover());
    t.look.knob.fill(ui.painter(), tray, t.raised);
    let inner = t.look.small;
    let mut x = tray.left() + pad;
    let mut chosen = None;
    for (i, ((value, label), g)) in items.iter().zip(galleys).enumerate() {
        let rect = Rect::from_min_size(pos2(x, tray.top() + pad), vec2(g.size().x + 24.0, height));
        x = rect.right() + gap;
        let here = *value == current;
        let r = ui.interact(rect, id.with(i), Sense::click());
        if here {
            inner.fill(ui.painter(), rect, t.picked);
            inner.line(ui.painter(), rect, Stroke::new(t.look.line, t.picked_edge), StrokeKind::Inside);
        } else if r.hovered() {
            inner.fill(ui.painter(), rect, t.raised);
        }
        let colour = if here { t.ink } else { t.dim };
        ui.painter().galley(rect.center() - g.size() / 2.0, g, colour);
        focus_ring(ui, rect, &r, t, t.look.small);
        r.widget_info(|| egui::WidgetInfo::selected(egui::Role::Tab, true, here, *label));
        if r.on_hover_cursor(egui::CursorIcon::PointingHand).clicked() && !here {
            chosen = Some(*value);
        }
    }
    chosen
}

/// A section's rows, as the shared list: a raised card with a hairline edge,
/// the rows inside it separated by hairlines (see [`divider`]). In a look that
/// holds its rows on a rail, that line down their left instead.
pub fn card<R>(ui: &mut Ui, t: &Tokens, add: impl FnOnce(&mut Ui) -> R) -> R {
    let rows = |ui: &mut Ui| {
        ui.set_width(ui.available_width());
        ui.spacing_mut().item_spacing.y = 0.0;
        add(ui)
    };
    let sides = |right: i8| Margin { left: t.look.card_x, right, top: 4, bottom: 4 };
    match t.look.hold {
        Hold::Card => boxed(ui, t, t.look.card, [t.surface, t.edge], sides(t.look.card_x), true, rows),
        Hold::Rail => {
            let shown = Frame::new().inner_margin(sides(0)).show(ui, rows);
            // Nothing to hold while a page is still being fetched.
            if shown.response.rect.height() > 24.0 {
                rail(ui, t, shown.response.rect);
            }
            shown.inner
        }
        Hold::Plain => Frame::new().inner_margin(Margin { left: 0, right: 0, top: 4, bottom: 4 }).show(ui, rows).inner,
    }
}

/// The line down the left of a section's rows, turned off at its foot.
fn rail(ui: &Ui, t: &Tokens, rows: Rect) {
    let (x, turn) = (rows.left() + 3.5, 10.0);
    let foot = rows.bottom() - 0.5;
    let points = vec![pos2(x, rows.top() - 12.0), pos2(x, foot - turn), pos2(x + turn, foot), pos2(x + 44.0, foot)];
    ui.painter().add(egui::Shape::line(points, Stroke::new(t.look.line, t.edge_strong)));
}

/// A box in the look's corners, `colours` its ground and its edge, around `add`;
/// `lifted` a hair off the page, as the shared raised card (`--elev-1`). Its
/// ground is laid under the content once its size is known.
pub fn boxed<R>(ui: &mut Ui, t: &Tokens, corner: Corner, [fill, edge]: [Color32; 2], margin: Margin, lifted: bool, add: impl FnOnce(&mut Ui) -> R) -> R {
    let under = ui.painter().add(egui::Shape::Noop);
    // The edge takes its room, as a frame's does.
    let sides = Margin { left: margin.left + 1, right: margin.right + 1, top: margin.top + 1, bottom: margin.bottom + 1 };
    let shown = Frame::new().inner_margin(sides).show(ui, add);
    let rect = shown.response.rect;
    let mut shapes = if lifted { shadow_shapes(rect, f32::from(corner.radius().nw), tokens::shadow(t, tokens::Casts::Card)) } else { Vec::new() };
    match corner {
        Corner::Round(_) => {
            shapes.push(egui::epaint::RectShape::new(rect, corner.radius(), fill, Stroke::new(t.look.line, edge), StrokeKind::Inside).into());
        }
        Corner::Cut(..) => {
            shapes.push(corner.filled(rect, fill));
            shapes.push(corner.lined(rect, Stroke::new(t.look.line, edge), StrokeKind::Inside));
        }
    }
    ui.painter().set(under, egui::Shape::Vec(shapes));
    shown.inner
}

/// A block of its own, as the shared card: raised, a hairline edge, its
/// content inset all round (the state, a first-run step).
pub fn panel<R>(ui: &mut Ui, t: &Tokens, add: impl FnOnce(&mut Ui) -> R) -> R {
    boxed(ui, t, t.look.card, [t.surface, t.edge], Margin::same(t.look.card_x), true, |ui| {
        ui.set_width(ui.available_width());
        add(ui)
    })
}

/// A notice to read before going on, as the shared warning banner
/// (`.nmt-banner[data-tone=warning]`): the soft yellow ground inside its line,
/// the catalogue's warning icon in the warning's ink, the content beside it.
pub fn banner<R>(ui: &mut Ui, t: &Tokens, add: impl FnOnce(&mut Ui) -> R) -> R {
    boxed(ui, t, t.look.card, [t.quiet_soft, t.quiet_line], Margin::same(16), false, |ui| {
        ui.set_width(ui.available_width());
        ui.horizontal_top(|ui| {
            ui.spacing_mut().item_spacing.x = 0.0;
            ui.vertical(|ui| {
                ui.add_space(1.0);
                super::logo::icon(ui, "triangle-alert", 20.0, t.quiet);
            });
            ui.add_space(12.0);
            ui.vertical(|ui| {
                ui.set_width(ui.available_width());
                add(ui)
            })
            .inner
        })
        .inner
    })
}

/// The height of a row `least` tall that holds a line of `family`: the letters of some
/// fonts need more.
pub fn tall(ui: &Ui, least: f32, size: f32, family: FontFamily) -> f32 {
    least.max(ui.fonts_mut(|f| f.row_height(&FontId::new(size, family))))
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
    // Cut at the control only: the letters of some fonts are taller than their row.
    l.set_clip_rect(left_rect.expand2(vec2(0.0, height / 2.0)).intersect(ui.clip_rect()));
    left(&mut l);
    out
}

/// Lines one under the other in the middle of a row's height, whatever they come to:
/// how tall they are is known once they are drawn, and they are drawn again when it was
/// another. Returns how tall they are.
pub fn centred(ui: &mut Ui, add: impl FnOnce(&mut Ui)) -> f32 {
    let id = ui.next_auto_id().with("centred");
    let at = ui.available_rect_before_wrap();
    let known = ui.data(|d| d.get_temp::<f32>(id));
    let top = at.top() + ((at.height() - known.unwrap_or(at.height())) / 2.0).max(0.0);
    let place = Rect::from_min_max(pos2(at.left(), top.round()), at.max);
    let mut lines = ui.new_child(UiBuilder::new().max_rect(place).layout(Layout::top_down(Align::Min)));
    lines.spacing_mut().item_spacing.y = 0.0;
    add(&mut lines);
    let drawn = lines.min_rect();
    if known.is_none_or(|k| (k - drawn.height()).abs() > 0.5) {
        ui.data_mut(|d| d.insert_temp(id, drawn.height()));
        ui.ctx().request_discard("the height of the lines is known now");
    }
    ui.advance_cursor_after_rect(drawn);
    drawn.height()
}

/// A hairline across the width, between rows.
pub fn divider(ui: &mut Ui, t: &Tokens) {
    let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), 1.0), Sense::hover());
    ui.painter().hline(rect.x_range(), rect.center().y, Stroke::new(t.look.line, t.edge));
}

/// A section's name over its card, as the shared section head.
pub fn section(ui: &mut Ui, t: &Tokens, text: &str) {
    ui.add_space(t.look.gap_card);
    let name = RichText::new(text).family(strong()).size(t.look.section).color(t.ink);
    match t.look.hold {
        Hold::Card | Hold::Plain => drop(ui.add(Label::new(name).selectable(false))),
        Hold::Rail => drop(ui.horizontal(|ui| {
            node(ui, t);
            ui.add(Label::new(name).selectable(false))
        })),
    }
    ui.add_space(12.0);
}

/// The mark a section's rail starts from, before its name.
pub fn node(ui: &mut Ui, t: &Tokens) {
    ui.spacing_mut().item_spacing.x = 0.0;
    let (rect, _) = ui.allocate_exact_size(vec2(f32::from(t.look.card_x), 24.0), Sense::hover());
    let mark = Rect::from_center_size(pos2(rect.left() + 3.5, rect.center().y), vec2(7.0, 7.0));
    ui.painter().rect_filled(mark, 0.0, t.seal);
}

/// How wide [`button`] draws `text`.
pub fn button_width(ui: &Ui, t: &Tokens, text: &str) -> f32 {
    let g = ui.painter().layout_no_wrap(text.into(), FontId::new(t.look.text, medium()), Color32::PLACEHOLDER);
    g.size().x + 2.0 * f32::from(t.look.card_x)
}

/// The two choices at the end of a banner: `main` (if there is one) last at the
/// row's right end, `other` before it, as the shared banner; one over the other
/// where a narrow window has no room for both in a row. Whether the main one was
/// pressed, or the other (`Some(false)`).
pub fn choices(ui: &mut Ui, t: &Tokens, main: Option<&str>, other: &str) -> Option<bool> {
    let mut chosen = None;
    let need = main.map_or(0.0, |m| button_width(ui, t, m) + tokens::GAP) + button_width(ui, t, other);
    let stacked = need > ui.available_width();
    let (tall, layout) =
        if stacked { (2.0 * t.look.control + tokens::GAP, Layout::top_down(Align::Max)) } else { (t.look.control, Layout::right_to_left(Align::Center)) };
    ui.allocate_ui_with_layout(vec2(ui.available_width(), tall), layout, |ui| {
        ui.spacing_mut().item_spacing = vec2(tokens::GAP, tokens::GAP);
        if main.is_some_and(|m| button(ui, t, m, true, true).clicked()) {
            chosen = Some(true);
        }
        if button(ui, t, other, false, true).clicked() {
            chosen = Some(false);
        }
    });
    chosen
}

/// Words that act when pressed, under a text: for a way on beside the buttons.
pub fn word_link(ui: &mut Ui, t: &Tokens, text: &str) -> Response {
    ui.add(Label::new(RichText::new(text).size(t.look.meta).color(t.seal_ink).underline()).sense(Sense::click()))
        .on_hover_cursor(egui::CursorIcon::PointingHand)
}

/// Whether what is drawn as `id` has stood long enough to be read: the second press of
/// a double click, meant for what stood there before, does not answer it or close it.
fn settled(ctx: &egui::Context, id: Id) -> bool {
    let (pass, now) = (ctx.cumulative_pass_nr(), ctx.input(|i| i.time));
    let before: Option<(u64, f64)> = ctx.data(|d| d.get_temp(id));
    let since = before.filter(|b| b.0 + 1 >= pass).map_or(now, |b| b.1);
    ctx.data_mut(|d| d.insert_temp(id, (pass, since)));
    now - since >= 0.5
}

/// A window over the page that asks one thing, as the shared dialog: `go` does it,
/// `keep`, Escape and a press beside it leave everything as it is. What was
/// answered (`true`: go), or `None` while it is open.
pub fn ask(ui: &Ui, t: &Tokens, id: Id, title: &str, body: &str, go: &str, keep: &str) -> Option<bool> {
    let width = (ui.ctx().content_rect().width() - 2.0 * f32::from(t.look.card_x)).min(420.0) - 2.0 * f32::from(t.look.card_x);
    let settled = settled(ui.ctx(), id.with("since"));
    let shown = egui::Modal::new(id.with("window")).frame(Frame::NONE).show(ui.ctx(), |ui| {
        boxed(ui, t, t.look.card, [t.surface, t.edge], Margin::same(t.look.card_x), false, |ui| {
            ui.set_width(width);
            ui.spacing_mut().item_spacing.y = 0.0;
            note(ui, RichText::new(title).family(strong()).size(t.look.section).color(t.ink));
            ui.add_space(tokens::GAP);
            note(ui, RichText::new(body).size(t.look.text).color(t.dim));
            ui.add_space(20.0);
            // One over the other where a narrow window has no room for both in a row.
            let stacked = button_width(ui, t, go) + tokens::GAP + button_width(ui, t, keep) > width;
            let (tall, layout) = if stacked {
                (2.0 * t.look.control + tokens::GAP, Layout::top_down(Align::Max))
            } else {
                (t.look.control, Layout::right_to_left(Align::Center))
            };
            ui.allocate_ui_with_layout(vec2(width, tall), layout, |ui| {
                ui.spacing_mut().item_spacing = vec2(tokens::GAP, tokens::GAP);
                let gone = danger_button(ui, t, go, true).clicked() && settled;
                let kept = button(ui, t, keep, false, true).clicked();
                if gone { Some(true) } else { kept.then_some(false) }
            })
            .inner
        })
    });
    shown.inner.or_else(|| (settled && shown.should_close()).then_some(false))
}

/// Text in one line, cut with an ellipsis when it does not fit.
pub fn line(ui: &mut Ui, text: impl Into<egui::WidgetText>) -> Response {
    ui.add(Label::new(text).truncate().selectable(false))
}

/// A sentence in one style that wraps rather than being cut (a note, an error).
pub fn note(ui: &mut Ui, text: RichText) -> Response {
    ui.add(Label::new(text).wrap().selectable(false))
}

/// Text that wraps, for explanations, as the shared row's description.
pub fn para(ui: &mut Ui, t: &Tokens, text: &str) {
    ui.add(Label::new(RichText::new(text).size(t.look.label).color(t.dim)).wrap().selectable(false));
}

/// The inline padding of a field's words, as the shared input's.
const FIELD_X: f32 = 14.0;

/// A text field (one line or several), `width` wide, as the shared input.
pub fn field(ui: &mut Ui, t: &Tokens, text: &mut String, hint: &str, width: f32, rows: usize) -> Response {
    // A short field is at least as wide as its hint, in every language
    // ("번호" and "Number" alike), so the hint is not cut while the window has room for it.
    let font = FontId::new(t.look.text, FontFamily::Proportional);
    let width = if hint.chars().count() > 24 {
        width
    } else {
        let hint = ui.fonts_mut(|f| f.layout_no_wrap(hint.into(), font.clone(), t.faint)).size().x + 2.0 * FIELD_X + 2.0;
        width.max(hint.min(ui.available_width()))
    };
    let edit = if rows > 1 { TextEdit::multiline(text).desired_rows(rows) } else { TextEdit::singleline(text) };
    let r = ui.add(dressed(edit, t, hint, font, width));
    // A long hint (a path) is cut in the field; the pointer shows it whole.
    if text.is_empty() && hint.chars().count() > 24 { r.on_hover_text_at_pointer(hint) } else { r }
}

/// A [`field`] with an identity of its own, for a page whose rows come and go: it goes on
/// being typed in whatever is drawn before it.
pub fn entry(ui: &mut Ui, t: &Tokens, id: Id, text: &mut String, hint: &str, width: f32, rows: usize) -> Response {
    let font = FontId::new(t.look.text, FontFamily::Proportional);
    let edit = if rows > 1 { TextEdit::multiline(text).desired_rows(rows) } else { TextEdit::singleline(text) };
    let r = ui.add(dressed(edit.id(id), t, hint, font, width));
    if text.is_empty() && hint.chars().count() > 24 { r.on_hover_text_at_pointer(hint) } else { r }
}

/// What every text field looks like.
fn dressed<'a>(edit: TextEdit<'a>, t: &Tokens, hint: &str, font: FontId, width: f32) -> TextEdit<'a> {
    edit.hint_text(RichText::new(hint).color(t.faint)).font(font).desired_width(width).margin(vec2(FIELD_X, 11.0)).min_size(vec2(width, t.look.control))
}

/// A [`field`] whose letters show as dots.
pub fn password(ui: &mut Ui, t: &Tokens, text: &mut String, hint: &str, width: f32) -> Response {
    let font = FontId::new(t.look.text, FontFamily::Proportional);
    ui.add(dressed(TextEdit::singleline(text).password(true), t, hint, font, width))
}

/// The light or dark switch, as the shared theme toggle: a sun in the light
/// theme, a moon in the dark, in a round button that greys when pointed at.
pub fn theme_switch(ui: &mut Ui, t: &Tokens, name: &str) -> Response {
    let (rect, response) = ui.allocate_exact_size(vec2(t.look.control_sm, t.look.control_sm), Sense::click());
    let p = ui.painter();
    let ground = if response.hovered() { lerp_colour(t.ground, t.ink, 0.08) } else { t.ground };
    if response.hovered() {
        if t.look.round {
            p.circle_filled(rect.center(), rect.width() / 2.0, ground);
        } else {
            t.look.small.fill(p, rect, ground);
        }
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
    focus_ring(ui, rect, &response, t, t.look.end(18));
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_question_takes_no_answer_in_its_first_half_second_each_time_it_opens() {
        let ctx = egui::Context::default();
        let at = |time: f64, open: bool| {
            let mut said = false;
            let input = egui::RawInput { time: Some(time), ..egui::RawInput::default() };
            ctx.run_ui(input, |ui| said = open && settled(ui.ctx(), Id::unique("asked"))).textures_delta.clear();
            said
        };
        // It opens, is drawn once more long after, closes, and opens again.
        let seen = [(1.0, true), (1.2, true), (9.0, true), (9.1, false), (9.2, true), (9.8, true)].map(|(t, open)| at(t, open));
        assert_eq!(seen, [false, false, true, false, false, true]);
    }
}
