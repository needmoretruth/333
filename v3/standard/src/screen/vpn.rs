//! Picking the VPN the node goes through from this computer's network
//! interfaces (`n333_run_std::vpn`): under the VPN choice of [`super::way`], and
//! for Tor through a VPN.

use super::Cx;
use crate::catalog::tr;
use crate::ui::tokens;
use crate::ui::widgets::{self, choice};
use egui::{Id, RichText, ScrollArea, Ui};
use n333_run_std::vpn::{Seen, interfaces};

/// The most height the list of interfaces takes before it scrolls, in points.
const LIST_MOST: f32 = 220.0;

/// How often the list of interfaces is read again while it shows, in seconds.
const LOOK_EVERY: f64 = 2.0;

/// The interface the user picked.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct Picked {
    /// Its name.
    pub(super) name: String,
    /// Whether it looks like a VPN's.
    pub(super) looks_vpn: bool,
}

impl Picked {
    fn of(s: &Seen) -> Self {
        Self { name: s.name.clone(), looks_vpn: s.looks_vpn() }
    }
}

/// The VPN that is on now, when there is just one.
pub(super) fn on_now(ui: &Ui) -> Option<Picked> {
    let list = seen(ui);
    let mut on = list.iter().filter(|s| s.looks_vpn() && s.tunnel().is_some()).map(Picked::of);
    on.next().filter(|_| on.next().is_none())
}

/// The interfaces of this computer, read again every [`LOOK_EVERY`] seconds.
fn seen(ui: &Ui) -> Vec<Seen> {
    let id = Id::unique("vpn-seen");
    let now = ui.input(|i| i.time);
    let kept: Option<(f64, Vec<Seen>)> = ui.data(|d| d.get_temp(id));
    match kept {
        Some((at, list)) if now - at < LOOK_EVERY => list,
        _ => {
            let list = interfaces();
            ui.data_mut(|d| d.insert_temp(id, (now, list.clone())));
            ui.ctx().request_repaint_after(std::time::Duration::from_secs_f64(LOOK_EVERY));
            list
        }
    }
}

/// The word at the right of an interface in the list: on or off, and its address.
fn second(cx: &Cx<'_>, s: &Seen) -> String {
    let state = tr(cx.lang, if s.tunnel().is_some() { "vpn.up" } else { "vpn.down" });
    match s.v4().map(|a| a.to_string()).or_else(|| s.v6().map(|a| a.to_string())) {
        Some(a) => format!("{state}  {a}"),
        None => state.to_string(),
    }
}

/// The list of network connections to pick the VPN from: only what can be a VPN
/// and the one `picked`, the rest (the home network's own) behind a button. The
/// one picked now, if one was.
pub(super) fn list(ui: &mut Ui, cx: &Cx<'_>, picked: &str) -> Option<Picked> {
    let (lang, t) = (cx.lang, cx.t);
    let list = seen(ui);
    ui.add_space(4.0);
    if !list.iter().any(|s| s.looks_vpn() && s.tunnel().is_some()) {
        // A notice, as the shared banner: none of these can be the VPN now.
        widgets::banner(ui, &t, |ui| ui.add(egui::Label::new(RichText::new(tr(lang, "vpn.none")).size(tokens::LABEL).color(t.ink)).wrap()));
        ui.add_space(8.0);
    }
    let all_id = Id::unique("vpn-all");
    let all = ui.data(|m| m.get_temp::<bool>(all_id)).unwrap_or(false);
    let shown = |s: &&Seen| all || s.looks_vpn() || s.name == picked;
    let hidden = list.iter().filter(|s| !s.looks_vpn() && s.name != picked).count();
    // The list is as tall as its rows up to a limit, from the frame they change:
    // a scroll area left to measure them itself grows a frame or more late.
    let missing = !picked.is_empty() && !list.iter().any(|s| s.name == picked);
    let rows = usize::from(missing) + list.iter().filter(shown).count();
    let tall = (rows as f32 * (tokens::CONTROL_SM + ui.spacing().item_spacing.y)).min(LIST_MOST);
    let mut now = None;
    ScrollArea::vertical().max_height(LIST_MOST).min_scrolled_height(tall).id_salt("vpn-list").show(ui, |ui| {
        // The VPN picked and off now stays in the list, at the top.
        if missing {
            choice(ui, &t, picked, tr(lang, "vpn.down"), true);
        }
        for s in list.iter().filter(shown) {
            if choice(ui, &t, &s.name, &second(cx, s), s.name == picked).clicked() {
                now = Some(Picked::of(s));
            }
        }
    });
    if hidden > 0 {
        ui.add_space(4.0);
        if widgets::quiet_button(ui, &t, tr(lang, if all { "vpn.only" } else { "vpn.all" })).clicked() {
            ui.data_mut(|m| m.insert_temp(all_id, !all));
        }
    }
    ui.add_space(8.0);
    now
}
