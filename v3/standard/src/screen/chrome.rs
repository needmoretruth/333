//! The frame of a look that says the connection first: a line across the top of
//! every page with the way the node goes, whether it is broken off and what the
//! others see of this computer; the ways to the pages down the left, or along the
//! foot of a narrow window.

use super::home::{self, Stage};
use super::pages::Page;
use super::settings::Group;
use super::{Cx, manual, pages};
use crate::catalog::{say, tr};
use crate::link::Node;
use crate::motion;
use crate::status::{Round, Status};
use crate::ui::fonts::strong;
use crate::ui::logo;
use crate::ui::look::Menu;
use crate::ui::tokens::Tokens;
use crate::ui::widgets;
use egui::{Color32, FontFamily, FontId, Id, Pos2, Rect, Sense, Stroke, Ui, pos2, vec2};

/// What the way back to the figure is called.
const NAME: &str = "333";

/// Whether the window shows what comes before the pages: no way leads on yet.
pub(super) fn before(cx: &Cx<'_>) -> bool {
    super::first::wanted(cx) || super::backup::fresh(cx)
}

/// Whether the header is over the page: before the first name, where nothing else says
/// the language and the theme.
pub(super) fn has_header(cx: &Cx<'_>) -> bool {
    super::first::wanted(cx) && !cx.t.look.connection
}

/// Whether the ways to the pages are down the left now.
pub(super) fn beside(ui: &Ui, cx: &Cx<'_>) -> bool {
    cx.t.look.menu != Menu::Bottom && pages::aside(ui.ctx()) && !before(cx)
}

/// Whether they are words beside strokes there, drawn over what the page lays under
/// them, as a look with its ways at the side has them: else they have a ground of
/// their own ([`menu`]).
pub(super) fn strokes(ui: &Ui, cx: &Cx<'_>) -> bool {
    cx.t.look.menu == Menu::Side && beside(ui, cx)
}

/// Whether they are along the foot now.
pub(super) fn at_foot(ui: &Ui, cx: &Cx<'_>) -> bool {
    !beside(ui, cx) && !before(cx)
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
    if cx.snap.offline {
        return Said { broken: false, state: tr(lang, "status.offline").into(), seen: String::new(), alarm: None, seeking: false };
    }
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
        pages::go(ui, cx, Page::Main);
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
            pages::read_door(&mut right, cx);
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

/// Where a way of the menu leads.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum To {
    /// The first screen, with everyone's prayers or this node's own.
    Picture(bool),
    Page(Page),
    Manual,
}

/// One way of the menu.
pub(super) struct Way {
    pub(super) to: To,
    name: String,
    icon: &'static str,
    /// Whether it stands at the foot of the menu down the left.
    foot: bool,
    /// How early it gets a place along the foot of a narrow window.
    first: u8,
    /// How many things in it were not seen yet.
    waits: usize,
}

const PICTURE: [(To, &str); 2] = [(To::Picture(false), "home.everyone"), (To::Picture(true), "home.mine")];

/// The ways to the pages, in the order of the menu: Ctrl and a number open them.
pub(super) fn ways(cx: &Cx<'_>) -> Vec<Way> {
    let page = |page, key: &str, icon, foot, first| Way {
        to: To::Page(page),
        name: tr(cx.lang, key).into(),
        icon,
        foot,
        first,
        waits: match page {
            Page::Letters => super::letters::unread(cx),
            Page::Plugins if cx.has("update") => cx.snap.plugins.news().len(),
            _ => 0,
        },
    };
    let mut all = vec![
        page(Page::Main, "menu.home", "house", false, 0),
        page(Page::Nodes, "nodes.title", "server", false, 2),
        page(Page::Believers, "home.believers", "users", false, 4),
        page(Page::Letters, "letters.title", "mail", false, 3),
        page(Page::Read, "menu.read", "book-open", false, 5),
        page(Page::Plugins, "plugins.title", "layout-grid", false, 6),
    ];
    all.extend(pages::brought(cx).into_iter().map(|(p, name)| Way { to: To::Page(p), name, icon: "square", foot: false, first: 8, waits: 0 }));
    all.push(page(Page::Settings, "home.settings", "settings", true, 1));
    if cx.has("manual") {
        all.push(Way { to: To::Manual, name: tr(cx.lang, "manual.title").into(), icon: "circle-help", foot: true, first: 7, waits: 0 });
    }
    all.retain(|w| !matches!(w.to, To::Page(p) if !pages::there(cx, p)));
    all
}

/// Where the user is.
fn here(ui: &Ui, cx: &Cx<'_>) -> To {
    if manual::reading(ui.ctx()) { To::Manual } else { To::Page(pages::root(pages::current(ui, cx))) }
}

pub(super) fn go(ui: &Ui, cx: &mut Cx<'_>, to: To) {
    match to {
        To::Picture(mine) => {
            *cx.mine = mine;
            pages::go(ui, cx, Page::Main);
        }
        To::Page(page) => pages::go(ui, cx, page),
        To::Manual => manual::go(ui.ctx(), None, 0),
    }
}

/// How wide the menu is.
pub(super) const MENU: f32 = 232.0;
/// The room between its ways and its edges.
const EDGE: f32 = 12.0;

/// The menu down the left of a wide window: the name of the app, which leads to the first
/// screen, the pages, and at the foot the settings, the manual and how the node is now.
/// It stands still while a page scrolls.
pub(super) fn menu(ui: &mut Ui, cx: &mut Cx<'_>) {
    let (lang, t) = (cx.lang, cx.t);
    let bar = ui.max_rect();
    ui.painter().vline(bar.right() - 0.5, bar.y_range(), Stroke::new(1.0, t.edge));
    let inner = bar.shrink2(vec2(EDGE, 0.0));
    let now = here(ui, cx);
    let (foot, pages): (Vec<Way>, Vec<Way>) = ways(cx).into_iter().partition(|w| w.foot);
    // A low window keeps every way and gives up the air around them, then the state.
    let named = !t.look.connection;
    let head = if named { 74.0 } else { 20.0 };
    #[allow(clippy::cast_precision_loss, reason = "a handful of ways")]
    let count = (pages.len() + foot.len()) as f32;
    let low = bar.height() < head + 44.0 * count + STATE + 40.0;
    let one = if low { 38.0 } else { 44.0 };
    let states = !t.look.connection && bar.height() >= head + one * count + STATE + 24.0;
    let mut to = None;
    if named {
        let at = Rect::from_min_size(inner.min + vec2(10.0, 0.0), vec2(inner.width() - 10.0, head - 4.0));
        let mut ui = ui.new_child(egui::UiBuilder::new().max_rect(at).layout(egui::Layout::left_to_right(egui::Align::Center)));
        match logo::lockup(&mut ui, &t, tr(lang, "read.needmoretruth"), tr(lang, "app.name")) {
            Some(logo::Mark::Three) => to = Some(To::Page(Page::Main)),
            Some(logo::Mark::Maker) => to = Some(To::Page(Page::Text(crate::writings::MAKER, None))),
            None => {}
        }
    }
    let foot_tall = foot.iter().map(|_| one).sum::<f32>() + if states { STATE } else { 10.0 };
    let above = Rect::from_min_max(inner.min + vec2(0.0, head), pos2(inner.right(), bar.bottom() - foot_tall));
    let mut above = ui.new_child(egui::UiBuilder::new().id_salt("menu-pages").max_rect(above));
    // Plugins can bring more pages than the window is high.
    egui::ScrollArea::vertical().id_salt("menu").show(&mut above, |ui| {
        ui.spacing_mut().item_spacing.y = 0.0;
        for w in &pages {
            if widgets::way(ui, &t, w.icon, &w.name, w.waits, now == w.to, one).clicked() {
                to = Some(w.to);
            }
        }
    });
    let below = Rect::from_min_max(pos2(inner.left(), bar.bottom() - foot_tall), inner.max);
    let mut below = ui.new_child(egui::UiBuilder::new().id_salt("menu-foot").max_rect(below));
    below.spacing_mut().item_spacing.y = 0.0;
    for w in &foot {
        if widgets::way(&mut below, &t, w.icon, &w.name, w.waits, now == w.to, one).clicked() {
            to = Some(w.to);
        }
    }
    if states {
        to = standing(&mut below, cx).or(to);
    }
    if let Some(to) = to {
        go(ui, cx, to);
    }
}

/// How tall the state at the foot of the menu is.
const STATE: f32 = 88.0;

/// The words for the node's prayer with the colour of its light, and those for its way.
fn in_words(cx: &Cx<'_>, stage: &Stage) -> ((&'static str, egui::Color32), &'static str) {
    let t = cx.t;
    let (key, light) = match stage {
        Stage::Arrived => ("status.prayed", t.dot_good),
        Stage::Sending => ("status.praying", t.dot_good),
        Stage::Off | Stage::Empty => ("status.off", t.faint),
        Stage::Stopping => ("home.stopping", t.faint),
        Stage::Failed(_) => ("status.failed", t.dot_bad),
        Stage::Alone => ("status.alone", t.dot_wait),
        s if s.seeking() || *s == Stage::TorSlow => ("status.connecting", t.dot_wait),
        _ => ("status.broken", t.dot_bad),
    };
    let way = match goes(cx, stage).0 {
        "way.tor" => "status.tor",
        "way.vpn" => "status.vpn",
        _ => "status.direct",
    };
    ((key, light), way)
}

/// How the node is now, in two lines: its prayer of this round, which leads to the first
/// screen, and the way it is connected, which leads to where that is set.
fn standing(ui: &mut Ui, cx: &Cx<'_>) -> Option<To> {
    let (lang, t) = (cx.lang, cx.t);
    let status = cx.snap.status.as_ref().filter(|_| cx.snap.node == Node::Running);
    let stage = home::stage_of(ui, cx, status);
    let ((key, light), way) = in_words(cx, &stage);
    let mut to = None;
    ui.add_space(9.0);
    let (rule, _) = ui.allocate_exact_size(vec2(ui.available_width(), 1.0), Sense::hover());
    ui.painter().hline(rule.shrink2(vec2(10.0, 0.0)).x_range(), rule.center().y, Stroke::new(1.0, t.edge));
    ui.add_space(8.0);
    let mut lines = vec![(key, To::Page(Page::Main)), (way, To::Page(Page::Set(Group::Connection)))];
    if cx.snap.offline {
        lines = vec![("status.offline", To::Page(Page::Main))];
    }
    for (n, (key, leads)) in lines.into_iter().enumerate() {
        let (rect, r) = ui.allocate_exact_size(vec2(ui.available_width(), 29.0), Sense::click());
        if r.hovered() {
            t.look.small.fill(ui.painter(), rect, t.raised);
        }
        let ink = if r.hovered() { t.ink } else { t.dim };
        let mark = pos2(rect.left() + 22.0, rect.center().y);
        if n == 0 && !cx.snap.offline {
            t.look.dot(ui.painter(), mark, 4.5, light);
        } else {
            let icon = match key {
                "status.tor" => "lock",
                "status.vpn" => "shield",
                "status.offline" => "wifi-off",
                _ => "globe",
            };
            let at = Rect::from_center_size(mark, vec2(15.0, 15.0));
            crate::ui::logo::icon(&mut ui.new_child(egui::UiBuilder::new().max_rect(at)), icon, 15.0, ink);
        }
        let words = tr(lang, key);
        let mut job = egui::text::LayoutJob::simple_singleline(words.into(), FontId::new(t.look.label, FontFamily::Proportional), ink);
        job.wrap = egui::text::TextWrapping::truncate_at_width(rect.width() - 46.0);
        let g = ui.painter().layout_job(job);
        ui.painter().galley(pos2(rect.left() + 42.0, rect.center().y - g.size().y / 2.0), g, ink);
        widgets::focus_ring(ui, rect.shrink(1.0), &r, &t, t.look.small);
        r.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, words));
        if r.on_hover_cursor(egui::CursorIcon::PointingHand).clicked() {
            to = Some(leads);
        }
    }
    to
}

/// The ways down the left as words beside strokes, from `at`: the open one's stroke longer
/// and lit.
pub(super) fn aside(ui: &Ui, cx: &mut Cx<'_>, at: Pos2) {
    let (lang, t) = (cx.lang, cx.t);
    let now = match here(ui, cx) {
        To::Page(Page::Main) if cx.has("picture") && !cx.snap.offline => To::Picture(*cx.mine),
        to => to,
    };
    let mut top = at.y;
    let (under, mut all) = (ui.painter().add(egui::Shape::Noop), Rect::NOTHING);
    let picture: Vec<(To, String)> =
        PICTURE.iter().filter(|_| cx.has("picture") && !cx.snap.offline).map(|(to, key)| (*to, tr(lang, key).to_string())).collect();
    let pages: Vec<(To, String)> = ways(cx)
        .into_iter()
        .filter(|w| picture.is_empty() || w.to != To::Page(Page::Main))
        .map(|w| (w.to, if w.waits > 0 { format!("{} {}", w.name, w.waits) } else { w.name }))
        .collect();
    // The lines come closer in a low window, so every way has its place.
    #[allow(clippy::cast_precision_loss, reason = "a handful of ways")]
    let one = ((ui.max_rect().bottom() - 8.0 - at.y - 18.0) / (picture.len() + pages.len()) as f32).clamp(26.0, 44.0);
    for (group, ways) in [picture, pages].iter().enumerate() {
        if group > 0 {
            top += 18.0;
        }
        for (to, name) in ways {
            let on = now == *to;
            let g = ui.painter().layout_no_wrap(name.clone(), FontId::new(t.look.label, FontFamily::Proportional), Color32::PLACEHOLDER);
            let rect = Rect::from_min_size(pos2(at.x, top), vec2(28.0 + g.size().x + 8.0, one));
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
            top += one;
        }
    }
    ui.painter().set(under, widgets::cleared(&t, all));
}

/// How tall the ways along the foot are.
pub(super) const TABS: f32 = 62.0;
/// The least room of one of them.
const TAB: f32 = 66.0;

/// The ways that have a place in a foot this wide, and the ones behind "More".
fn fold(all: Vec<Way>, width: f32) -> (Vec<Way>, Vec<Way>) {
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss, reason = "a handful of tabs")]
    let room = ((width / TAB) as usize).max(4);
    if all.len() <= room {
        return (all, Vec::new());
    }
    // The ones that matter most keep the menu's order.
    let mut order: Vec<u8> = all.iter().map(|w| w.first).collect();
    order.sort_unstable();
    let last = order.get(room - 2).copied().unwrap_or(0);
    let mut kept = 0;
    all.into_iter().partition(|w| {
        let has = w.first <= last && kept < room - 1;
        kept += usize::from(has);
        has
    })
}

/// The ways along the foot of a narrow window, as many as a thumb finds, and the rest
/// behind the last one.
pub(super) fn below(ui: &mut Ui, cx: &mut Cx<'_>) {
    let (lang, t) = (cx.lang, cx.t);
    let bar = ui.max_rect();
    ui.painter().hline(bar.x_range(), bar.top() + 0.5, Stroke::new(1.0, t.edge_strong));
    let bar = Rect::from_center_size(bar.center(), vec2(bar.width().min(760.0), bar.height()));
    let now = here(ui, cx);
    let (all, folded) = fold(ways(cx), bar.width());
    #[allow(clippy::cast_precision_loss, reason = "a handful of tabs")]
    let one = bar.width() / (all.len() + usize::from(!folded.is_empty())) as f32;
    let mut to = None;
    #[allow(clippy::cast_precision_loss, reason = "a handful of tabs")]
    let place = |n: usize| Rect::from_min_size(pos2(bar.left() + one * n as f32, bar.top()), vec2(one, bar.height()));
    for (n, w) in all.iter().enumerate() {
        if tab(ui, &t, place(n), w.icon, &w.name, w.waits, now == w.to).clicked() {
            to = Some(w.to);
        }
    }
    if !folded.is_empty() {
        let r = tab(ui, &t, place(all.len()), "ellipsis", tr(lang, "home.more"), folded.iter().map(|w| w.waits).sum(), folded.iter().any(|w| w.to == now));
        let round = if t.look.round { 14.0 } else { 0.0 };
        let frame = egui::Frame::new().corner_radius(round).fill(t.surface).stroke(Stroke::new(1.0, t.edge_strong)).inner_margin(egui::Margin::same(6));
        egui::Popup::menu(&r).align(egui::RectAlign::TOP_END).frame(frame).show(|ui| {
            ui.set_width(210.0);
            ui.spacing_mut().item_spacing.y = 0.0;
            for w in &folded {
                if widgets::way(ui, &t, w.icon, &w.name, w.waits, now == w.to, 48.0).clicked() {
                    to = Some(w.to);
                    ui.close();
                }
            }
        });
    }
    if let Some(to) = to {
        go(ui, cx, to);
    }
}

/// One of the ways along the foot: an icon over its name.
fn tab(ui: &mut Ui, t: &Tokens, rect: Rect, icon: &str, name: &str, waits: usize, on: bool) -> egui::Response {
    let r = ui.interact(rect, Id::unique(("tab", icon, name)), Sense::click()).on_hover_cursor(egui::CursorIcon::PointingHand);
    r.widget_info(|| egui::WidgetInfo::selected(egui::Role::Tab, true, on, name));
    let ink = if on || r.hovered() { t.ink } else { t.dim };
    let at = Rect::from_center_size(pos2(rect.center().x, rect.top() + 22.0), vec2(22.0, 22.0));
    crate::ui::logo::icon(&mut ui.new_child(egui::UiBuilder::new().max_rect(at)), icon, 22.0, if on { t.seal } else { ink });
    if waits > 0 {
        widgets::badge(ui, t, pos2(rect.center().x + 26.0, rect.top() + 14.0), waits);
    }
    let mut size = 11.5;
    let wide = ui.painter().layout_no_wrap(name.into(), FontId::new(size, FontFamily::Proportional), ink).size().x;
    size = (size * (rect.width() - 6.0) / wide.max(1.0)).clamp(10.0, size);
    let mut job = egui::text::LayoutJob::simple_singleline(name.into(), FontId::new(size, FontFamily::Proportional), ink);
    job.wrap = egui::text::TextWrapping::truncate_at_width(rect.width() - 2.0);
    let g = ui.painter().layout_job(job);
    ui.painter().galley(pos2(rect.center().x - g.size().x / 2.0, rect.top() + 46.0 - g.size().y / 2.0), g, ink);
    widgets::focus_ring(ui, rect.shrink(4.0), &r, t, t.look.small);
    r
}
