//! The pages behind the main screen: handing 333 on ([`super::share`]), its
//! writings ([`super::read`]), the name's backup ([`super::backup`]) and the version
//! ([`super::update`]). Each takes the window over, with a way back at
//! its top.

use super::{Cx, backup, read, setting, share, update};
use crate::catalog::tr;
use crate::ui::widgets::{button, card, divider, edge_button, section};
use egui::{Align, Id, Rect, Ui, vec2};

/// What the window shows.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) enum Page {
    /// The node and its modules.
    #[default]
    Main,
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

/// Draws the open page; `false` when it is the main screen.
pub(super) fn show(ui: &mut Ui, cx: &mut Cx<'_>) -> bool {
    let page: Page = ui.data(|d| d.get_temp(id())).unwrap_or_default();
    if ui.data_mut(|d| d.remove_temp::<bool>(id().with("top"))).is_some() {
        let top = Rect::from_min_size(ui.min_rect().min, vec2(1.0, 1.0));
        ui.scroll_to_rect_animation(top, Some(Align::TOP), egui::style::ScrollAnimation::none());
    }
    // The module was removed while its page was open.
    if page == Page::Main || !matches!(page, Page::Backup | Page::Update) && !carried(cx) {
        return false;
    }
    ui.add_space(12.0);
    // The writings have a page of their own under the list: back leads there first.
    if edge_button(ui, &cx.t, tr(cx.lang, "page.back")).clicked() && !(page == Page::Read && read::close(ui)) {
        if page == Page::Backup {
            backup::close(ui, cx);
        }
        open(ui, Page::Main);
    }
    ui.add_space(8.0);
    match page {
        Page::Share => share::show(ui, cx),
        Page::Backup => backup::show(ui, cx),
        Page::Update => update::show(ui, cx),
        _ => read::show(ui, cx),
    }
    true
}

fn carried(cx: &Cx<'_>) -> bool {
    cx.snap.installed.iter().any(|(n, _)| n == MODULE)
}

/// The card of the main screen that leads to handing 333 on and its writings.
pub(super) fn doors(ui: &mut Ui, cx: &Cx<'_>) {
    if !carried(cx) {
        return;
    }
    let (lang, t) = (cx.lang, cx.t);
    section(ui, &t, tr(lang, "section.whole"));
    card(ui, &t, |ui| {
        for (i, (page, name, about, press)) in
            [(Page::Share, "share.title", "share.about", "share.open"), (Page::Read, "read.scripture", "read.by", "read.open")].into_iter().enumerate()
        {
            if i > 0 {
                divider(ui, &t);
            }
            let pressed = setting(ui, cx, tr(lang, name), tr(lang, about), |ui| button(ui, &t, tr(lang, press), false, true).clicked());
            if pressed {
                open(ui, page);
            }
        }
    });
}
