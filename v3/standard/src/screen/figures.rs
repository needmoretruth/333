//! The manual's pictures, drawn from the window's own colours so they sit in
//! both themes at any width. Each says in shapes what its words would take
//! longer to: who sees this computer's address, a prayer arriving and being
//! written down, what the record is, what a backup does.
//!
//! What moves does so for a few seconds after the picture comes into sight and
//! then rests on the whole of what it shows.

use super::Cx;
use crate::catalog::tr;
use crate::ui::fonts::{medium, strong};
use crate::ui::logo;
use crate::ui::tokens::{self, Tokens};
use egui::{Align2, Color32, CornerRadius, FontFamily, FontId, Id, Painter, Pos2, Rect, Response, Sense, Stroke, StrokeKind, Ui, UiBuilder};
use egui::{pos2, vec2};

/// The names a page may use (`figure:NAME`).
pub const FIGURES: [&str; 5] = ["who-sees", "prayer", "standing", "record", "backup"];

/// How long a picture moves, and how long one round of it takes, in seconds.
const MOVES: f64 = 8.0;
const ROUND: f64 = 2.0;
/// The widest a picture grows.
const WIDEST: f32 = 560.0;

/// Draws the picture `name`; `alt` says it to who cannot see it.
pub(super) fn draw(ui: &mut Ui, cx: &Cx<'_>, name: &str, alt: &str) {
    let width = ui.available_width().min(WIDEST);
    let height = match name {
        "who-sees" => 3.0 * ROW + 74.0,
        "prayer" => 214.0,
        "standing" => 104.0,
        "record" => 178.0,
        "backup" => 138.0,
        _ => return,
    };
    let (rect, r) = ui.allocate_exact_size(vec2(width, height), Sense::hover());
    r.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Image, true, alt));
    if !ui.is_rect_visible(rect) {
        return;
    }
    // Its own ground, a shade off what is around it in both places it stands.
    ui.painter().rect(rect, CornerRadius::same(tokens::RADIUS_CONTROL), cx.t.surface, Stroke::new(1.0, cx.t.edge), StrokeKind::Inside);
    match name {
        "who-sees" => who_sees(ui, cx, rect, &r),
        "prayer" => prayer(ui, cx, rect, &r),
        "standing" => standing(ui, cx, rect),
        "record" => record(ui, cx, rect),
        _ => backup(ui, cx, rect),
    }
}

/// How far the movement is, 0 to 1 over a round; 1 once it rests.
fn beat(ui: &Ui, r: &Response) -> f32 {
    let now = ui.input(|i| i.time);
    let id = Id::unique(("figure-since", r.id));
    let frame = ui.ctx().cumulative_frame_nr();
    // Out of sight for a while, it starts again when it comes back.
    let (since, _) = ui.data(|d| d.get_temp::<(f64, u64)>(id)).filter(|(_, seen)| seen + 3 > frame).unwrap_or((now, frame));
    ui.data_mut(|d| d.insert_temp(id, (since, frame)));
    let run = now - since;
    if run >= MOVES {
        return 1.0;
    }
    ui.ctx().request_repaint();
    #[expect(clippy::cast_possible_truncation, reason = "a share from 0 to 1")]
    let share = ((run % ROUND) / ROUND) as f32;
    share
}

fn write(p: &Painter, at: Pos2, to: Align2, text: &str, size: f32, family: FontFamily, ink: Color32) -> Rect {
    p.text(at, to, text, FontId::new(size, family), ink)
}

/// The catalogue's icon in a round of its own, as a stop on a line.
fn stop(ui: &mut Ui, t: &Tokens, at: Pos2, icon: &str, ink: Color32) {
    let size = 18.0;
    ui.painter().circle(at, 17.0, t.surface, Stroke::new(1.5, t.edge_strong));
    // A child of its own: a scope would move the page's cursor back up into the picture.
    let mut child = ui.new_child(UiBuilder::new().max_rect(Rect::from_center_size(at, vec2(size, size))));
    logo::icon(&mut child, icon, size, ink);
}

/// A computer: its screen and its foot, `on` with a light on it.
fn computer(p: &Painter, t: &Tokens, at: Pos2, on: Option<Color32>) {
    let screen = Rect::from_center_size(at - vec2(0.0, 3.0), vec2(38.0, 26.0));
    p.rect(screen, CornerRadius::same(5), t.surface, Stroke::new(1.8, t.ink), StrokeKind::Inside);
    p.line_segment([at + vec2(-9.0, 15.0), at + vec2(9.0, 15.0)], Stroke::new(1.8, t.ink));
    p.line_segment([at + vec2(0.0, 10.0), at + vec2(0.0, 15.0)], Stroke::new(1.8, t.ink));
    if let Some(c) = on {
        p.circle_filled(screen.center(), 4.5, c);
    }
}

/// The height of one way in [`who_sees`].
const ROW: f32 = 112.0;

/// The three ways, and on each how far this computer's own address goes (the
/// orange) and what the two who look on see.
fn who_sees(ui: &mut Ui, cx: &Cx<'_>, rect: Rect, r: &Response) {
    let (lang, t) = (cx.lang, cx.t);
    let go = beat(ui, r);
    let (left, right) = (rect.left() + 38.0, rect.right() - 38.0);
    for (i, (name, stops, provider, others)) in [
        ("way.direct", 0_u8, "fig.provider.direct", "fig.others.direct"),
        ("way.tor", 3, "fig.provider.tor", "fig.others.tor"),
        ("way.vpn", 1, "fig.provider.vpn", "fig.others.vpn"),
    ]
    .into_iter()
    .enumerate()
    {
        #[expect(clippy::cast_precision_loss, reason = "three rows")]
        let top = rect.top() + ROW * i as f32;
        if i > 0 {
            ui.painter().hline(rect.x_range(), top, Stroke::new(1.0, t.edge));
        }
        write(ui.painter(), pos2(rect.left() + 16.0, top + 12.0), Align2::LEFT_TOP, tr(lang, name), tokens::LABEL, strong(), t.ink);
        let y = top + 58.0;
        let span = right - left;
        // Where on the line its stops stand.
        let at = |k: u8| left + span * if stops == 1 { 0.5 } else { 0.34 + 0.16 * f32::from(k) };
        let shown = if stops == 0 { right } else { at(0) };
        ui.painter().hline(left..=right, y, Stroke::new(2.0, t.edge_strong));
        ui.painter().hline(left..=shown, y, Stroke::new(3.0, t.seal));
        let x = left + span * go;
        if go < 1.0 {
            ui.painter().circle_filled(pos2(x, y), 5.0, if x <= shown { t.seal } else { t.faint });
        }
        computer(ui.painter(), &t, pos2(left, y), Some(t.seal));
        computer(ui.painter(), &t, pos2(right, y), None);
        for k in 0..stops {
            stop(ui, &t, pos2(at(k), y), if stops == 1 { "shield" } else { "server" }, t.dim);
        }
        let low = top + ROW - 13.0;
        write(ui.painter(), pos2(rect.left() + 16.0, low), Align2::LEFT_BOTTOM, tr(lang, provider), tokens::META, FontFamily::Proportional, t.dim);
        let ink = if stops == 0 { t.seal_ink } else { t.ink };
        write(ui.painter(), pos2(rect.right() - 16.0, low), Align2::RIGHT_BOTTOM, tr(lang, others), tokens::META, medium(), ink);
    }
    // What the orange is, and whose words stand left and right.
    let top = rect.top() + 3.0 * ROW;
    ui.painter().hline(rect.x_range(), top, Stroke::new(1.0, t.edge));
    let key = top + 21.0;
    ui.painter().hline(rect.left() + 16.0..=rect.left() + 38.0, key, Stroke::new(3.0, t.seal));
    write(ui.painter(), pos2(rect.left() + 46.0, key), Align2::LEFT_CENTER, tr(lang, "fig.orange"), tokens::META, FontFamily::Proportional, t.dim);
    write(ui.painter(), pos2(rect.left() + 16.0, key + 26.0), Align2::LEFT_CENTER, tr(lang, "fig.sides"), tokens::META, FontFamily::Proportional, t.dim);
}

/// A row of squares, one a round: `full` says which hold a prayer, the last of
/// them drawn as strongly as `last` says.
fn squares(p: &Painter, t: &Tokens, at: Pos2, size: f32, full: &[bool], last: f32) {
    let mut x = at.x;
    for (i, on) in full.iter().enumerate() {
        let r = Rect::from_min_size(pos2(x, at.y - size / 2.0), vec2(size, size));
        p.rect(r, CornerRadius::same(3), t.raised, Stroke::new(1.0, t.edge), StrokeKind::Inside);
        if *on {
            let share = if i + 1 == full.len() { last } else { 1.0 };
            p.rect_filled(r, CornerRadius::same(3), t.seal.gamma_multiply(share));
        }
        x += size + 4.0;
    }
}

/// A prayer leaves this computer, and each that receives it writes it down.
fn prayer(ui: &mut Ui, cx: &Cx<'_>, rect: Rect, r: &Response) {
    let (lang, t) = (cx.lang, cx.t);
    let go = beat(ui, r);
    let fly = (go / 0.6).min(1.0);
    let down = if go >= 1.0 { 1.0 } else { ((go - 0.6) / 0.15).clamp(0.0, 1.0) };
    let p = ui.painter();
    let me = pos2(rect.left() + 50.0, rect.top() + 92.0);
    let other = rect.left() + rect.width() * 0.46;
    let past: [&[bool]; 3] = [&[true, true, true, false, true, true], &[true, true, true, true, true, true], &[false, true, true, true, true, true]];
    let size = ((rect.right() - other - 34.0 - 16.0) / 6.0 - 4.0).min(20.0);
    for (i, full) in past.iter().enumerate() {
        #[expect(clippy::cast_precision_loss, reason = "three rows")]
        let to = pos2(other, rect.top() + 34.0 + 58.0 * i as f32);
        p.line_segment([me, to], Stroke::new(1.5, t.edge_strong));
        if fly < 1.0 {
            p.circle_filled(me + (to - me) * fly, 5.0, t.seal);
        }
        computer(p, &t, to, None);
        squares(p, &t, pos2(to.x + 32.0, to.y), size, full, down);
    }
    computer(p, &t, me, Some(t.seal));
    write(p, me + vec2(0.0, 26.0), Align2::CENTER_TOP, tr(lang, "fig.me"), tokens::META, medium(), t.ink);
    p.hline(rect.x_range(), rect.bottom() - 34.0, Stroke::new(1.0, t.edge));
    write(p, pos2(rect.left() + 16.0, rect.bottom() - 17.0), Align2::LEFT_CENTER, tr(lang, "fig.square"), tokens::META, FontFamily::Proportional, t.dim);
}

/// The last 333 rounds as a bar, and the two thirds that make a believer.
fn standing(ui: &Ui, cx: &Cx<'_>, rect: Rect) {
    let (lang, t) = (cx.lang, cx.t);
    let p = ui.painter();
    let bar = Rect::from_min_max(pos2(rect.left() + 16.0, rect.top() + 44.0), pos2(rect.right() - 16.0, rect.top() + 62.0));
    p.rect_filled(bar, CornerRadius::same(6), t.raised_strong);
    p.rect_filled(bar.with_max_x(bar.left() + bar.width() * 0.8), CornerRadius::same(6), t.seal);
    let mark = bar.left() + bar.width() * 2.0 / 3.0;
    p.vline(mark, bar.top() - 8.0..=bar.bottom() + 8.0, Stroke::new(2.0, t.ink));
    write(p, pos2(mark, bar.top() - 12.0), Align2::CENTER_BOTTOM, tr(lang, "fig.two_thirds"), tokens::META, medium(), t.ink);
    write(p, pos2(bar.left(), bar.bottom() + 12.0), Align2::LEFT_TOP, tr(lang, "fig.prayed"), tokens::META, FontFamily::Proportional, t.dim);
    write(p, pos2(bar.right(), bar.bottom() + 12.0), Align2::RIGHT_TOP, tr(lang, "fig.window"), tokens::META, FontFamily::Proportional, t.dim);
}

/// The record: a row a name, a square a round.
fn record(ui: &Ui, cx: &Cx<'_>, rect: Rect) {
    let (lang, t) = (cx.lang, cx.t);
    let p = ui.painter();
    // Names of the shape real ones have, and when each was on: (from, to, the rounds missed).
    let rows: [(&str, u8, u8, &[u8]); 4] = [("3331qk7…", 0, 24, &[5]), ("3331w9d…", 3, 24, &[11, 12]), ("3331zt4…", 0, 14, &[]), ("3331m2x…", 9, 24, &[16])];
    let from = rect.left() + 88.0;
    let step = (rect.right() - 16.0 - from) / 24.0;
    let size = step - 2.5;
    for (i, (name, a, z, missed)) in rows.iter().enumerate() {
        #[expect(clippy::cast_precision_loss, reason = "four rows")]
        let y = rect.top() + 30.0 + 27.0 * i as f32;
        write(p, pos2(rect.left() + 16.0, y), Align2::LEFT_CENTER, name, 12.0, FontFamily::Monospace, t.dim);
        for k in 0..24_u8 {
            let r = Rect::from_min_size(pos2(from + step * f32::from(k), y - 8.0), vec2(size, 16.0));
            let on = k >= *a && k < *z && !missed.contains(&k);
            p.rect_filled(r, CornerRadius::same(2), if on { t.seal } else { t.raised_strong });
        }
    }
    let low = rect.bottom() - 40.0;
    write(p, pos2(from, low), Align2::LEFT_TOP, tr(lang, "fig.old"), tokens::META, FontFamily::Proportional, t.dim);
    write(p, pos2(rect.right() - 16.0, low), Align2::RIGHT_TOP, tr(lang, "fig.recent"), tokens::META, FontFamily::Proportional, t.dim);
    write(p, pos2(rect.left() + 16.0, low), Align2::LEFT_TOP, tr(lang, "fig.name"), tokens::META, FontFamily::Proportional, t.dim);
}

/// The name on a computer that broke, the code, the same name on a new one.
fn backup(ui: &mut Ui, cx: &Cx<'_>, rect: Rect) {
    let (lang, t) = (cx.lang, cx.t);
    let y = rect.top() + 46.0;
    let (a, z) = (pos2(rect.left() + 56.0, y), pos2(rect.right() - 56.0, y));
    let p = ui.painter().clone();
    p.hline(a.x + 30.0..=z.x - 34.0, y, Stroke::new(2.0, t.seal));
    p.line_segment([pos2(z.x - 42.0, y - 7.0), pos2(z.x - 34.0, y)], Stroke::new(2.0, t.seal));
    p.line_segment([pos2(z.x - 42.0, y + 7.0), pos2(z.x - 34.0, y)], Stroke::new(2.0, t.seal));
    computer(&p, &t, a, None);
    let c = a - vec2(0.0, 3.0);
    for d in [vec2(6.0, 6.0), vec2(6.0, -6.0)] {
        p.line_segment([c - d, c + d], Stroke::new(2.0, t.bad));
    }
    computer(&p, &t, z, Some(t.seal));
    // The code as something held in the hand, between the two.
    let g = p.layout_no_wrap("333backup1 …".into(), FontId::new(12.0, FontFamily::Monospace), t.ink);
    let card = Rect::from_center_size(pos2(rect.center().x, y), g.size() + vec2(20.0, 16.0));
    p.rect(card, CornerRadius::same(tokens::RADIUS_SM), t.surface, Stroke::new(1.5, t.seal), StrokeKind::Inside);
    p.galley(card.center() - g.size() / 2.0, g, t.ink);
    for (at, words) in [(a, "fig.broken"), (z, "fig.new")] {
        write(&p, pos2(at.x, y + 26.0), Align2::CENTER_TOP, tr(lang, words), tokens::META, medium(), t.ink);
        write(&p, pos2(at.x, y + 48.0), Align2::CENTER_TOP, "3331qk7…", 12.0, FontFamily::Monospace, t.dim);
    }
}
