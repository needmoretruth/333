//! The letters: whom this node writes with at the left, the letters with one of them
//! at the right, or one at a time in a narrow window; the posts to everyone
//! ([`posts`]) and the choices ([`set`]). What others wrote stands in its own box in
//! its writer's words, never as the app's, and nothing in it can be pressed.

mod files;
mod posts;
mod set;
mod talk;

use super::Cx;
use super::pages::{self, Page};
use crate::catalog::{Lang, count, name_fault, say, tr};
use crate::clock;
use crate::letters::{Inside, MODULE, Talk, View};
use crate::link::{Node, Order};
use crate::ui::fonts::{medium, strong};
use crate::ui::logo;
use crate::ui::look::{Heads, Hold};
use crate::ui::tokens::{self, Tokens};
use crate::ui::widgets::{self, button, para, quiet_button};
use egui::text::{LayoutJob, TextWrapping};
use egui::{Align, Color32, FontFamily, FontId, Id, Key, Layout, Modifiers, Rect, ScrollArea, Sense, Stroke, Ui, UiBuilder, pos2, vec2};
pub(super) use files::{folder, free};
use n333_wire::NameFault;
use std::collections::{HashMap, HashSet};
use std::sync::{Arc, Mutex, PoisonError};

/// The widest this page grows: two panes side by side.
pub(super) const WIDTH: f32 = 1080.0;

/// From this width on the list and what is open stand side by side.
const BESIDE: f32 = 700.0;

/// How wide the list is beside what is open.
const LIST: f32 = 290.0;

/// What is open beside the list, or over it.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
enum Open {
    #[default]
    Nothing,
    /// The letters with this name.
    Talk(String),
    /// Whom to write to.
    New,
    /// The choices.
    Set,
}

/// What a request asked for, for what is done when its answer comes.
#[derive(Clone, Debug, PartialEq, Eq)]
enum For {
    Words(String),
    File(String),
    Post,
    Save(std::path::PathBuf),
    Call,
    Choice,
    /// The letters into a file (`true`), or out of one.
    Moved(bool),
}

/// A thing asked once more before it is done.
#[derive(Clone, Debug, PartialEq, Eq)]
enum Sure {
    Block(String),
    Delete(u64),
}

/// What the page keeps between frames.
#[derive(Default)]
struct Desk {
    everyone: bool,
    open: Open,
    /// Whether the list is folded away under what is open.
    narrow: bool,
    /// Whether no computer that carries letters is connected ([`View::alone`]).
    alone: bool,
    strangers: bool,
    to: String,
    drafts: HashMap<String, String>,
    /// The file to send with the next letter, by whom it is for.
    file: HashMap<String, String>,
    post: String,
    writing: bool,
    waits: Vec<(u64, For)>,
    trouble: Option<String>,
    /// What came of the last export or import.
    moved: Option<String>,
    /// Files saved: the letter they were in, by its number, and where they are.
    saved: HashMap<u64, std::path::PathBuf>,
    whole: HashSet<u64>,
    earlier: usize,
    acts: Option<u64>,
    /// Whether what can be done about the open name shows, where it is behind a mark.
    about: bool,
    word: Option<String>,
    sure: Option<Sure>,
    /// Letters already told to be read, so it is said once.
    read: HashSet<u64>,
    focus: bool,
}

impl Desk {
    fn open(&mut self, open: Open) {
        if self.open != open {
            (self.trouble, self.word, self.acts, self.about, self.earlier) = (None, None, None, false, 0);
        }
        self.focus = matches!(open, Open::Talk(_) | Open::New);
        self.open = open;
    }

    fn waits(&self, what: &For) -> bool {
        self.waits.iter().any(|(_, w)| w == what)
    }
}

fn desk(ui: &Ui) -> Arc<Mutex<Desk>> {
    ui.data_mut(|d| Arc::clone(d.get_temp_mut_or_default(Id::unique("letters-desk"))))
}

fn with<R>(ui: &Ui, f: impl FnOnce(&mut Desk) -> R) -> R {
    f(&mut desk(ui).lock().unwrap_or_else(PoisonError::into_inner))
}

/// Whether letters are on here.
pub(super) fn on(cx: &Cx<'_>) -> bool {
    let wanted = cx.snap.pending.iter().find(|(n, _)| n == MODULE).map(|(_, on)| *on);
    cx.has("letters") && cx.snap.installed.iter().any(|(n, _)| n == MODULE) && wanted.unwrap_or_else(|| !cx.snap.off.iter().any(|n| n == MODULE))
}

/// The way's name in the menu, with how many letters are not read yet.
pub(super) fn way(cx: &Cx<'_>) -> String {
    let (known, others) = cx.letters.view().unread();
    match known + others {
        0 => tr(cx.lang, "letters.title").into(),
        n => say(cx.lang, "letters.title.unread", &[&count(cx.lang, n as u64)]),
    }
}

/// What the first screen says of letters not read yet.
pub(super) fn came(cx: &Cx<'_>) -> Option<String> {
    let (known, others) = if on(cx) { cx.letters.view().unread() } else { (0, 0) };
    let n = known + others;
    (n > 0).then(|| say(cx.lang, "letters.came", &[&count(cx.lang, n as u64)]))
}

/// Opens the letters with `name`, or whom to write to when it is empty.
pub(super) fn write_to(ui: &Ui, cx: &mut Cx<'_>, name: &str) {
    with(ui, |d| {
        d.everyone = false;
        d.open(if name.is_empty() { Open::New } else { Open::Talk(name.into()) });
    });
    pages::go(ui, cx, Page::Letters);
}

/// Whether what is open stands over the list: back leads to the list.
pub(super) fn deep(ui: &Ui) -> bool {
    with(ui, |d| d.narrow && d.open != Open::Nothing)
}

/// Closes what stands over the list; whether something did.
pub(super) fn close(ui: &Ui) -> bool {
    let was = deep(ui);
    if was {
        with(ui, |d| d.open(Open::Nothing));
        pages::to_top(ui);
    }
    was
}

/// Whether a file dropped on the window is for a letter.
pub(super) fn takes(ui: &Ui, cx: &Cx<'_>) -> bool {
    on(cx) && pages::open_now(ui.ctx()) == Page::Letters && with(ui, |d| !d.everyone && matches!(d.open, Open::Talk(_)))
}

/// A name as this node's user knows it: what they call it, else the name itself, cut
/// in its middle; and the letters it is set in.
fn called(view: &View, name: &str) -> (String, FontFamily) {
    view.called(name).map_or_else(|| (super::home::short(name), FontFamily::Monospace), |w| (w.into(), medium()))
}

/// Whether `name` is a believer by this node's record, else what the letters' module
/// said. `None` for a name neither has heard of: it may have come this round.
fn believes(cx: &Cx<'_>, name: &str, said: bool) -> Option<bool> {
    cx.snap.status.as_ref().and_then(|s| s.names.iter().find(|n| n.id == name)).map(|n| n.believer).or_else(|| said.then_some(true))
}

fn own(cx: &Cx<'_>, name: &str) -> bool {
    cx.snap.status.iter().flat_map(|s| s.names.iter()).any(|n| n.own && n.id == name)
}

/// `text` in one line of at most `wide` points.
fn cut(ui: &Ui, text: &str, font: FontId, colour: Color32, wide: f32) -> Arc<egui::Galley> {
    let text: String = text.chars().take(160).map(|c| if c == '\n' { ' ' } else { c }).collect();
    let mut job = LayoutJob::simple_singleline(text, font, colour);
    job.wrap = TextWrapping::truncate_at_width(wide.max(8.0));
    ui.painter().layout_job(job)
}

/// What came of the requests, put where it belongs.
fn answers(cx: &Cx<'_>, d: &mut Desk) {
    let waits = std::mem::take(&mut d.waits);
    for (ticket, what) in waits {
        match (cx.letters.answer(ticket), what) {
            (None, what) => d.waits.push((ticket, what)),
            (Some(Ok(_)), For::Words(name)) => drop(d.drafts.remove(&name)),
            (Some(Ok(_)), For::File(name)) => drop(d.file.remove(&name)),
            (Some(Ok(_)), For::Post) => (d.post, d.writing) = (String::new(), false),
            (Some(Ok(_)), For::Call) => d.word = None,
            (Some(Ok(said)), For::Moved(out)) => d.moved = Some(moved(cx, out, &said)),
            (Some(Ok(_)), For::Save(_) | For::Choice) => {}
            (Some(Err(why)), what) => {
                if let For::Save(path) = &what {
                    d.saved.retain(|_, p| p != path);
                }
                d.trouble = Some(why_not(cx, &why));
            }
        }
    }
}

/// What came of writing the letters into a file (`out`), or reading them from one.
fn moved(cx: &Cx<'_>, out: bool, said: &str) -> String {
    let n: Vec<u64> = said.split_whitespace().filter_map(|w| w.parse().ok()).collect();
    let n: Vec<String> = n.into_iter().map(|n| count(cx.lang, n)).collect();
    let n: Vec<&str> = n.iter().map(String::as_str).collect();
    say(cx.lang, if out { "letters.export.done" } else { "letters.import.done" }, &n)
}

/// Why the module did not do it, as a person reads it.
fn why_not(cx: &Cx<'_>, why: &str) -> String {
    let lang = cx.lang;
    let known = [
        ("off", "letters.no.off"),
        ("that name is blocked", "letters.no.blocked"),
        ("no such name", "letters.no.name"),
        ("this name has no card", "letters.no.card"),
        ("no room", "letters.no.room"),
    ];
    if let Some(most) = why.strip_prefix("too long: at most ").and_then(|r| r.split(' ').next()?.parse().ok()) {
        return say(lang, "letters.no.long", &[&crate::catalog::bytes(lang, most)]);
    }
    known.iter().find(|(start, _)| why.starts_with(start)).map_or_else(|| say(lang, "letters.no.other", &[why]), |(_, key)| tr(lang, key).into())
}

/// The page.
pub(super) fn show(ui: &mut Ui, cx: &mut Cx<'_>) {
    let desk = desk(ui);
    let mut desk = desk.lock().unwrap_or_else(PoisonError::into_inner);
    let d = &mut *desk;
    let view = cx.letters.view();
    answers(cx, d);
    if !view.on && !resting(ui, cx, &view) {
        return;
    }
    let whole = ui.available_width();
    d.narrow = whole < BESIDE;
    if cx.t.look.heads != Heads::Card && !(d.narrow && d.open != Open::Nothing) {
        ui.add_space(14.0);
    }
    sure(ui, cx, d);
    if d.everyone && d.narrow && d.open != Open::Nothing {
        d.open(Open::Nothing);
    }
    // As tall as the window has room for under what is above, so the page itself
    // stands still and what is in it scrolls.
    let above = ui.cursor().top() - ui.min_rect().top();
    let foot = cx.t.look.gap_card + 10.0;
    let tall = ui.clip_rect().height() - super::chrome::header_height(cx) - above - foot;
    if d.narrow {
        if let Open::Nothing = d.open {
            tabs(ui, cx, d);
            if d.everyone {
                posts::show(ui, cx, d, &view, None);
            } else {
                list(ui, cx, d, &view);
            }
        } else {
            let (rect, _) = ui.allocate_exact_size(vec2(whole, tall.max(300.0)), Sense::hover());
            let mut inner = ui.new_child(UiBuilder::new().max_rect(rect).layout(Layout::top_down(Align::Min)));
            inner.spacing_mut().item_spacing.y = 0.0;
            opened(&mut inner, cx, d, &view);
        }
        return;
    }
    beside(ui, cx, d, &view, vec2(whole, tall.max(380.0)));
}

/// The list, and at its right what is open of it.
fn beside(ui: &mut Ui, cx: &mut Cx<'_>, d: &mut Desk, view: &View, size: egui::Vec2) {
    let (rect, _) = ui.allocate_exact_size(size, Sense::hover());
    let mut left = ui.new_child(UiBuilder::new().max_rect(rect.with_max_x(rect.left() + LIST)).layout(Layout::top_down(Align::Min)));
    left.spacing_mut().item_spacing.y = 0.0;
    tabs(&mut left, cx, d);
    let foot = cx.t.look.control_sm + 6.0;
    let listed = left.available_height() - foot;
    ScrollArea::vertical().id_salt("letters-list").max_height(listed).auto_shrink(false).show(&mut left, |ui| {
        ui.spacing_mut().item_spacing.y = 0.0;
        list(ui, cx, d, view);
    });
    let t = cx.t;
    let right = rect.with_min_x(rect.left() + LIST + 24.0);
    if t.look.hold == Hold::Card {
        t.look.card.fill(ui.painter(), right, t.surface);
        t.look.card.line(ui.painter(), right, Stroke::new(t.look.line, t.edge), egui::StrokeKind::Inside);
    } else {
        ui.painter().vline(right.left() - 12.0, right.y_range(), Stroke::new(t.look.line, t.edge));
    }
    let pad = if t.look.hold == Hold::Card { vec2(f32::from(t.look.card_x), 14.0) } else { vec2(12.0, 0.0) };
    let mut inner = ui.new_child(UiBuilder::new().max_rect(right.shrink2(pad)).layout(Layout::top_down(Align::Min)));
    inner.spacing_mut().item_spacing.y = 0.0;
    if d.everyone && d.open == Open::Nothing {
        let room = inner.available_height();
        posts::show(&mut inner, cx, d, view, Some(room));
    } else {
        opened(&mut inner, cx, d, view);
    }
}

/// What the page says while the module does not answer; whether what it said last can
/// be read all the same.
fn resting(ui: &mut Ui, cx: &mut Cx<'_>, view: &View) -> bool {
    let (lang, t) = (cx.lang, cx.t);
    let off = matches!(cx.snap.node, Node::Stopped | Node::Failed(_));
    if off {
        let (said, start) = (tr(lang, "letters.off"), tr(lang, "letters.off.start"));
        let pressed = widgets::boxed(ui, &t, t.look.card, [t.surface, t.edge_strong], egui::Margin::symmetric(14, 12), false, |ui| {
            ui.set_width(ui.available_width());
            if ui.available_width() > 520.0 {
                widgets::row(ui, t.look.control, |ui| para(ui, &t, said), |ui| button(ui, &t, start, true, true).clicked())
            } else {
                para(ui, &t, said);
                ui.add_space(tokens::GAP);
                button(ui, &t, start, true, true).clicked()
            }
        });
        if pressed {
            cx.orders.push(Order::Start);
        }
        ui.add_space(14.0);
    } else {
        para(ui, &t, tr(lang, "letters.starting"));
        ui.add_space(10.0);
        ui.scope(|ui| {
            ui.set_max_width(220.0);
            widgets::wait_run(ui, &t);
        });
        ui.add_space(14.0);
    }
    super::modules::problems(ui, cx, MODULE);
    !view.talks.is_empty() || !view.posts.is_empty()
}

/// The two kinds of writing, and what writes one.
fn tabs(ui: &mut Ui, cx: &Cx<'_>, d: &mut Desk) {
    let (lang, t) = (cx.lang, cx.t);
    let items = [(false, tr(lang, "letters.mine")), (true, tr(lang, "letters.everyone"))];
    if let Some(everyone) = widgets::segments(ui, &t, Id::unique("letters-kind"), &items, d.everyone) {
        d.everyone = everyone;
        d.open(Open::Nothing);
    }
    ui.add_space(14.0);
    if d.everyone && !d.narrow {
        return;
    }
    if !d.everyone {
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = tokens::GAP;
            if button(ui, &t, tr(lang, "letters.write"), true, true).clicked() {
                d.open(Open::New);
            }
            if quiet_button(ui, &t, tr(lang, "letters.set")).clicked() {
                d.open(Open::Set);
            }
        });
        ui.add_space(10.0);
    }
}

/// The names written with, the latest first; those nobody said yes to yet apart.
fn list(ui: &mut Ui, cx: &Cx<'_>, d: &mut Desk, view: &View) {
    let (lang, t) = (cx.lang, cx.t);
    if d.everyone {
        para(ui, &t, tr(lang, "letters.everyone.about"));
        ui.add_space(12.0);
        ui.horizontal(|ui| {
            if button(ui, &t, tr(lang, "letters.post"), true, !d.writing).clicked() {
                (d.writing, d.focus, d.open) = (true, true, Open::Nothing);
            }
        });
        return;
    }
    let new: Vec<&Talk> = view.talks.iter().filter(|k| k.stranger).collect();
    if !new.is_empty() {
        let unread = new.iter().map(|k| k.unread).sum();
        let shown = d.strangers;
        let r = row(ui, (lang, &t), false, unread, |ui, rect, colour| {
            let g = cut(ui, tr(lang, "letters.new"), FontId::new(t.look.text, medium()), t.ink, rect.width() - 40.0);
            let about =
                cut(ui, &say(lang, "letters.new.from", &[&count(lang, new.len() as u64)]), FontId::proportional(t.look.meta), colour, rect.width() - 40.0);
            two(ui, rect, g, about, t.ink, colour);
        });
        r.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, format!("{} {}", tr(lang, "letters.new"), new.len())));
        if r.clicked() {
            d.strangers = !shown;
        }
        if d.strangers {
            for k in &new {
                entry(ui, cx, d, view, k, 14.0);
            }
        }
        widgets::divider(ui, &t);
        ui.add_space(4.0);
    }
    for k in view.talks.iter().filter(|k| !k.stranger) {
        entry(ui, cx, d, view, k, 0.0);
    }
    if view.talks.is_empty() {
        ui.add_space(6.0);
        para(ui, &t, tr(lang, "letters.none"));
    }
    // Once there is something to be told of, asked once.
    if view.figures.word("tell") == "ask" && view.talks.iter().any(|k| k.letters.iter().any(|l| !l.out)) {
        ask(ui, cx);
    }
}

/// Whether to tell of new letters on the desktop.
fn ask(ui: &mut Ui, cx: &Cx<'_>) {
    let (lang, t) = (cx.lang, cx.t);
    ui.add_space(14.0);
    widgets::boxed(ui, &t, t.look.card, [t.raised, t.edge], egui::Margin::symmetric(12, 10), false, |ui| {
        ui.set_width(ui.available_width());
        widgets::note(ui, egui::RichText::new(tr(lang, "letters.tell.ask")).size(t.look.label).color(t.ink));
        flush(ui, |ui| {
            for (key, value) in [("letters.tell.yes", "came"), ("letters.tell.no", "off")] {
                if quiet_button(ui, &t, tr(lang, key)).clicked() {
                    cx.letters.tell(&format!("set tell {value}"));
                }
            }
        });
    });
}

/// Buttons without a ground in a row, the first one's words in line with what stands
/// above. Only the pointer's mark on it reaches past that line, never the layout.
fn flush(ui: &mut Ui, add: impl FnOnce(&mut Ui)) {
    let (from, wide) = (ui.cursor().min, ui.available_width());
    let rect = Rect::from_min_size(from - vec2(tokens::PAD_SM, 0.0), vec2(wide + tokens::PAD_SM, ui.spacing().interact_size.y));
    let mut inner = ui.new_child(UiBuilder::new().max_rect(rect).layout(Layout::left_to_right(Align::Center).with_main_wrap(true)));
    inner.spacing_mut().item_spacing = vec2(0.0, 0.0);
    add(&mut inner);
    ui.allocate_rect(Rect::from_min_max(from, pos2(from.x + wide, inner.min_rect().bottom())), Sense::hover());
}

/// The rows of a list a pointer can press.
fn row(ui: &mut Ui, (lang, t): (Lang, &Tokens), picked: bool, unread: usize, draw: impl FnOnce(&Ui, Rect, Color32)) -> egui::Response {
    let (rect, r) = ui.allocate_exact_size(vec2(ui.available_width(), 62.0), Sense::click());
    if picked || r.hovered() {
        t.look.knob.fill(ui.painter(), rect, if picked { t.raised_strong } else { t.raised });
    }
    widgets::focus_ring(ui, rect.shrink(2.0), &r, t, t.look.knob);
    let inner = rect.shrink2(vec2(12.0, 9.0));
    if unread > 0 {
        let g = ui.painter().layout_no_wrap(count(lang, unread as u64), FontId::new(12.5, strong()), t.on_seal);
        let pill = Rect::from_min_size(pos2(inner.right() - (g.size().x + 12.0).max(20.0), inner.bottom() - 20.0), vec2((g.size().x + 12.0).max(20.0), 20.0));
        if t.look.round {
            ui.painter().rect_filled(pill, 10.0, t.seal);
        } else {
            t.look.small.fill(ui.painter(), pill, t.seal);
        }
        ui.painter().galley(pill.center() - g.size() / 2.0, g, t.on_seal);
    }
    draw(ui, inner, if unread > 0 { t.ink } else { t.dim });
    r.on_hover_cursor(egui::CursorIcon::PointingHand)
}

/// Two lines over one another in `rect`.
fn two(ui: &Ui, rect: Rect, first: Arc<egui::Galley>, second: Arc<egui::Galley>, ink: Color32, dim: Color32) {
    let low = pos2(rect.left(), rect.bottom() - second.size().y);
    ui.painter().galley(rect.min, first, ink);
    ui.painter().galley(low, second, dim);
}

/// One name of the list: when the last letter was, and how it begins.
fn entry(ui: &mut Ui, cx: &Cx<'_>, d: &mut Desk, view: &View, k: &Talk, inset: f32) {
    let (lang, t) = (cx.lang, cx.t);
    let Some(last) = k.letters.last() else { return };
    let (name, family) = called(view, &k.name);
    let begins = match &last.inside {
        Inside::Words(w, _) => w.clone(),
        Inside::File(f, _) => say(lang, "letters.file.named", &[f]),
    };
    let begins = if last.out { say(lang, "letters.i", &[&begins]) } else { begins };
    let when = clock::when(lang, last.at, cx.now());
    let picked = d.open == Open::Talk(k.name.clone());
    let r = row(ui, (lang, &t), picked, k.unread, |ui, rect, colour| {
        let rect = rect.with_min_x(rect.left() + inset);
        let at = cut(ui, &when, FontId::proportional(12.5), t.faint, rect.width() * 0.5);
        let g = cut(
            ui,
            &name,
            FontId::new(if family == FontFamily::Monospace { t.look.meta } else { t.look.text }, family.clone()),
            t.ink,
            rect.width() - at.size().x - 10.0,
        );
        ui.painter().galley(pos2(rect.right() - at.size().x, rect.top() + 2.0), at, t.faint);
        let begin = cut(ui, &begins, FontId::proportional(t.look.meta), colour, rect.width() - if k.unread > 0 { 34.0 } else { 0.0 });
        two(ui, rect, g, begin, t.ink, colour);
    });
    r.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, format!("{name}. {when}")));
    if r.clicked() {
        d.open(Open::Talk(k.name.clone()));
    }
}

/// What stands beside the list.
fn opened(ui: &mut Ui, cx: &mut Cx<'_>, d: &mut Desk, view: &View) {
    match d.open.clone() {
        // One that moved to a new name is written to under that one.
        Open::Talk(name) if view.now(&name) != name => {
            d.open = Open::Talk(view.now(&name).to_string());
            ui.ctx().request_repaint();
        }
        Open::Talk(name) => talk::show(ui, cx, d, view, &name),
        Open::New => whom(ui, cx, d, view),
        Open::Set => {
            ScrollArea::vertical().id_salt("letters-set").auto_shrink(false).show(ui, |ui| set::show(ui, cx, d, view));
        }
        Open::Nothing => {
            let (lang, t) = (cx.lang, cx.t);
            let room = ui.available_height();
            ui.add_space((room * 0.5 - 60.0).max(0.0));
            ui.vertical_centered(|ui| {
                crate::ui::logo::icon(ui, "mail", 34.0, t.faint);
                ui.add_space(14.0);
                para(ui, &t, tr(lang, if view.talks.is_empty() { "letters.begin" } else { "letters.pick" }));
            });
        }
    }
}

/// Whom to write to: a name put in, or one of those who can read letters now.
fn whom(ui: &mut Ui, cx: &Cx<'_>, d: &mut Desk, view: &View) {
    let (lang, t) = (cx.lang, cx.t);
    ui.add(egui::Label::new(egui::RichText::new(tr(lang, "letters.whom")).family(strong()).size(t.look.section).color(t.ink)).selectable(false));
    ui.add_space(12.0);
    let wide = ui.available_width();
    let r = widgets::field(ui, &t, &mut d.to, tr(lang, "letters.whom.hint"), wide, 1);
    if std::mem::take(&mut d.focus) {
        r.request_focus();
    }
    // Enter leaves a field of one line; a name that is not right yet is still to be mended there.
    let entered = r.lost_focus() && ui.input(|i| i.key_pressed(Key::Enter));
    let put = d.to.chars().filter(|c| !c.is_whitespace()).count();
    let typed = n333_wire::Identity::typed(&d.to);
    let meant = typed.map(|i| i.text()).ok().or_else(|| view.names.iter().find(|(_, n)| n.word.as_deref() == Some(d.to.trim())).map(|(id, _)| id.clone()));
    if entered && meant.as_ref().is_none_or(|name| own(cx, name)) {
        r.request_focus();
    }
    ui.add_space(tokens::GAP);
    match &meant {
        Some(name) if own(cx, name) => para(ui, &t, tr(lang, "letters.whom.me")),
        Some(name) => {
            if button(ui, &t, tr(lang, "letters.whom.go"), true, true).clicked() || entered || r.changed() && put == n333_wire::TEXT_LEN {
                let name = name.clone();
                d.to.clear();
                d.open(Open::Talk(name));
                return;
            }
        }
        None => match typed {
            Err(e) if wrong(e, put, r.has_focus()) => para(ui, &t, &name_fault(lang, e)),
            _ => para(ui, &t, tr(lang, "letters.whom.about")),
        },
    }
    who(ui, cx, d, view);
}

/// Whether what is wrong with a name put in, `put` characters of it, is worth
/// saying yet: not while it is still being typed, or may be one's own word for somebody.
fn wrong(e: NameFault, put: usize, typing: bool) -> bool {
    match e {
        NameFault::Letter(_) => true,
        NameFault::Start => put > 32,
        NameFault::Length(n) => n > n333_wire::TEXT_LEN || !typing || n >= 20,
    }
}

/// Those who can read letters now, the ones with a word of one's own first.
fn who(ui: &mut Ui, cx: &Cx<'_>, d: &mut Desk, view: &View) {
    let (lang, t) = (cx.lang, cx.t);
    let mut can: Vec<&String> = view.readers.iter().filter(|n| !own(cx, n) && !view.blocked(n)).collect();
    if can.is_empty() {
        return;
    }
    can.sort_by(|a, b| view.called(b).is_some().cmp(&view.called(a).is_some()).then_with(|| a.cmp(b)));
    ui.add_space(24.0);
    widgets::note(ui, egui::RichText::new(tr(lang, "letters.whom.on")).family(medium()).size(t.look.label).color(t.dim));
    ui.add_space(6.0);
    ScrollArea::vertical().id_salt("letters-whom").auto_shrink(false).show(ui, |ui| {
        ui.spacing_mut().item_spacing.y = 0.0;
        for name in can.into_iter().take(333) {
            let (word, family) = called(view, name);
            let (rect, r) = ui.allocate_exact_size(vec2(ui.available_width(), t.look.control), Sense::click());
            if r.hovered() {
                t.look.knob.fill(ui.painter(), rect, t.raised);
            }
            widgets::focus_ring(ui, rect.shrink(2.0), &r, &t, t.look.knob);
            let g = cut(ui, &word, FontId::new(t.look.meta, family), t.ink, rect.width() - 120.0);
            ui.painter().galley(pos2(rect.left() + 12.0, rect.center().y - g.size().y / 2.0), g, t.ink);
            if believes(cx, name, false) == Some(true) {
                let g = cut(ui, tr(lang, "home.believer"), FontId::proportional(t.look.meta), t.dim, 100.0);
                ui.painter().galley(pos2(rect.right() - 12.0 - g.size().x, rect.center().y - g.size().y / 2.0), g, t.dim);
            }
            r.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, &word));
            if r.on_hover_cursor(egui::CursorIcon::PointingHand).clicked() {
                d.open(Open::Talk(name.clone()));
            }
        }
    });
}

/// The question over the page, when one is asked.
fn sure(ui: &Ui, cx: &Cx<'_>, d: &mut Desk) {
    let (lang, t) = (cx.lang, cx.t);
    let Some(what) = d.sure.clone() else { return };
    let words = match &what {
        Sure::Block(_) => ["letters.block.ask", "letters.block.body", "letters.block"],
        Sure::Delete(_) => ["letters.delete.ask", "letters.delete.body", "letters.delete"],
    };
    let [title, body, go] = words.map(|k| tr(lang, k));
    let Some(yes) = widgets::ask(ui, &t, Id::unique("letters-sure"), title, body, go, tr(lang, "letters.keep")) else { return };
    d.sure = None;
    if yes {
        match what {
            Sure::Block(name) => {
                cx.letters.tell(&format!("block {name}"));
                if d.open == Open::Talk(name) {
                    d.open(Open::Nothing);
                }
            }
            Sure::Delete(n) => {
                cx.letters.tell(&format!("delete {n}"));
            }
        }
    }
}

/// A field for many words that grows to a few lines and scrolls after, and whether the
/// keys that send it were pressed.
fn paper(ui: &mut Ui, t: &Tokens, id: &str, text: &mut String, hint: &str, rows: usize) -> (egui::Response, bool) {
    let focused = ui.data(|d| d.get_temp::<Id>(Id::unique(id))).is_some_and(|f| ui.memory(|m| m.has_focus(f)));
    let go = focused && ui.input_mut(|i| i.consume_key(Modifiers::COMMAND, Key::Enter));
    let wide = ui.available_width();
    let most = 24.0 * rows as f32 + 74.0;
    let r = ScrollArea::vertical().id_salt(id).max_height(most).auto_shrink([false, true]).show(ui, |ui| widgets::field(ui, t, text, hint, wide, rows)).inner;
    ui.data_mut(|d| d.insert_temp(Id::unique(id), r.id));
    (r, go)
}

/// What goes out of the words in a field: without the empty lines before and the
/// space after them, such as the Enter that followed a pasted name.
fn written(text: &str) -> &str {
    let words = text.trim_end();
    let blank: usize = words.split_inclusive('\n').take_while(|l| l.trim().is_empty()).map(str::len).sum();
    words.get(blank..).unwrap_or_default()
}

/// What went wrong, where it was asked for.
fn trouble(ui: &mut Ui, t: &Tokens, d: &Desk) {
    if let Some(why) = &d.trouble {
        widgets::note(ui, egui::RichText::new(why).size(t.look.label).color(t.bad));
        ui.add_space(6.0);
    }
}

/// The mark that what can be done with something is behind.
fn dots(ui: &mut Ui, t: &Tokens, on: bool, name: &str) -> bool {
    let (rect, r) = ui.allocate_exact_size(vec2(26.0, 26.0), egui::Sense::click());
    if r.hovered() || on {
        t.look.small.fill(ui.painter(), rect, t.raised_strong);
    }
    widgets::focus_ring(ui, rect, &r, t, t.look.small);
    logo::icon(&mut ui.new_child(egui::UiBuilder::new().max_rect(rect.shrink(5.0))), "ellipsis", 16.0, t.dim);
    r.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, name));
    r.on_hover_cursor(egui::CursorIcon::PointingHand).clicked()
}

/// The word that a name is a believer, that it is not, or that this node has not heard
/// of it yet.
fn mark(ui: &mut Ui, cx: &Cx<'_>, believer: Option<bool>) {
    let t = cx.t;
    let (key, colour) = match believer {
        Some(true) => ("home.believer", t.seal_ink),
        Some(false) => ("letters.other", t.quiet),
        None => ("letters.unknown", t.quiet),
    };
    widgets::tag(ui, &t, tr(cx.lang, key), colour);
}

/// Every place of this page, for the test that draws them all.
#[cfg(test)]
pub(crate) const PLACES: [&str; 8] = ["list", "talk", "asks", "stranger", "new", "set", "everyone", "write"];

/// Opens the page at one of [`PLACES`]; `known` and `stranger` are whom the letters are with.
#[cfg(test)]
pub(crate) fn stand(ctx: &egui::Context, place: &str, [known, stranger]: [&str; 2]) {
    pages::open_at(ctx, "letters");
    let open = match place {
        "talk" | "asks" => Open::Talk(known.into()),
        "stranger" => Open::Talk(stranger.into()),
        "new" => Open::New,
        "set" => Open::Set,
        _ => Open::Nothing,
    };
    let mut d = Desk { open, everyone: matches!(place, "everyone" | "write"), writing: place == "write", ..Desk::default() };
    if place == "asks" {
        (d.sure, d.word) = (Some(Sure::Block(known.into())), Some("a long word of my own for them".into()));
        d.trouble = Some("W".repeat(300));
        d.file.insert(known.into(), format!("/home/{}/{}.tar.gz", "a".repeat(80), "b".repeat(200)));
    }
    let desk = Arc::new(Mutex::new(d));
    ctx.data_mut(|data| data.insert_temp(Id::unique("letters-desk"), desk));
}

#[cfg(test)]
mod tests {
    use super::written;

    #[test]
    fn a_letter_goes_out_without_the_empty_lines_around_it() {
        assert_eq!(written("\nhello"), "hello");
        assert_eq!(written(" \r\n\n  one\n\n two \n\n"), "  one\n\n two");
        assert_eq!((written(""), written(" \n "), written("333")), ("", "", "333"));
    }
}
