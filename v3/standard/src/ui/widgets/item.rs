//! The row every list is made of, the ways down a side, the field that finds
//! things, the small button with an icon, and the name of a page.

use super::super::logo;
use super::{FIELD_X, Rect, RichText, focus_ring, note, small_ground, strong, switch};
use crate::ui::fonts::medium;
use crate::ui::tokens::{self, Tokens};
use egui::{Align, Color32, FontFamily, FontId, Galley, Id, Layout, Response, Sense, Stroke, StrokeKind, TextEdit, Ui, UiBuilder, pos2, vec2};
use std::sync::Arc;

/// The room between the parts of a row.
const GAP: f32 = 14.0;
/// The least room, in points, a row's words are set in beside its control: with less
/// the control goes under them.
const BESIDE: f32 = 190.0;
/// The room over and under the words of a row.
const PAD: f32 = 13.0;
/// The room of the tile an icon stands on.
const TILE: f32 = 36.0;
/// The room of the "i" after a name.
const MARK: f32 = 30.0;

/// One row of a list, for anything a person opens, switches or sets: an icon, a name,
/// a sentence under it, a value, and at its end an arrow ([`Item::open`]), a switch
/// ([`Item::switch`]) or a control of its own ([`Item::with`]). A row that leads
/// somewhere or switches takes the press anywhere on it. Rows go in a
/// [`card`](super::card) with a [`divider`](super::divider) between them.
#[derive(Clone, Copy)]
pub struct Item<'a> {
    title: &'a str,
    icon: &'a str,
    about: &'a str,
    value: &'a str,
    tone: Option<Color32>,
    bad: bool,
    keep: f32,
    mark: Option<&'a dyn Fn(&mut Ui)>,
}

/// Where the parts of a row were laid.
struct Laid {
    /// The row, and the ground its press lights.
    row: Rect,
    ground: Rect,
    /// The place of the control.
    end: Rect,
    under: egui::layers::ShapeIdx,
    /// Whether that place is under the words.
    below: bool,
}

/// The words of a row, set: how tall they are together, and how far down each stands.
struct Words {
    /// The room before them, which the icon takes.
    lead: f32,
    /// Whether the control goes under them, and the room it takes beside them.
    below: bool,
    kept: f32,
    tall: f32,
    title: Arc<Galley>,
    about: Option<(Arc<Galley>, f32)>,
    /// With no place of its own it stands at the end of the row.
    value: Option<(Arc<Galley>, Option<f32>)>,
}

impl<'a> Item<'a> {
    /// A row called `title`.
    #[must_use]
    pub const fn new(title: &'a str) -> Self {
        Self { title, icon: "", about: "", value: "", tone: None, bad: false, keep: 0.0, mark: None }
    }

    /// With the icon `name` before the name.
    #[must_use]
    pub const fn icon(mut self, name: &'a str) -> Self {
        self.icon = name;
        self
    }

    /// With a sentence under the name: only what the name cannot say.
    #[must_use]
    pub const fn about(mut self, text: &'a str) -> Self {
        self.about = text;
        self
    }

    /// With what it is set to now, or how much there is, before the end of the row.
    #[must_use]
    pub const fn value(mut self, text: &'a str) -> Self {
        self.value = text;
        self
    }

    /// The value in the colour of a state.
    #[must_use]
    pub const fn tone(mut self, colour: Color32) -> Self {
        self.tone = Some(colour);
        self
    }

    /// With at least this much room for its value, for one that changes by itself: the
    /// sentence beside it breaks alike whatever it says, and nothing under it moves.
    #[must_use]
    pub const fn keeps(mut self, room: f32) -> Self {
        self.keep = room;
        self
    }

    /// In red: for what cannot be undone.
    #[must_use]
    pub const fn bad(mut self) -> Self {
        self.bad = true;
        self
    }

    /// With what `mark` draws after the name (the "i" of the manual).
    #[must_use]
    pub const fn mark(mut self, mark: &'a dyn Fn(&mut Ui)) -> Self {
        self.mark = Some(mark);
        self
    }

    /// Sets the words of a row `whole` wide with `end` points kept for its control.
    fn words(&self, ui: &Ui, t: &Tokens, whole: f32, end: f32) -> Words {
        let lead = if self.icon.is_empty() { 0.0 } else { TILE + GAP };
        let small = FontId::new(t.look.label, FontFamily::Proportional);
        let name = FontId::new(t.look.text, medium());
        let ink = if self.bad { t.bad } else { t.ink };
        let kept = if end > 0.0 { end + GAP } else { 0.0 };
        let below = end > 80.0 && whole - lead - kept < BESIDE;
        let room = whole - lead - if below { 0.0 } else { kept };
        let mark = if self.mark.is_some() { MARK } else { 0.0 };
        let set = |text: &str, font: FontId, ink: Color32, wide: f32| (!text.is_empty()).then(|| ui.painter().layout(text.into(), font, ink, wide.max(60.0)));
        let value = set(self.value, small.clone(), self.tone.unwrap_or(t.dim), whole - lead);
        let value_wide = value.as_ref().map_or(0.0, |g| g.size().x.max(self.keep) + GAP);
        // The value stands beside the name while both have room, else under it.
        let name_wide = ui.painter().layout_no_wrap(self.title.into(), name.clone(), ink).size().x;
        let beside = value.as_ref().is_some_and(|g| g.rows.len() == 1) && value_wide + mark + name_wide.min(BESIDE) <= room;
        let wrap = (room - if beside { value_wide } else { 0.0 }).max(60.0);
        let title = ui.painter().layout(self.title.into(), name, ink, (wrap - mark).max(60.0));
        let about = set(self.about, small, t.dim, wrap);
        let mut tall = title.size().y;
        let mut stack = |g: &Option<Arc<Galley>>| {
            g.as_ref().map(|g| {
                let at = tall + 3.0;
                tall = at + g.size().y;
                at
            })
        };
        let about_at = stack(&about);
        let value_at = if beside { None } else { stack(&value) };
        Words { lead, below, kept: if below { 0.0 } else { kept }, tall, title, about: about.zip(about_at), value: value.map(|g| (g, value_at)) }
    }

    /// Lays the row out with `end` points kept for its control, and draws its words.
    fn lay(&self, ui: &mut Ui, t: &Tokens, end: egui::Vec2) -> Laid {
        let whole = ui.available_width();
        let w = self.words(ui, t, whole, end.x);
        let head = (w.tall + 2.0 * PAD).max(t.look.row).max(if w.below { 0.0 } else { end.y + 2.0 * PAD - 6.0 });
        let height = head + if w.below { t.look.control.max(end.y) + PAD - 2.0 } else { 0.0 };
        let (row, _) = ui.allocate_exact_size(vec2(whole, height), Sense::hover());
        let under = ui.painter().add(egui::Shape::Noop);
        let head = Rect::from_min_size(row.min, vec2(whole, head));
        let left = row.left() + w.lead;
        let top = head.center().y - w.tall / 2.0;
        let first = top + w.title.size().y / 2.0;
        if !self.icon.is_empty() {
            // In the middle of one line or two, by the name of a longer text.
            let y = if w.tall > 60.0 { top + TILE / 2.0 } else { head.center().y };
            let tile = Rect::from_center_size(pos2(row.left() + TILE / 2.0, y), vec2(TILE, TILE));
            t.look.small.fill(ui.painter(), tile, if self.bad { t.bad_soft } else { t.raised });
            let at = Rect::from_center_size(tile.center(), vec2(20.0, 20.0));
            logo::icon(&mut ui.new_child(UiBuilder::new().max_rect(at)), self.icon, 20.0, if self.bad { t.bad } else { t.ink });
        }
        if let Some(mark) = self.mark {
            let at = Rect::from_min_size(pos2(left + w.title.size().x + 8.0, first - 10.0), vec2(20.0, 20.0));
            mark(&mut ui.new_child(UiBuilder::new().max_rect(at).layout(Layout::left_to_right(Align::Center))));
        }
        let p = ui.painter();
        p.galley(pos2(left, top), w.title, t.ink);
        if let Some((g, y)) = w.about {
            p.galley(pos2(left, top + y), g, t.dim);
        }
        if let Some((g, y)) = w.value {
            let beside = pos2(row.right() - w.kept - g.size().x, head.center().y - g.size().y / 2.0);
            p.galley(y.map_or(beside, |y| pos2(left, top + y)), g, t.dim);
        }
        let end = if w.below {
            Rect::from_min_max(pos2(left, head.bottom() - 4.0), pos2(row.right(), row.bottom() - PAD + 2.0))
        } else {
            Rect::from_min_max(pos2(row.right() - end.x, head.top()), head.max)
        };
        // The light of a row reaches the card's edge, not only its words.
        let out = f32::from(t.look.card_x) - 6.0;
        let ground = row.expand2(vec2(if t.look.hold == crate::ui::look::Hold::Card { out } else { 6.0 }, -2.0));
        Laid { row, ground, end, under, below: w.below }
    }

    /// The press of the whole row, and its light.
    fn pressed(&self, ui: &Ui, t: &Tokens, laid: &Laid, id: Id) -> Response {
        let r = ui.interact(laid.row, id, Sense::click()).on_hover_cursor(egui::CursorIcon::PointingHand);
        if r.hovered() || r.has_focus() {
            ui.painter().set(laid.under, t.look.small.filled(laid.ground, t.raised));
        }
        focus_ring(ui, laid.ground, &r, t, t.look.small);
        r
    }

    /// A row that leads to a page: pressed anywhere, it opens it.
    pub fn open(self, ui: &mut Ui, t: &Tokens) -> bool {
        self.leads(ui, t, "chevron-right")
    }

    /// A row that leads out of the app (a site, a folder), or does what `icon` shows.
    pub fn leads(self, ui: &mut Ui, t: &Tokens, icon: &str) -> bool {
        let id = ui.next_auto_id().with(self.title);
        // The press goes under what `mark` draws, which has one of its own.
        let place = ui.cursor().min;
        let laid = self.lay(ui, t, vec2(18.0, 0.0));
        debug_assert!(place.y <= laid.row.top() + 0.5);
        let r = self.pressed(ui, t, &laid, id);
        let at = Rect::from_center_size(laid.end.center(), vec2(18.0, 18.0));
        logo::icon(&mut ui.new_child(UiBuilder::new().max_rect(at)), icon, 18.0, if r.hovered() { t.ink } else { t.faint });
        let said = [self.title, self.value].join(" ");
        r.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, said.trim()));
        r.clicked()
    }

    /// A row that opens what is under it, and closes it again: `open` is how it stands.
    /// Whether it was pressed.
    pub fn unfold(self, ui: &mut Ui, t: &Tokens, open: bool) -> bool {
        let id = ui.next_auto_id().with(self.title);
        let laid = self.lay(ui, t, vec2(18.0, 0.0));
        let r = self.pressed(ui, t, &laid, id);
        let at = Rect::from_center_size(laid.end.center(), vec2(18.0, 18.0));
        let ink = if open || r.hovered() { t.ink } else { t.faint };
        logo::icon(&mut ui.new_child(UiBuilder::new().max_rect(at)), if open { "chevron-up" } else { "chevron-down" }, 18.0, ink);
        let said = [self.title, self.value].join(" ");
        r.widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, true, open, said.trim()));
        r.clicked()
    }

    /// A row that is on or off: pressed anywhere, it asks to turn over.
    pub fn switch(self, ui: &mut Ui, t: &Tokens, id: Id, on: bool, enabled: bool) -> bool {
        let laid = self.lay(ui, t, vec2(48.0, 0.0));
        let row = enabled && {
            let r = ui.interact(laid.row, id.with("row"), Sense::CLICK).on_hover_cursor(egui::CursorIcon::PointingHand);
            if r.hovered() {
                ui.painter().set(laid.under, t.look.small.filled(laid.ground, t.raised));
            }
            r.clicked()
        };
        let mut end = ui.new_child(UiBuilder::new().max_rect(laid.end).layout(Layout::right_to_left(Align::Center)));
        switch(&mut end, t, id, on, enabled, self.title).clicked() || row
    }

    /// A row with a control of its own at the end, laid out from the right.
    pub fn with<R>(self, ui: &mut Ui, t: &Tokens, control: impl FnOnce(&mut Ui) -> R) -> R {
        let id = ui.next_auto_id().with(("item-end", self.title));
        let known: Option<egui::Vec2> = ui.data(|d| d.get_temp(id));
        let size = known.unwrap_or(vec2(120.0, 0.0));
        let laid = self.lay(ui, t, vec2(size.x.min(ui.available_width()), size.y));
        let side = if laid.below { Layout::left_to_right(Align::Center) } else { Layout::right_to_left(Align::Center) };
        // As tall as the control was: a centred layout fills the height it is given, and
        // the row would grow by its own padding each frame.
        let place = Rect::from_center_size(laid.end.center(), vec2(laid.end.width(), size.y.max(1.0)));
        let mut end = ui.new_child(UiBuilder::new().max_rect(place).layout(side));
        end.spacing_mut().item_spacing.x = tokens::GAP;
        let out = control(&mut end);
        let used = end.min_rect().size().ceil();
        if known.is_none_or(|k| (k - used).abs().max_elem() > 0.5) {
            ui.data_mut(|d| d.insert_temp(id, used));
            ui.ctx().request_discard("a row makes room for its control");
        }
        out
    }

    /// A row that only says something.
    pub fn show(self, ui: &mut Ui, t: &Tokens) {
        self.lay(ui, t, egui::Vec2::ZERO);
    }
}

/// One way down a side, for the menu and for a list of groups: an icon, a name and,
/// for the one that is open, a ground of its own. `waits` is how many things in it were
/// not seen yet. `height` 44 where a finger or an eye
/// is to find it, less in a low window.
pub fn way(ui: &mut Ui, t: &Tokens, icon: &str, name: &str, waits: usize, here: bool, height: f32) -> Response {
    let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), height), Sense::hover());
    let r = ui.interact(rect, Id::unique(("way", name, icon)), Sense::click()).on_hover_cursor(egui::CursorIcon::PointingHand);
    if here || r.hovered() {
        t.look.small.fill(ui.painter(), rect.shrink2(vec2(0.0, 1.0)), if here { t.raised_strong } else { t.raised });
    }
    let ink = if here || r.hovered() { t.ink } else { t.dim };
    let at = Rect::from_center_size(pos2(rect.left() + 22.0, rect.center().y), vec2(20.0, 20.0));
    logo::icon(&mut ui.new_child(UiBuilder::new().max_rect(at)), icon, 20.0, if here { t.seal } else { ink });
    let mut job = egui::text::LayoutJob::simple_singleline(name.into(), FontId::new(t.look.text, if here { strong() } else { medium() }), ink);
    let badge = if waits > 0 { badge(ui, t, pos2(rect.right() - 10.0, rect.center().y), waits) } else { 0.0 };
    job.wrap = egui::text::TextWrapping::truncate_at_width(rect.width() - 52.0 - badge);
    let g = ui.painter().layout_job(job);
    ui.painter().galley(pos2(rect.left() + 42.0, rect.center().y - g.size().y / 2.0), g, ink);
    focus_ring(ui, rect.shrink(2.0), &r, t, t.look.small);
    let said = if waits > 0 { format!("{name} {waits}") } else { name.to_string() };
    r.widget_info(|| egui::WidgetInfo::selected(egui::Role::Tab, true, here, &said));
    r
}

/// How many things wait, in the accent with its right end at `at`; how wide it is.
pub(crate) fn badge(ui: &Ui, t: &Tokens, at: egui::Pos2, waits: usize) -> f32 {
    let words = if waits > 99 { "99+".to_string() } else { waits.to_string() };
    let g = ui.painter().layout_no_wrap(words, FontId::new(12.0, strong()), t.on_seal);
    let size = vec2((g.size().x + 12.0).max(20.0), 20.0);
    let rect = Rect::from_min_size(pos2(at.x - size.x, at.y - size.y / 2.0), size);
    ui.painter().rect_filled(rect, if t.look.round { 10.0 } else { 0.0 }, t.seal);
    ui.painter().galley(rect.center() - g.size() / 2.0, g, t.on_seal);
    size.x + 8.0
}

/// A small square button that is only an icon, for what everyone knows by its sign
/// (back, close). `label` is what it is called, shown while it is pointed at.
pub fn icon_button(ui: &mut Ui, t: &Tokens, icon: &str, label: &str) -> Response {
    let size = t.look.control_sm + 4.0;
    let (rect, r) = ui.allocate_exact_size(vec2(size, size), Sense::click());
    small_ground(ui, t, rect, r.hovered());
    let at = Rect::from_center_size(rect.center(), vec2(20.0, 20.0));
    logo::icon(&mut ui.new_child(UiBuilder::new().max_rect(at)), icon, 20.0, t.ink);
    focus_ring(ui, rect, &r, t, t.look.small);
    r.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, label));
    r.on_hover_text(label).on_hover_cursor(egui::CursorIcon::PointingHand)
}

/// The name of a page, once at its top, smaller where it is long for the window, with
/// `keep` points left after it for what follows.
pub fn page_title(ui: &mut Ui, t: &Tokens, name: &str, keep: f32) {
    let size = if ui.ctx().content_rect().width() < 700.0 { 21.0 } else { 26.0 };
    let room = (ui.available_width() - keep).max(40.0);
    let wide = ui.painter().layout_no_wrap(name.into(), FontId::new(size, strong()), t.ink).size().x;
    let size = (size * (room / wide).min(1.0)).max(15.0);
    let mut job = egui::text::LayoutJob::simple_singleline(name.into(), FontId::new(size, strong()), t.ink);
    job.wrap = egui::text::TextWrapping::truncate_at_width(room);
    let g = ui.painter().layout_job(job);
    let r = ui.add(egui::Label::new(g).selectable(false));
    r.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Heading, true, name));
}

/// A field that finds things in a page or a list as it is typed in, with a cross that
/// empties it. `width` wide.
pub fn search(ui: &mut Ui, t: &Tokens, id: Id, text: &mut String, hint: &str, width: f32) -> Response {
    let height = t.look.control;
    let (rect, _) = ui.allocate_exact_size(vec2(width, height), Sense::hover());
    t.look.knob.fill(ui.painter(), rect, t.raised);
    let at = Rect::from_center_size(pos2(rect.left() + 20.0, rect.center().y), vec2(18.0, 18.0));
    logo::icon(&mut ui.new_child(UiBuilder::new().max_rect(at)), "search", 18.0, t.dim);
    let end = if text.is_empty() { FIELD_X } else { 40.0 };
    let inner = Rect::from_min_max(pos2(rect.left() + 38.0, rect.top()), pos2(rect.right() - end, rect.bottom()));
    let mut child = ui.new_child(UiBuilder::new().max_rect(inner).layout(Layout::left_to_right(Align::Center)));
    let edit = TextEdit::singleline(text)
        .id(id)
        .hint_text(RichText::new(hint).color(t.dim))
        .font(FontId::new(t.look.text, FontFamily::Proportional))
        .frame(egui::Frame::NONE)
        .margin(vec2(0.0, 0.0))
        .align(egui::Align2::LEFT_CENTER)
        .min_size(inner.size())
        .desired_width(inner.width());
    let mut r = child.add(edit);
    r.widget_info(|| egui::WidgetInfo::labeled(egui::Role::SearchInput, true, hint));
    // The room around the words is the field too.
    if ui.interact(rect, id.with("around"), Sense::CLICK).clicked() {
        r.request_focus();
    }
    let edge = if r.has_focus() { Stroke::new(2.0, t.ring) } else { Stroke::new(t.look.line, t.control) };
    t.look.knob.line(ui.painter(), rect, edge, StrokeKind::Inside);
    if !text.is_empty() {
        let at = Rect::from_center_size(pos2(rect.right() - 20.0, rect.center().y), vec2(28.0, 28.0));
        let x = ui.interact(at, id.with("clear"), Sense::CLICK).on_hover_cursor(egui::CursorIcon::PointingHand);
        let mut c = ui.new_child(UiBuilder::new().max_rect(Rect::from_center_size(at.center(), vec2(16.0, 16.0))));
        logo::icon(&mut c, "x", 16.0, if x.hovered() { t.ink } else { t.dim });
        if x.clicked() {
            text.clear();
            r.mark_changed();
            r.request_focus();
        }
    }
    r
}

/// The sentence where a list has nothing in it.
#[allow(dead_code, reason = "the lists of the pages made after this one")]
pub(crate) fn nothing(ui: &mut Ui, t: &Tokens, text: &str) {
    ui.add_space(PAD);
    note(ui, RichText::new(text).size(t.look.text).color(t.dim));
    ui.add_space(PAD);
}
