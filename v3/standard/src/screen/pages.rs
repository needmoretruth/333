//! The pages behind the main screen: handing 333 on ([`super::share`]) and its
//! writings ([`super::read`]). Each takes the window over, with a way back at
//! its top; the main screen leads to them from one card.

use super::{Cx, read, share};
use crate::catalog::tr;
use crate::ui::tokens;
use crate::ui::widgets::{self, button, card, divider, quiet_button, section};
use egui::{Align, Id, Rect, RichText, Ui, vec2};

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
}

fn id() -> Id {
    Id::unique("page")
}

/// The module both pages speak through.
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
    if page == Page::Main || !carried(cx) {
        return false;
    }
    ui.add_space(12.0);
    // The writings have a page of their own under the list: back leads there first.
    if flush(ui, |ui| quiet_button(ui, &cx.t, tr(cx.lang, "page.back")).clicked()) && !(page == Page::Read && read::close(ui)) {
        open(ui, Page::Main);
    }
    ui.add_space(8.0);
    match page {
        Page::Share => share::show(ui, cx),
        _ => read::show(ui, cx),
    }
    true
}

/// Quiet buttons whose words start at the page's edge: their own padding stands
/// out into the margin.
pub(super) fn flush<R>(ui: &mut Ui, buttons: impl FnOnce(&mut Ui) -> R) -> R {
    ui.horizontal(|ui| {
        ui.add_space(-tokens::PAD_SM);
        buttons(ui)
    })
    .inner
}

fn carried(cx: &Cx<'_>) -> bool {
    cx.snap.installed.iter().any(|(n, _)| n == MODULE)
}

/// The card of the main screen that leads to both.
pub(super) fn doors(ui: &mut Ui, cx: &Cx<'_>) {
    if !carried(cx) {
        return;
    }
    let (lang, t) = (cx.lang, cx.t);
    section(ui, &t, tr(lang, "section.whole"));
    card(ui, &t, |ui| {
        for (i, (page, name, press)) in [(Page::Share, "share.title", "share.open"), (Page::Read, "read.scripture", "read.open")].into_iter().enumerate() {
            if i > 0 {
                divider(ui, &t);
            }
            let pressed = widgets::row(
                ui,
                tokens::ROW,
                |ui| {
                    widgets::line(ui, RichText::new(tr(lang, name)).size(tokens::TEXT));
                },
                |ui| button(ui, &t, tr(lang, press), false, true).clicked(),
            );
            if pressed {
                open(ui, page);
            }
        }
    });
}
