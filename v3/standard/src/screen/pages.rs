//! The pages behind the first screen, by the header: this node's name, the
//! believers, the connection and the settings; from the settings on to handing
//! 333 on ([`super::share`]), its writings ([`super::read`]) and the version
//! ([`super::update`]), and from the name to its backup ([`super::backup`]). Each takes the window over, with a way
//! back at its top.

use super::{
    Cx, apart, backup, chrome, explained, files, heads, letters, machine, manual, me, moving, names, nodes, parts, plugins, read, share, tag, tools, update,
    way,
};
use crate::catalog::{count, say, tr};
use crate::ui::fonts::strong;
use crate::ui::logo;
use crate::ui::look::{Heads, Picture};
use crate::ui::tokens;
use crate::ui::widgets::{self, button, card, divider, edge_button, section};
use egui::{Align, FontFamily, Id, Rect, RichText, Ui, vec2};

/// What the window shows.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) enum Page {
    /// The first screen.
    #[default]
    Main,
    /// This node's name, what it says of itself and the way to the backup.
    Name,
    /// The believers this node knows, and what they say of themselves.
    Believers,
    /// The letters, and what is written to everyone.
    Letters,
    /// How the node connects, and the node's switch.
    Way,
    /// The language and the look, the modules, handing 333 on, expert mode.
    Settings,
    /// Handing 333 on.
    Share,
    /// The writings.
    Read,
    /// The name's backup.
    Backup,
    /// The nodes of the name, here and on other computers.
    Nodes,
    /// Going on under a new name.
    Move,
    /// Signing any file, and the place one that came is put in.
    Files,
    /// The names whose keys are on a computer without the internet.
    Apart,
    /// The version, and newer ones.
    Update,
    /// The plugins.
    Plugins,
    /// What 333 takes of this computer.
    Machine,
    /// The commands behind expert mode.
    Tools,
    /// A page a plugin brings, by a number of its path ([`own`]).
    Own(u64),
}

/// The number of the plugin's page at `path`.
fn own(path: &str) -> u64 {
    egui::Id::unique(("plugin-page", path)).value()
}

fn id() -> Id {
    Id::unique("page")
}

/// The module the first two pages speak through.
pub(super) const MODULE: &str = "share";

/// The page last opened.
pub(super) fn open_now(ctx: &egui::Context) -> Page {
    ctx.data(|d| d.get_temp(id())).unwrap_or_default()
}

/// Opens `page` from its top.
pub(super) fn open(ui: &Ui, page: Page) {
    ui.data_mut(|d| {
        d.insert_temp(id(), page);
        d.insert_temp(id().with("top"), true);
    });
    ui.ctx().request_repaint();
}

/// Shows the next frame from its top (another writing on the same page).
pub(super) fn to_top(ui: &Ui) {
    ui.data_mut(|d| d.insert_temp(id().with("top"), true));
    ui.ctx().request_repaint();
}

/// The page open now: the first screen again when the module a page speaks through was removed.
fn current(ui: &Ui, cx: &Cx<'_>) -> Page {
    let page: Page = ui.data(|d| d.get_temp(id())).unwrap_or_default();
    let there = match page {
        Page::Share => carried(cx) && cx.has("share"),
        Page::Read => carried(cx) && cx.has("scripture"),
        Page::Believers => cx.has("believers"),
        Page::Update => cx.has("update"),
        Page::Letters => letters::on(cx),
        Page::Files | Page::Apart => files::there(cx) && !cx.snap.offline,
        Page::Way | Page::Nodes => !cx.snap.offline,
        Page::Tools => *cx.expert && cx.has("expert"),
        Page::Own(n) => cx.snap.plugins.plan.screens.iter().any(|s| s.place == "page" && own(&s.path) == n),
        _ => true,
    };
    if there { page } else { Page::Main }
}

/// Whether the open page takes more of a wide window than rows do.
pub(super) fn wide(ui: &Ui, cx: &Cx<'_>) -> bool {
    current(ui, cx) == Page::Letters
}

/// Whether the first screen shows; brings the next one to its top when asked.
pub(super) fn is_home(ui: &mut Ui, cx: &Cx<'_>) -> bool {
    if ui.data_mut(|d| d.remove_temp::<bool>(id().with("top"))).is_some() {
        let top = Rect::from_min_size(ui.min_rect().min, vec2(1.0, 1.0));
        ui.scroll_to_rect_animation(top, Some(Align::TOP), egui::style::ScrollAnimation::none());
    }
    current(ui, cx) == Page::Main
}

/// The way of the menu the open page belongs to.
pub(super) fn section_of(ui: &Ui, cx: &Cx<'_>) -> Page {
    match current(ui, cx) {
        Page::Share | Page::Read | Page::Update | Page::Machine | Page::Tools => Page::Settings,
        Page::Backup | Page::Nodes | Page::Move | Page::Files | Page::Apart => Page::Name,
        page => page,
    }
}

/// Goes to `page` from wherever the user is, the manual too.
pub(super) fn go(ui: &Ui, cx: &mut Cx<'_>, page: Page) {
    left(ui, cx, current(ui, cx));
    manual::leave(ui.ctx());
    open(ui, page);
}

/// Whether the window has room for the ways to the pages down its left.
pub(super) fn aside(ctx: &egui::Context) -> bool {
    let whole = ctx.content_rect().size();
    whole.x >= 820.0 && whole.y >= 600.0
}

/// Lets go of what `page` holds of the backup as the user leaves it.
fn left(ui: &Ui, cx: &mut Cx<'_>, page: Page) {
    match page {
        Page::Backup => backup::close(ui, cx),
        Page::Move => moving::close(ui),
        Page::Files | Page::Apart | Page::Main => files::found::close(ui, cx),
        _ => {}
    }
}

/// Goes to what `page` is under.
fn back(ui: &Ui, cx: &mut Cx<'_>, page: Page) {
    left(ui, cx, page);
    let back = match page {
        Page::Backup | Page::Nodes | Page::Move | Page::Files => Page::Name,
        Page::Apart => Page::Nodes,
        Page::Share | Page::Read | Page::Update | Page::Plugins | Page::Machine | Page::Tools => Page::Settings,
        _ => Page::Main,
    };
    open(ui, back);
}

/// Whether a page lies under another: it begins with the way back.
const fn is_deep(page: Page) -> bool {
    match page {
        Page::Share | Page::Read | Page::Backup | Page::Nodes | Page::Move | Page::Files | Page::Apart => true,
        Page::Update | Page::Plugins | Page::Machine | Page::Tools => true,
        Page::Main | Page::Name | Page::Believers | Page::Letters | Page::Way | Page::Settings | Page::Own(_) => false,
    }
}

/// Draws the open page.
pub(super) fn show(ui: &mut Ui, cx: &mut Cx<'_>) {
    let page = current(ui, cx);
    let line = !chrome::has_header(cx);
    // The ways that are always there lead back from a page of their own.
    let over = page == Page::Letters && letters::deep(ui);
    let deep = over || is_deep(page);
    ui.add_space(if line && !deep { 20.0 } else { 12.0 });
    // The writings have a page of their own under the list: back leads there first.
    if (deep || !line && page != Page::Main)
        && edge_button(ui, &cx.t, tr(cx.lang, "page.back")).clicked()
        && !(page == Page::Read && read::close(ui) || over && letters::close(ui))
    {
        back(ui, cx, page);
    }
    ui.add_space(8.0);
    if let Some((_, key)) = DOORS.iter().find(|(p, _)| *p == page && !over) {
        heads::show(ui, cx, page, key);
    }
    match page {
        Page::Name => {
            me::show(ui, cx);
        }
        Page::Believers => believers(ui, cx),
        Page::Letters => letters::show(ui, cx),
        Page::Way => way::show(ui, cx),
        Page::Settings => {
            heads::title(ui, cx, "home.settings");
            if cx.t.look.heads != Heads::Card {
                ui.add_space(f32::from(cx.t.look.card_x) + 8.0);
            }
            super::settings(ui, cx);
        }
        Page::Share => share::show(ui, cx),
        Page::Backup => backup::show(ui, cx),
        Page::Nodes => nodes::show(ui, cx),
        Page::Move => moving::show(ui, cx),
        Page::Files => files::show(ui, cx),
        Page::Apart => apart::show(ui, cx),
        Page::Update => update::show(ui, cx),
        Page::Read => read::show(ui, cx),
        Page::Plugins => plugins::show(ui, cx),
        Page::Machine => machine::show(ui, cx),
        Page::Tools => tools::show(ui, cx),
        Page::Own(n) => brought(ui, cx, n),
        // The first screen of a computer without the internet is a page of rows.
        Page::Main => apart::desk(ui, cx),
    }
}

/// The page a plugin brought.
fn brought(ui: &mut Ui, cx: &mut Cx<'_>, n: u64) {
    let plan = std::sync::Arc::clone(&cx.snap.plugins.plan);
    if let Some(s) = plan.screens.iter().find(|s| s.place == "page" && own(&s.path) == n) {
        // Whoever is making it looks here, not at the page of the plugins.
        if s.path.split('/').next().is_some_and(|id| plan.plugins.iter().any(|p| p.entry.id == id && p.entry.making.is_some())) {
            plugins::went_wrong(ui, cx);
        }
        section(ui, &cx.t, s.name.get(cx.lang.code()));
        parts::one(ui, cx, s);
    }
}

/// The header's ways to the pages.
const DOORS: [(Page, &str); 5] = [
    (Page::Name, "names.own"),
    (Page::Believers, "home.believers"),
    (Page::Letters, "letters.title"),
    (Page::Way, "home.way"),
    (Page::Settings, "home.settings"),
];

/// The ways to the pages that are there, by their names: those plugins bring stand
/// after the app's own.
pub(super) fn ways(cx: &Cx<'_>) -> Vec<(Page, String)> {
    let there = |p: Page| match p {
        Page::Believers | Page::Letters | Page::Way if cx.snap.offline => false,
        Page::Believers => cx.has("believers"),
        Page::Letters => letters::on(cx),
        _ => true,
    };
    let name = |p: Page, key: &str| if p == Page::Letters { letters::way(cx) } else { tr(cx.lang, key).to_string() };
    let own_ones = DOORS.iter().filter(|d| there(d.0)).map(|(p, key)| (*p, name(*p, key)));
    let brought = cx.snap.plugins.plan.screens.iter().filter(|s| s.place == "page");
    own_ones.chain(brought.map(|s| (Page::Own(own(&s.path)), s.name.get(cx.lang.code()).chars().take(24).collect()))).collect()
}

/// Keeps whether the ways of the window had room for the pages plugins bring: those
/// they had none for are in the settings ([`added`]).
pub(super) fn had_room(ui: &Ui, fits: bool) {
    ui.data_mut(|d| d.insert_temp(id().with("fits"), fits));
}

/// How wide the mark is that the ways without room are behind.
pub(super) const FOLDED: f32 = 36.0;

/// How many of ways this `wide` have room, from the first; the rest are behind a mark.
pub(super) fn fitting(wide: &[f32], room: f32) -> usize {
    if wide.iter().sum::<f32>() <= room {
        return wide.len();
    }
    let mut left = room - FOLDED;
    let fits = wide.iter().take_while(|w| {
        left -= **w;
        left >= 0.0
    });
    fits.count().max(1)
}

/// The ways a narrow window has no room for, behind the mark `r` drawn in `ink`: the
/// one chosen. A dot says that there are letters to read among them.
pub(super) fn more<T: Copy>(ui: &mut Ui, cx: &Cx<'_>, r: &egui::Response, ink: egui::Color32, folded: &[(T, String)], on: impl Fn(T) -> bool) -> Option<T> {
    let t = cx.t;
    let mark = Rect::from_center_size(r.rect.center(), vec2(18.0, 18.0));
    logo::icon(&mut ui.new_child(egui::UiBuilder::new().max_rect(mark)), "ellipsis", 18.0, ink);
    let news = letters::on(cx) && folded.iter().any(|(_, word)| *word == letters::way(cx) && word != tr(cx.lang, "letters.title"));
    if news {
        ui.painter().circle_filled(mark.right_top() + vec2(1.0, 1.0), 3.5, t.seal);
    }
    r.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, tr(cx.lang, "home.more")));
    let round = if t.look.round { 12.0 } else { 0.0 };
    let frame = egui::Frame::new().corner_radius(round).fill(t.surface).stroke(egui::Stroke::new(1.0, t.edge_strong));
    let frame = frame.inner_margin(egui::Margin::symmetric(8, 6));
    let mut to = None;
    egui::Popup::menu(&r.clone().on_hover_cursor(egui::CursorIcon::PointingHand)).frame(frame).show(|ui| {
        for (way, word) in folded {
            if widgets::menu_word(ui, &t, word, on(*way), 12.0).clicked() {
                to = Some(*way);
            }
        }
    });
    to
}

/// The words of the header that lead to the pages, from the right.
pub(super) fn menu(ui: &mut Ui, cx: &mut Cx<'_>) {
    let reading = manual::reading(ui.ctx());
    let open_page = current(ui, cx);
    let doors = ways(cx);
    let the_manual = cx.has("manual").then(|| tr(cx.lang, "manual.title"));
    let need = |ui: &Ui, pad: f32| {
        let words = doors.iter().map(|d| d.1.as_str()).chain(the_manual);
        words.map(|word| widgets::menu_width(ui, &cx.t, word, pad)).sum::<f32>() + tokens::GAP * 1.5 + logo::LOCKUP
    };
    let room = ui.available_width();
    let pad = if need(ui, 13.0) <= room { 13.0 } else { 4.0 };
    // Where even close together the words and the lockup have no room for it, the
    // manual is among the answers of the first screen.
    let fits = need(ui, pad) <= room;
    let between = std::mem::replace(&mut ui.spacing_mut().item_spacing.x, 0.0);
    if fits && the_manual.is_some() && widgets::menu_word(ui, &cx.t, tr(cx.lang, "manual.title"), reading, pad).clicked() {
        if reading {
            manual::leave(ui.ctx());
        } else {
            manual::go(ui.ctx(), None, 0);
        }
    }
    // Those a narrow window has no room for are in its settings ([`added`]).
    had_room(ui, fits);
    let mut doors = doors;
    doors.retain(|d| fits || !matches!(d.0, Page::Own(_)));
    // The app's own that still have no room are behind one more word, the last ones first.
    let wide: Vec<f32> = doors.iter().map(|d| widgets::menu_width(ui, &cx.t, &d.1, pad)).collect();
    let folded = doors.split_off(if fits { doors.len() } else { fitting(&wide, room - tokens::GAP * 1.5 - logo::LOCKUP) });
    let on = |page: Page| {
        !reading
            && (page == open_page
                || matches!(open_page, Page::Share | Page::Read | Page::Update | Page::Plugins | Page::Machine | Page::Tools) && page == Page::Settings
                || matches!(open_page, Page::Backup | Page::Nodes | Page::Move | Page::Files | Page::Apart) && page == Page::Name)
    };
    let mut to = None;
    if !folded.is_empty() {
        let here = folded.iter().any(|d| on(d.0));
        let (rect, r) = ui.allocate_exact_size(vec2(FOLDED, cx.t.look.control), egui::Sense::click());
        let ink = if here || r.hovered() { cx.t.ink } else { cx.t.dim };
        widgets::focus_ring(ui, rect, &r, &cx.t, cx.t.look.small);
        to = more(ui, cx, &r, ink, &folded, on);
    }
    for (page, word) in doors.into_iter().rev() {
        if widgets::menu_word(ui, &cx.t, &word, on(page), pad).clicked() {
            to = Some(page);
        }
    }
    if let Some(page) = to {
        go(ui, cx, if page == open_page && !reading { Page::Main } else { page });
    }
    ui.spacing_mut().item_spacing.x = between;
}

/// The pages plugins bring, where the header had no room for them.
pub(super) fn added(ui: &mut Ui, cx: &Cx<'_>) {
    let (lang, t) = (cx.lang, cx.t);
    if ui.data(|d| d.get_temp::<bool>(id().with("fits"))).unwrap_or(true) {
        return;
    }
    for s in cx.snap.plugins.plan.screens.iter().filter(|s| s.place == "page") {
        ui.add_space(t.look.gap_card);
        let name: String = s.name.get(lang.code()).chars().take(60).collect();
        let press = |ui: &mut Ui| button(ui, &t, tr(lang, "plugins.open"), false, true).clicked();
        let open_it = card(ui, &t, |ui| widgets::row(ui, t.look.row, |ui| drop(widgets::line(ui, RichText::new(name).size(t.look.text))), press));
        if open_it {
            open(ui, Page::Own(own(&s.path)));
        }
    }
}

/// Opens the page called `word` as the window opens (`--page`).
pub fn open_at(ctx: &egui::Context, word: &str) {
    let page = match word {
        "plugins" => Page::Plugins,
        "settings" => Page::Settings,
        "connection" => Page::Way,
        "believers" => Page::Believers,
        "name" => Page::Name,
        "nodes" => Page::Nodes,
        "move" => Page::Move,
        "files" => Page::Files,
        "offline" => Page::Apart,
        "letters" => Page::Letters,
        "update" => Page::Update,
        "machine" => Page::Machine,
        "tools" => Page::Tools,
        _ => return,
    };
    ctx.data_mut(|d| d.insert_temp(id(), page));
}

/// How many names the page lists.
const LISTED: usize = 333;

/// One name of the list; whether a letter to it was asked for.
fn known_name(ui: &mut Ui, cx: &Cx<'_>, n: &crate::status::Name, first: bool) -> bool {
    let (lang, t) = (cx.lang, cx.t);
    let mut write = false;
    widgets::row(
        ui,
        t.look.control,
        |ui| {
            if n.mine {
                widgets::line(ui, RichText::new(tr(lang, if first { "home.me" } else { "nodes.mine" })).family(strong()).size(t.look.meta).color(t.seal_ink));
                ui.add_space(6.0);
            }
            if let Some(word) = cx.letters.view().called(&n.id) {
                widgets::line(ui, RichText::new(word).family(strong()).size(t.look.meta).color(t.ink));
                ui.add_space(6.0);
            }
            widgets::line(ui, RichText::new(&n.id).family(FontFamily::Monospace).size(t.look.meta).color(t.ink));
        },
        |ui| {
            ui.spacing_mut().item_spacing.x = 0.0;
            widgets::copy(ui, &t, &n.id, (tr(lang, "copy"), tr(lang, "copied")));
            write = letters::on(cx) && !n.own && widgets::quiet_button(ui, &t, tr(lang, "letters.write")).clicked();
        },
    );
    if let Some(was) = me::was(cx, n) {
        ui.add_space(-6.0);
        widgets::line(ui, RichText::new(was).size(t.look.meta).color(t.dim));
        ui.add_space(10.0);
    }
    write
}

/// The believers: how many there are, what they say of themselves, and the names
/// this node knows.
fn believers(ui: &mut Ui, cx: &mut Cx<'_>) {
    let (lang, t) = (cx.lang, cx.t);
    heads::title(ui, cx, "home.believers");
    if t.look.heads != Heads::Card {
        ui.add_space(16.0);
    }
    if t.look.heads == Heads::Drawing {
        let said = if matches!(t.look.picture, Picture::Pillars(_)) { t.look.says(lang, "light") } else { tr(lang, "pillar.light") };
        widgets::para(ui, &t, said);
    }
    let Some(s) = cx.snap.status.as_ref() else { return };
    let all = s.believers.unwrap_or(if s.exact { s.active } else { s.estimate });
    let mut known: Vec<_> = s.names.iter().filter(|n| n.mine || n.believer || n.praying).collect();
    let about = if s.exact {
        say(lang, "home.believers.all", &[&count(lang, all.max(1))])
    } else {
        say(lang, "home.believers.about", &[&count(lang, all), &count(lang, known.len() as u64)])
    };
    widgets::para(ui, &t, &about);
    tag::sample(ui, cx);
    names::show(ui, cx);
    // This node's own first, in the order it has them, then its user's elsewhere.
    known.sort_by(|a, b| (b.own, b.mine).cmp(&(a.own, a.mine)).then_with(|| if a.own { std::cmp::Ordering::Equal } else { a.id.cmp(&b.id) }));
    let mut to = None;
    section(ui, &t, tr(lang, "home.names"));
    card(ui, &t, |ui| {
        for (i, n) in known.iter().take(LISTED).enumerate() {
            if i > 0 {
                divider(ui, &t);
            }
            if known_name(ui, cx, n, i == 0) {
                to = Some(n.id.clone());
            }
        }
    });
    if known.len() > LISTED {
        ui.add_space(tokens::GAP);
        widgets::para(ui, &t, &say(lang, "home.names.more", &[&count(lang, (known.len() - LISTED) as u64)]));
    }
    if let Some(name) = to {
        letters::write_to(ui, cx, &name);
    }
}

/// Whether the app came with what hands 333 on.
pub(super) fn carried(cx: &Cx<'_>) -> bool {
    cx.snap.installed.iter().any(|(n, _)| n == MODULE)
}

/// The card that leads to handing 333 on and its writings.
pub(super) fn doors(ui: &mut Ui, cx: &Cx<'_>) {
    let (lang, t) = (cx.lang, cx.t);
    let ways = [(Page::Share, "share", "share.title", "share.about", "share.open"), (Page::Read, "scripture", "read.scripture", "read.by", "read.open")];
    let ways: Vec<_> = ways.into_iter().filter(|w| cx.has(w.1)).collect();
    if ways.is_empty() {
        return;
    }
    section(ui, &t, tr(lang, "section.whole"));
    card(ui, &t, |ui| {
        for (i, (page, _, name, about, press)) in ways.into_iter().enumerate() {
            if i > 0 {
                divider(ui, &t);
            }
            let pressed = explained(ui, cx, name, tr(lang, name), tr(lang, about), |ui| button(ui, &t, tr(lang, press), false, true).clicked());
            if pressed {
                open(ui, page);
            }
        }
    });
}
