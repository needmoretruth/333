//! How a piece of work goes, said where it was started, and a value that is
//! covered until it is asked for.

use super::super::logo;
use super::{Id, Margin, RichText, Ui, UiBuilder, boxed, copy, note, quiet_button, vec2};
use crate::ui::fonts::medium;
use crate::ui::tokens::{self, Tokens};
use egui::{Align, FontFamily, Layout, Sense};

/// How a piece of work goes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Work {
    /// It is being done.
    Running,
    /// It is done.
    Done,
    /// It was not done.
    Failed,
    /// Something to know before going on.
    Note,
}

/// The colours of a quiet button on a raised ground: in the ground's own it would not look
/// like one.
fn above(t: &Tokens) -> Tokens {
    Tokens { raised: t.surface, ..*t }
}

/// How a piece of work goes, right where it was started: what is being done, what was
/// done, or what went wrong and why, with a button for what to do next (`go`, empty
/// for none). Whether that was pressed. Every order that takes more than an instant
/// has one of these under it, and it goes once the next one is started.
pub fn stand(ui: &mut Ui, t: &Tokens, how: Work, title: &str, about: &str, go: &str) -> bool {
    let (icon, ink, colours) = match how {
        Work::Running => ("loader-circle", t.dim, [t.raised, t.edge]),
        Work::Done => ("circle-check", t.dot_good, [t.raised, t.edge]),
        Work::Failed => ("circle-alert", t.bad, [t.bad_soft, t.bad_soft]),
        Work::Note => ("info", t.dim, [t.raised, t.edge]),
    };
    let on = above(t);
    boxed(ui, t, t.look.knob, colours, Margin::symmetric(14, 12), false, |ui| {
        ui.set_width(ui.available_width());
        ui.spacing_mut().item_spacing = vec2(0.0, 0.0);
        // The button goes under the words where there is no room beside them.
        let wide = if go.is_empty() { 0.0 } else { super::text_width(ui, go, t.look.label, medium()) + 2.0 * super::SMALL_X + 12.0 };
        let beside = ui.available_width() - 32.0 - wide >= 200.0;
        let mut pressed = false;
        let whole = ui.available_width();
        ui.horizontal_top(|ui| {
            let (at, _) = ui.allocate_exact_size(vec2(20.0, 22.0), Sense::hover());
            if how == Work::Running {
                turning(ui, t, at.center());
            } else {
                let at = egui::Rect::from_center_size(at.center(), vec2(20.0, 20.0));
                logo::icon(&mut ui.new_child(UiBuilder::new().max_rect(at)), icon, 20.0, ink);
            }
            ui.add_space(12.0);
            ui.vertical(|ui| {
                ui.set_width(whole - 32.0 - if beside { wide } else { 0.0 });
                let colour = if how == Work::Failed { t.bad } else { t.ink };
                note(ui, RichText::new(title).family(medium()).size(t.look.text).color(colour));
                if !about.is_empty() {
                    ui.add_space(3.0);
                    note(ui, RichText::new(about).size(t.look.label).color(t.dim));
                }
                if !go.is_empty() && !beside {
                    ui.add_space(10.0);
                    pressed = quiet_button(ui, &on, go).clicked();
                }
            });
            if !go.is_empty() && beside {
                ui.with_layout(Layout::right_to_left(Align::Min), |ui| pressed |= quiet_button(ui, &on, go).clicked());
            }
        });
        pressed
    })
}

/// The same in one line, for a bar: how what its buttons do goes. `go`, underlined after
/// it, leads to what it speaks of (empty for none): whether the line was pressed.
pub fn stand_line(ui: &mut Ui, t: &Tokens, how: Work, text: &str, go: &str) -> bool {
    ui.spacing_mut().item_spacing.x = 10.0;
    let (at, _) = ui.allocate_exact_size(vec2(20.0, 20.0), Sense::hover());
    let ink = match how {
        Work::Failed => t.bad,
        _ => t.ink,
    };
    if how == Work::Running {
        turning(ui, t, at.center());
    } else {
        let (icon, colour) = match how {
            Work::Done => ("circle-check", t.dot_good),
            Work::Failed => ("circle-alert", t.bad),
            _ => ("info", t.dim),
        };
        logo::icon(&mut ui.new_child(UiBuilder::new().max_rect(at)), icon, 20.0, colour);
    }
    if go.is_empty() {
        note(ui, RichText::new(text).size(t.look.label).color(ink));
        return false;
    }
    let mut job = egui::text::LayoutJob::default();
    let format = egui::TextFormat { font_id: egui::FontId::new(t.look.label, FontFamily::Proportional), color: ink, ..Default::default() };
    if !text.is_empty() {
        job.append(&format!("{text} "), 0.0, format.clone());
    }
    job.append(go, 0.0, egui::TextFormat { underline: egui::Stroke::new(1.0, ink), ..format });
    let r = ui.add(egui::Label::new(job).wrap().selectable(false).sense(Sense::click())).on_hover_cursor(egui::CursorIcon::PointingHand);
    super::focus_ring(ui, r.rect.expand(3.0), &r, t, t.look.small);
    r.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, format!("{text} {go}").trim()));
    r.clicked()
}

/// A ring with a part of it lit, going round while something is being done.
fn turning(ui: &Ui, t: &Tokens, c: egui::Pos2) {
    let p = ui.painter();
    p.circle_stroke(c, 8.0, egui::Stroke::new(2.0, t.edge_strong));
    #[expect(clippy::cast_possible_truncation, reason = "an angle")]
    let from = if crate::motion::less() { 0.0 } else { (ui.input(|i| i.time) * 5.0 % std::f64::consts::TAU) as f32 };
    let arc = (0..=12_u8).map(|n| c + 8.0 * egui::Vec2::angled(from + f32::from(n) * 0.13)).collect();
    p.add(egui::Shape::line(arc, egui::Stroke::new(2.0, t.seal)));
    if !crate::motion::less() {
        ui.ctx().request_repaint_after(std::time::Duration::from_millis(33));
    }
}

/// The words of a covered value.
#[derive(Clone, Copy, Debug)]
pub struct Hidden<'a> {
    /// What the button that uncovers it says, and the one that covers it.
    pub show: &'a str,
    /// The one that covers it.
    pub hide: &'a str,
    /// The one that copies it, and what it says once it has.
    pub copy: (&'a str, &'a str),
}

/// A value that lets whoever reads it in (a backup, a key): covered until it is asked
/// for, then shown in full with a way to copy it. `value` is what there is to show, and
/// `None` until it was fetched. Whether it was asked for (`Some(true)`) or covered again.
pub fn secret(ui: &mut Ui, t: &Tokens, id: Id, value: Option<&str>, words: Hidden<'_>) -> Option<bool> {
    let open = ui.data(|d| d.get_temp::<bool>(id)).unwrap_or(false);
    let mut asked = None;
    let on = &above(t);
    boxed(ui, t, t.look.knob, [t.raised, t.edge], Margin::same(14), false, |ui| {
        ui.set_width(ui.available_width());
        ui.spacing_mut().item_spacing.y = 0.0;
        match value.filter(|_| open) {
            Some(v) => {
                let text = RichText::new(v).family(FontFamily::Monospace).size(t.look.text).color(t.ink);
                ui.add(egui::Label::new(text).wrap().selectable(true));
            }
            None if open => super::wait_run(ui, t),
            None => {
                let dots = RichText::new("•".repeat(28)).size(t.look.text).color(t.dim);
                super::line(ui, dots);
            }
        }
        ui.add_space(12.0);
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = tokens::GAP;
            if quiet_button(ui, on, if open { words.hide } else { words.show }).clicked() {
                asked = Some(!open);
                ui.data_mut(|d| d.insert_temp(id, !open));
            }
            if let Some(v) = value.filter(|_| open) {
                copy(ui, on, v, words.copy);
            }
        });
    });
    asked
}
