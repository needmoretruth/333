//! The frame of a look that says the connection first: a line across the top of
//! every page with the way the node goes, whether it is broken off and what the
//! others see of this computer; the ways to the pages down the left, or along the
//! foot of a narrow window.

use super::home::{self, Stage};
use super::{Cx, manual, pages};
use crate::catalog::{say, tr};
use crate::link::Node;
use crate::motion;
use crate::status::{Round, Status};
use crate::ui::fonts::strong;
use crate::ui::look::Menu;
use crate::ui::tokens::Tokens;
use crate::ui::widgets;
use egui::{Color32, FontFamily, FontId, Id, Pos2, Rect, Sense, Stroke, Ui, pos2, vec2};

/// What the way back to the figure is called.
const NAME: &str = "333";

/// Whether the window shows what comes before the pages: no way leads on yet.
fn before(cx: &Cx<'_>) -> bool {
    super::first::wanted(cx) || super::backup::fresh(cx)
}

/// Whether the header is over the page: where the look has its ways, and on the
/// first run where nothing else says the language and the theme.
pub(super) fn has_header(cx: &Cx<'_>) -> bool {
    if super::first::wanted(cx) { !cx.t.look.connection } else { cx.t.look.menu == Menu::Top }
}

/// How much of the page the header takes.
pub(super) fn header_height(cx: &Cx<'_>) -> f32 {
    if has_header(cx) { cx.t.look.header } else { 0.0 }
}

/// Whether the ways to the pages are down the left now.
pub(super) fn beside(ui: &Ui, cx: &Cx<'_>) -> bool {
    cx.t.look.menu == Menu::Side && pages::aside(ui.ctx()) && !before(cx)
}

/// Whether they are along the foot now.
pub(super) fn at_foot(ui: &Ui, cx: &Cx<'_>) -> bool {
    cx.t.look.menu != Menu::Top && !beside(ui, cx) && !before(cx)
}

/// What the line says.
struct Said {
    /// Whether nothing goes across.
    broken: bool,
    state: String,
    /// What the others see of this computer, or what goes out of it.
    seen: String,
    /// Red when something is to be done, yellow while it mends itself.
    alarm: Option<bool>,
    /// Whether it is still on the way there.
    seeking: bool,
}

/// Through what the node goes, once it is among the others.
fn through(cx: &Cx<'_>, s: &Status) -> (&'static str, String) {
    let lang = cx.lang;
    match (&s.round, &s.transport, &s.vpn) {
        (Some(Round::Direct), ..) => ("node.direct", tr(lang, "line.seen").into()),
        (Some(Round::Vpn), ..) => ("way.now.vpn", tr(lang, "line.vpn").into()),
        (_, Some((_, true)), _) => ("line.tor", tr(lang, "line.hidden").into()),
        (_, _, Some((name, true))) => ("line.by_vpn", say(lang, "line.vpn_named", &[name])),
        _ => ("line.direct", tr(lang, "line.seen").into()),
    }
}

/// The way the prayers go at this moment, which may not be the one chosen: its
/// name, and the VPN's.
pub(super) fn goes(cx: &Cx<'_>, stage: &Stage) -> (&'static str, String) {
    let (chosen, vpn) = super::way::now(cx);
    let Some(s) = cx.snap.status.as_ref().filter(|_| stage.connected()) else { return (chosen, vpn) };
    match (&s.round, &s.transport, &s.vpn) {
        (Some(Round::Direct), ..) => ("way.direct", String::new()),
        (Some(Round::Vpn), ..) => ("way.vpn", vpn),
        (_, Some((_, true)), _) => ("way.tor", vpn),
        (_, _, Some((name, true))) => ("way.vpn", name.clone()),
        _ => ("way.direct", String::new()),
    }
}

fn said(cx: &Cx<'_>, stage: &Stage) -> Said {
    let lang = cx.lang;
    let s = cx.snap.status.as_ref().filter(|_| cx.snap.node == Node::Running);
    let nothing = || tr(lang, "line.nothing").to_string();
    let (key, seen) = match stage {
        Stage::Starting => ("home.starting", String::new()),
        Stage::Stopping => ("home.stopping", String::new()),
        Stage::Off => ("home.off", nothing()),
        Stage::Failed(_) => ("home.failed", nothing()),
        Stage::Empty => ("home.empty", String::new()),
        Stage::Tor => ("home.tor", nothing()),
        Stage::TorFinding => ("home.tor", tr(lang, "line.hidden").into()),
        Stage::TorAgain => ("home.tor_again", nothing()),
        Stage::TorSlow => ("home.tor_slow", nothing()),
        Stage::TorFailed(_) => ("home.tor_failed", nothing()),
        Stage::TorOff => ("home.tor_off", nothing()),
        Stage::VpnOff => ("home.vpn_off", nothing()),
        Stage::NoWay => ("home.no_way", nothing()),
        Stage::Soon => {
            (if s.is_some_and(|s| s.vpn.is_some() && s.transport.is_none()) { "home.soon.vpn" } else { "home.soon.tor_off" }, tr(lang, "line.soon").into())
        }
        Stage::Connecting => ("home.connecting", s.map_or_else(String::new, |s| through(cx, s).1)),
        Stage::Alone => ("home.alone", s.map_or_else(String::new, |s| through(cx, s).1)),
        Stage::Lost => ("home.lost", home::last_touch(cx).unwrap_or_default()),
        Stage::Sending | Stage::Arrived => s.map_or(("home.starting", String::new()), |s| through(cx, s)),
    };
    let for_now = s.is_some_and(|s| matches!(s.round, Some(Round::Direct | Round::Vpn)));
    Said {
        broken: stage.alarm().is_some(),
        state: tr(lang, key).into(),
        seen,
        alarm: stage.alarm().or_else(|| for_now.then_some(false)),
        seeking: stage.seeking(),
    }
}

/// Narrower than this the words stand in two lines.
const NARROW: f32 = 700.0;

/// Whether the line asks what 333 is: the first screen need not ask it too.
pub(super) fn asks(ui: &Ui, cx: &Cx<'_>) -> bool {
    cx.t.look.connection && ui.ctx().content_rect().width() >= NARROW
}

/// The line under the words: whole while the node is among the others, open where
/// it is broken off, a light going along it while it looks for them.
fn rule(ui: &Ui, t: &Tokens, said: &Said, bar: Rect, [from, to]: [f32; 2], ink: Color32) {
    let p = ui.painter();
    let y = bar.bottom() - 0.5;
    let quiet = Stroke::new(1.0, t.edge_strong);
    if !said.broken {
        p.hline(bar.x_range(), y, quiet);
        if said.seeking {
            if motion::less() {
                return;
            }
            let gone = ui.input(|i| i.time) * 0.45;
            #[allow(clippy::cast_possible_truncation, reason = "a share of the line")]
            let at = egui::lerp(bar.left() - 90.0..=bar.right(), gone.fract() as f32);
            p.hline(at.max(bar.left())..=(at + 90.0).min(bar.right()), y, Stroke::new(2.0, ink));
            ui.ctx().request_repaint_after(std::time::Duration::from_millis(33));
        } else {
            p.hline(from..=to, y, Stroke::new(2.0, ink));
        }
        return;
    }
    // Its ends turn away from each other and nothing goes across.
    let (a, b) = (to + 6.0, to + 40.0);
    // Under two lines of words there is less room.
    let up = if bar.width() < NARROW { 5.0 } else { 9.0 };
    p.hline(bar.left()..=from, y, quiet);
    p.hline(from..=a, y, Stroke::new(2.0, ink));
    p.line_segment([pos2(a, y), pos2(a + up, y - up)], Stroke::new(2.0, ink));
    p.hline(b - 9.0..=b, y, Stroke::new(1.0, ink));
    p.line_segment([pos2(b - 9.0, y), pos2(b - 9.0 - up * 0.67, y - up * 0.67)], Stroke::new(1.0, ink));
    p.hline(b..=bar.right(), y, quiet);
}

/// The name at the left of the line; where the words after it begin.
fn name(ui: &mut Ui, cx: &mut Cx<'_>, inner: Rect, first: bool, narrow: bool) -> f32 {
    let t = cx.t;
    let g = ui.painter().layout_no_wrap(NAME.into(), FontId::new(24.0, strong()), t.ink);
    let at = pos2(inner.left(), inner.center().y - g.size().y / 2.0);
    let home_at = Rect::from_min_size(pos2(inner.left() - 6.0, inner.top()), vec2(g.size().x + 12.0, inner.height()));
    let r = ui.interact(home_at, Id::unique("line-home"), Sense::click()).on_hover_cursor(egui::CursorIcon::PointingHand);
    r.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, NAME));
    widgets::focus_ring(ui, home_at.shrink(4.0), &r, &t, t.look.small);
    let from = inner.left() + g.size().x + if narrow { 16.0 } else { 26.0 };
    ui.painter().galley(at, g, t.ink);
    if r.clicked() && !first {
        pages::go(ui, cx, pages::Page::Main);
    }
    from
}

/// The line across the top: the way back to the figure, the connection, and what
/// 333 is; before there is a name, the language, the theme and the manual.
pub(super) fn line(ui: &mut Ui, cx: &mut Cx<'_>) {
    let (lang, t) = (cx.lang, cx.t);
    let first = super::first::wanted(cx);
    let bar = ui.max_rect();
    let inner = bar.shrink2(vec2(f32::from(super::side(bar.width())), 0.0));
    let narrow = bar.width() < NARROW;
    let mut right = ui.new_child(egui::UiBuilder::new().max_rect(inner).layout(egui::Layout::right_to_left(egui::Align::Center)));
    right.spacing_mut().item_spacing.x = 4.0;
    if first {
        super::look(&mut right, cx);
        if !narrow {
            manual::door(&mut right, cx);
        }
    } else if !narrow {
        let ask = widgets::menu_word(&mut right, &t, tr(lang, "home.what"), false, 0.0);
        let mut scene = std::mem::take(cx.scene);
        home::again_press(ui, cx, &mut scene, &ask);
        *cx.scene = scene;
    }
    let edge = right.min_rect().left() - 12.0;
    // The figure's name, and the way back to it from anywhere: a header has the sites'
    // lockup for that, and one name is enough.
    let named = !has_header(cx);
    let from = if named { name(ui, cx, inner, first, narrow) } else { inner.left() };
    if first {
        ui.painter().hline(bar.x_range(), bar.bottom() - 0.5, Stroke::new(1.0, t.edge_strong));
        return;
    }
    let status = cx.snap.status.as_ref().filter(|_| cx.snap.node == Node::Running);
    let said = said(cx, &home::stage_of(ui, cx, status));
    let ink = match said.alarm {
        Some(true) => t.bad,
        Some(false) => t.quiet,
        None if matches!(cx.snap.node, Node::Running | Node::Starting | Node::Restarting | Node::Unknown) => t.seal_ink,
        None => t.dim,
    };
    let to = state(ui, &t, &said, [from, edge], bar, ink, narrow);
    rule(ui, &t, &said, bar, [from, to], ink);
}

/// The words of the line between `from` and `edge`; where the state ends.
fn state(ui: &Ui, t: &Tokens, said: &Said, [from, edge]: [f32; 2], bar: Rect, ink: Color32, narrow: bool) -> f32 {
    let p = ui.painter();
    let cut = |text: &str, size: f32, colour: Color32, wide: f32| {
        let mut job = egui::text::LayoutJob::simple_singleline(text.into(), FontId::new(size, FontFamily::Proportional), colour);
        job.wrap = egui::text::TextWrapping::truncate_at_width(wide.max(40.0));
        p.layout_job(job)
    };
    // `text` at `size`, or a little smaller to fit: the size it takes, and how wide it is at `size`.
    let fit = |text: &str, size: f32, least: f32| {
        let whole = p.layout_no_wrap(text.into(), FontId::new(size, FontFamily::Proportional), ink).size().x;
        let size = (size * (edge - from) / whole.max(1.0)).clamp(least, size);
        (size, whole)
    };
    let label = if narrow { fit(&said.state, t.look.label, 12.0).0 } else { t.look.label };
    let state = cut(&said.state, label, ink, edge - from + 2.0);
    let end = from + state.size().x;
    let spoken = format!("{}. {}", said.state, said.seen);
    let whole = Rect::from_min_max(pos2(from, bar.top()), pos2(edge.max(end), bar.bottom()));
    ui.interact(whole, Id::unique("line-state"), Sense::hover()).widget_info(|| egui::WidgetInfo::labeled(egui::Role::Label, true, &spoken));
    let mid = bar.center().y;
    if narrow {
        // A little smaller where it would not fit; when a break was is said below as well.
        let (size, whole) = fit(&said.seen, 12.5, 11.0);
        let fits = whole * size / 12.5 <= edge - from + 1.0;
        let seen = cut(&said.seen, size, t.dim, edge - from + 2.0);
        let two = !said.seen.is_empty() && (fits || said.alarm != Some(true));
        let top = if two { mid - state.size().y + 1.0 } else { mid - state.size().y / 2.0 };
        p.galley(pos2(from, top.round()), state, ink);
        if two {
            p.galley(pos2(from, (mid + 1.0).round()), seen, t.dim);
        }
    } else {
        p.galley(pos2(from, (mid - state.size().y / 2.0).round()), state, ink);
        let after = end + if said.broken { 52.0 } else { 18.0 };
        if edge - after > 120.0 {
            let seen = cut(&said.seen, t.look.meta, t.dim, edge - after);
            p.galley(pos2(after, (mid - seen.size().y / 2.0).round()), seen, t.dim);
        }
    }
    end
}

/// One way of the menus.
#[derive(Clone, Copy, PartialEq, Eq)]
enum To {
    Picture(bool),
    Page(pages::Page),
    Manual,
}

const PICTURE: [(To, &str); 2] = [(To::Picture(false), "home.everyone"), (To::Picture(true), "home.mine")];

/// The ways to the pages, with their names.
fn pages_now(cx: &Cx<'_>) -> Vec<(To, String)> {
    let mut all: Vec<(To, String)> = pages::ways(cx).into_iter().map(|(p, name)| (To::Page(p), name)).collect();
    if cx.has("manual") {
        all.push((To::Manual, tr(cx.lang, "manual.title").into()));
    }
    all
}

/// Whether a way is to a page a plugin brought.
const fn brought(to: To) -> bool {
    matches!(to, To::Page(pages::Page::Own(_)))
}

/// Where the user is.
fn here(ui: &Ui, cx: &Cx<'_>) -> To {
    if manual::reading(ui.ctx()) {
        return To::Manual;
    }
    match pages::section_of(ui, cx) {
        pages::Page::Main => To::Picture(*cx.mine),
        page => To::Page(page),
    }
}

fn go(ui: &Ui, cx: &mut Cx<'_>, to: To) {
    match to {
        To::Picture(mine) => {
            *cx.mine = mine;
            pages::go(ui, cx, pages::Page::Main);
        }
        To::Page(page) => pages::go(ui, cx, page),
        To::Manual => manual::go(ui.ctx(), None, 0),
    }
}

/// The ways down the left of a wide window, from `at`: a stroke before each, the
/// open one's longer and lit.
pub(super) fn aside(ui: &Ui, cx: &mut Cx<'_>, at: Pos2) {
    let (lang, t) = (cx.lang, cx.t);
    let now = here(ui, cx);
    let mut top = at.y;
    let (under, mut all) = (ui.painter().add(egui::Shape::Noop), Rect::NOTHING);
    let picture: Vec<(To, String)> = PICTURE.iter().filter(|_| cx.has("picture")).map(|(to, key)| (*to, tr(lang, key).to_string())).collect();
    let mut pages = pages_now(cx);
    // Pages of plugins a low window has no room for are in its settings.
    #[allow(clippy::cast_precision_loss, reason = "a handful of ways")]
    let fits = at.y + 18.0 + 44.0 * (picture.len() + pages.len()) as f32 <= ui.max_rect().bottom();
    pages::had_room(ui, fits);
    pages.retain(|(to, _)| fits || !brought(*to));
    for (group, ways) in [picture, pages].iter().enumerate() {
        if group > 0 {
            top += 18.0;
        }
        for (to, name) in ways {
            let on = now == *to;
            let g = ui.painter().layout_no_wrap(name.clone(), FontId::new(t.look.label, FontFamily::Proportional), Color32::PLACEHOLDER);
            let rect = Rect::from_min_size(pos2(at.x, top), vec2(28.0 + g.size().x + 8.0, 44.0));
            let r = ui.interact(rect, Id::unique(("aside", name)), Sense::click()).on_hover_cursor(egui::CursorIcon::PointingHand);
            r.widget_info(|| egui::WidgetInfo::selected(egui::Role::Tab, true, on, name));
            let time = if motion::less() { 0.0 } else { 0.18 };
            let lit = ui.ctx().animate_bool_with_time(r.id.with("on"), on, time);
            let over = ui.ctx().animate_bool_with_time(r.id.with("over"), r.hovered(), time / 2.0);
            let y = rect.center().y.round() + 0.5;
            let stroke = Stroke::new(1.0 + lit, t.edge_strong.lerp_to_gamma(t.dim, over).lerp_to_gamma(t.seal, lit));
            ui.painter().hline(rect.left()..=rect.left() + 12.0 + 6.0 * lit.max(over), y, stroke);
            ui.painter().galley(pos2(rect.left() + 28.0, rect.center().y - g.size().y / 2.0), g, if on || r.hovered() { t.ink } else { t.dim });
            widgets::focus_ring(ui, rect.shrink2(vec2(0.0, 5.0)), &r, &t, t.look.small);
            if r.clicked() {
                go(ui, cx, *to);
            }
            all |= rect.shrink2(vec2(0.0, 8.0));
            top += 44.0;
        }
    }
    ui.painter().set(under, widgets::cleared(&t, all));
}

/// The ways along the foot of a narrow window.
pub(super) fn below(ui: &mut Ui, cx: &mut Cx<'_>) {
    let t = cx.t;
    let bar = ui.max_rect();
    let now = here(ui, cx);
    ui.painter().hline(bar.x_range(), bar.top() + 0.5, Stroke::new(1.0, t.edge_strong));
    // A narrow window has no room for the manual: it is among the answers of the first screen.
    let most = 720.0;
    let wide = bar.width() >= most;
    let bar = Rect::from_center_size(bar.center(), vec2(bar.width().min(most), bar.height()));
    let mut pages = pages_now(cx);
    pages.retain(|(to, _)| wide || *to != To::Manual);
    let pen = ui.painter().clone();
    let size = |name: &str| pen.layout_no_wrap(name.into(), FontId::new(t.look.meta, FontFamily::Proportional), t.ink).size().x.max(36.0);
    // Pages of plugins it has no room for are in its settings.
    let fits = size(NAME) + pages.iter().map(|(_, name)| size(name) + 14.0).sum::<f32>() <= bar.width();
    pages::had_room(ui, fits);
    pages.retain(|(to, _)| fits || !brought(*to));
    // Its own that have no room in full are behind a mark at the end, the last ones first.
    let mut shown = pages.len();
    let row = |shown: usize| {
        size(NAME) + pages[..shown].iter().map(|(_, name)| size(name) + 8.0).sum::<f32>() + if shown < pages.len() { pages::FOLDED } else { 0.0 }
    };
    while shown > 1 && row(shown) > bar.width() - 8.0 {
        shown -= 1;
    }
    let folded = pages.split_off(shown);
    let bar = if folded.is_empty() {
        bar
    } else {
        let (ways, end) = bar.split_left_right_at_x(bar.right() - pages::FOLDED - 8.0);
        let r = ui.interact(end, Id::unique("below-more"), Sense::click());
        let ink = if r.hovered() || folded.iter().any(|w| w.0 == now) { t.ink } else { t.dim };
        widgets::focus_ring(ui, end.shrink(4.0), &r, &t, t.look.small);
        if let Some(to) = pages::more(ui, cx, &r, ink, &folded, |to| to == now) {
            go(ui, cx, to);
        }
        ways
    };
    // Each as wide as its word and an equal part of what is left.
    let ways: Vec<(To, String, f32)> = std::iter::once((To::Picture(*cx.mine), NAME.to_string()))
        .chain(pages)
        .map(|(to, name)| {
            let wide = size(&name);
            (to, name, wide)
        })
        .collect();
    #[allow(clippy::cast_precision_loss, reason = "a handful of ways")]
    let spare = (bar.width() - ways.iter().map(|w| w.2).sum::<f32>()) / ways.len().max(1) as f32;
    let mut left = bar.left();
    for (to, name, word) in ways {
        let one = word + spare;
        let on = now == to;
        let rect = Rect::from_min_size(pos2(left, bar.top()), vec2(one, bar.height()));
        let r = ui.interact(rect, Id::unique(("below", &name)), Sense::click()).on_hover_cursor(egui::CursorIcon::PointingHand);
        r.widget_info(|| egui::WidgetInfo::selected(egui::Role::Tab, true, on, &name));
        let ink = if on || r.hovered() { t.ink } else { t.dim };
        let mut job = egui::text::LayoutJob::simple_singleline(name, FontId::new(t.look.meta, FontFamily::Proportional), ink);
        job.wrap = egui::text::TextWrapping::truncate_at_width(one - 2.0);
        let g = ui.painter().layout_job(job);
        ui.painter().galley(rect.center() - g.size() / 2.0, g, ink);
        if on {
            ui.painter().hline(rect.center().x - 16.0..=rect.center().x + 16.0, bar.top() + 1.0, Stroke::new(2.0, t.seal));
        }
        widgets::focus_ring(ui, rect.shrink(4.0), &r, &t, t.look.small);
        if r.clicked() {
            go(ui, cx, to);
        }
        left += one;
    }
}
