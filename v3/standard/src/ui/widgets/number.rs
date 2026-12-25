//! A number to type, and buttons that go on while they are held.

use crate::ui::fonts::strong;
use crate::ui::tokens::Tokens;
use egui::{Align, FontId, Id, Response, TextEdit, Ui, vec2};
use std::ops::RangeInclusive;

/// How wide the field of a number is.
const WIDE: f32 = 76.0;

/// A whole number within `most`, typed; what is no number in it stays as it was.
pub fn number(ui: &mut Ui, t: &Tokens, id: Id, label: &str, value: &mut u32, most: RangeInclusive<u32>) -> Response {
    let typing = ui.memory(|m| m.has_focus(id));
    let typed = ui.data(|d| d.get_temp::<String>(id)).filter(|_| typing);
    let mut text = typed.unwrap_or_else(|| value.to_string());
    let edit = TextEdit::singleline(&mut text)
        .id(id)
        .font(FontId::new(t.look.section + 2.0, strong()))
        .horizontal_align(Align::Center)
        .vertical_align(Align::Center)
        .desired_width(WIDE)
        .margin(vec2(6.0, 8.0))
        .min_size(vec2(WIDE, t.look.control));
    let r = ui.add_sized(vec2(WIDE, t.look.control), edit);
    if r.gained_focus() {
        let all = egui::text::CCursorRange::two(egui::text::CCursor::new(0), egui::text::CCursor::new(text.chars().count()));
        if let Some(mut s) = TextEdit::load_state(ui.ctx(), id) {
            s.cursor.set_char_range(Some(all));
            s.store(ui.ctx(), id);
        }
    }
    if r.changed() {
        text.retain(|c| c.is_ascii_digit());
        if let Ok(n) = text.parse::<u32>() {
            *value = n.clamp(*most.start(), *most.end());
            // Over the most it says the most at once.
            if n > *most.end() {
                text = value.to_string();
            }
        }
    }
    ui.data_mut(|d| d.insert_temp(id, text));
    r.widget_info(|| egui::WidgetInfo::labeled(egui::Role::TextInput, true, label));
    r
}

/// How many times a held button counts in this frame: once when pressed, and after a
/// moment again and again until it is let go.
pub fn held(ui: &Ui, r: &Response) -> u32 {
    /// Seconds until it goes on by itself, and between two.
    const FIRST: f64 = 0.45;
    const NEXT: f64 = 0.07;
    let id = r.id.with("held");
    let now = ui.input(|i| i.time);
    if !r.is_pointer_button_down_on() {
        let went = ui.data_mut(|d| d.remove_temp::<(f64, bool)>(id)).is_some_and(|x| x.1);
        return u32::from(r.clicked() && !went);
    }
    let (next, went) = ui.data(|d| d.get_temp::<(f64, bool)>(id)).unwrap_or((now + FIRST, false));
    let goes = now >= next;
    ui.data_mut(|d| d.insert_temp(id, if goes { (now + NEXT, true) } else { (next, went) }));
    ui.ctx().request_repaint_after(std::time::Duration::from_millis(30));
    u32::from(goes)
}
