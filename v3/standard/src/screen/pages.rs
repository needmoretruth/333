//! The pages behind the first screen, by the header: this node's name, the
//! believers, the connection and the settings; from the settings on to handing
//! 333 on ([`super::share`]), its writings ([`super::read`]) and the version
//! ([`super::update`]), and from the name to its backup ([`super::backup`]). Each takes the window over, with a way
//! back at its top.

use super::{Cx, backup, chrome, explained, heads, manual, me, names, read, share, tag, update, way};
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
    /// The version, and newer ones.
    Update,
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
    if matches!(page, Page::Share | Page::Read) && !carried(cx) { Page::Main } else { page }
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
        Page::Share | Page::Read | Page::Update => Page::Settings,
        Page::Backup => Page::Name,
        page => page,
    }
}

/// Goes to `page` from wherever the user is, the manual too.
pub(super) fn go(ui: &Ui, cx: &mut Cx<'_>, page: Page) {
    if current(ui, cx) == Page::Backup {
        backup::close(ui, cx);
    }
    manual::leave(ui.ctx());
    open(ui, page);
}

/// Whether the window has room for the ways to the pages down its left.
pub(super) fn aside(ctx: &egui::Context) -> bool {
    let whole = ctx.content_rect().size();
    whole.x >= 820.0 && whole.y >= 600.0
}

/// Draws the open page.
pub(super) fn show(ui: &mut Ui, cx: &mut Cx<'_>) {
    let page = current(ui, cx);
    let line = !chrome::has_header(cx);
    // The ways that are always there lead back from a page of their own.
    let deep = matches!(page, Page::Share | Page::Read | Page::Backup | Page::Update);
    ui.add_space(if line && !deep { 20.0 } else { 12.0 });
    // The writings have a page of their own under the list: back leads there first.
    if (deep || !line) && edge_button(ui, &cx.t, tr(cx.lang, "page.back")).clicked() && !(page == Page::Read && read::close(ui)) {
        if page == Page::Backup {
            backup::close(ui, cx);
        }
        let back = match page {
            Page::Backup => Page::Name,
            Page::Share | Page::Read | Page::Update => Page::Settings,
            _ => Page::Main,
        };
        open(ui, back);
    }
    ui.add_space(8.0);
    if let Some((_, key)) = DOORS.iter().find(|(p, _)| *p == page) {
        heads::show(ui, cx, page, key);
    }
    match page {
        Page::Name => {
            me::show(ui, cx);
        }
        Page::Believers => believers(ui, cx),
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
        Page::Update => update::show(ui, cx),
        Page::Read => read::show(ui, cx),
        Page::Main => {}
    }
}

/// The header's ways to the pages.
const DOORS: [(Page, &str); 4] = [(Page::Name, "names.own"), (Page::Believers, "home.believers"), (Page::Way, "home.way"), (Page::Settings, "home.settings")];

/// The words of the header that lead to the pages, from the right.
pub(super) fn menu(ui: &mut Ui, cx: &mut Cx<'_>) {
    let reading = manual::reading(ui.ctx());
    let open_page = current(ui, cx);
    let need = |ui: &Ui, pad: f32| {
        let words = DOORS.iter().map(|d| d.1).chain(["manual.title"]);
        words.map(|key| widgets::menu_width(ui, &cx.t, tr(cx.lang, key), pad)).sum::<f32>() + tokens::GAP * 1.5 + logo::LOCKUP
    };
    let room = ui.available_width();
    let pad = if need(ui, 13.0) <= room { 13.0 } else { 4.0 };
    // Where even close together the words and the lockup have no room for it, the
    // manual is among the answers of the first screen.
    let fits = need(ui, pad) <= room;
    let between = std::mem::replace(&mut ui.spacing_mut().item_spacing.x, 0.0);
    if fits && widgets::menu_word(ui, &cx.t, tr(cx.lang, "manual.title"), reading, pad).clicked() {
        if reading {
            manual::leave(ui.ctx());
        } else {
            manual::go(ui.ctx(), None, 0);
        }
    }
    for (page, key) in DOORS.into_iter().rev() {
        let on = page == open_page
            || matches!(open_page, Page::Share | Page::Read | Page::Update) && page == Page::Settings
            || open_page == Page::Backup && page == Page::Name;
        if widgets::menu_word(ui, &cx.t, tr(cx.lang, key), on && !reading, pad).clicked() {
            go(ui, cx, if page == open_page && !reading { Page::Main } else { page });
        }
    }
    ui.spacing_mut().item_spacing.x = between;
}

/// How many names the page lists.
const LISTED: usize = 333;

/// The believers: how many there are, what they say of themselves, and the names
/// this node knows.
fn believers(ui: &mut Ui, cx: &Cx<'_>) {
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
    let mut known: Vec<_> = s.names.iter().filter(|n| n.own || n.believer || n.praying).collect();
    let about = if s.exact {
        say(lang, "home.believers.all", &[&count(all.max(1))])
    } else {
        say(lang, "home.believers.about", &[&count(all), &count(known.len() as u64)])
    };
    widgets::para(ui, &t, &about);
    tag::sample(ui, cx);
    names::show(ui, cx);
    known.sort_by(|a, b| b.own.cmp(&a.own).then_with(|| a.id.cmp(&b.id)));
    section(ui, &t, tr(lang, "home.names"));
    card(ui, &t, |ui| {
        for (i, n) in known.iter().take(LISTED).enumerate() {
            if i > 0 {
                divider(ui, &t);
            }
            widgets::row(
                ui,
                t.look.control,
                |ui| {
                    if n.own {
                        widgets::line(ui, RichText::new(tr(lang, "home.me")).family(strong()).size(t.look.meta).color(t.seal_ink));
                        ui.add_space(6.0);
                    }
                    widgets::line(ui, RichText::new(&n.id).family(FontFamily::Monospace).size(t.look.meta).color(t.ink));
                },
                |ui| widgets::copy(ui, &t, &n.id, (tr(lang, "copy"), tr(lang, "copied"))),
            );
        }
    });
    if known.len() > LISTED {
        ui.add_space(tokens::GAP);
        widgets::para(ui, &t, &say(lang, "home.names.more", &[&count((known.len() - LISTED) as u64)]));
    }
}

/// Whether the app came with what hands 333 on.
pub(super) fn carried(cx: &Cx<'_>) -> bool {
    cx.snap.installed.iter().any(|(n, _)| n == MODULE)
}

/// The card that leads to handing 333 on and its writings.
pub(super) fn doors(ui: &mut Ui, cx: &Cx<'_>) {
    let (lang, t) = (cx.lang, cx.t);
    section(ui, &t, tr(lang, "section.whole"));
    card(ui, &t, |ui| {
        for (i, (page, name, about, press)) in
            [(Page::Share, "share.title", "share.about", "share.open"), (Page::Read, "read.scripture", "read.by", "read.open")].into_iter().enumerate()
        {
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
