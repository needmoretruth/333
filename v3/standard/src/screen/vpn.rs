//! The VPN lock in the expert settings: a switch, and the VPN to go through
//! picked from this computer's network interfaces (`n333_run_std::vpn`). It
//! applies when the node starts, as every expert setting does.

use super::draft::{Draft, Wrong};
use super::{Cx, setting};
use crate::catalog::tr;
use crate::ui::tokens;
use crate::ui::widgets::{self, card, choice, divider, picker, section, switch};
use egui::{Id, RichText, ScrollArea, Ui};
use n333_run_std::vpn::{Seen, interfaces};

/// The most height the list of interfaces takes before it scrolls, in points.
const LIST_MOST: f32 = 220.0;

/// How often the list of interfaces is read again while the card shows, in seconds.
const LOOK_EVERY: f64 = 2.0;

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
    let state = tr(cx.lang, if s.tunnel().is_some() { "set.vpn.up" } else { "set.vpn.down" });
    match s.v4().map(|a| a.to_string()).or_else(|| s.v6().map(|a| a.to_string())) {
        Some(a) => format!("{state}  {a}"),
        None => state.to_string(),
    }
}

/// The VPN card.
pub(super) fn vpn_card(ui: &mut Ui, cx: &mut Cx<'_>, d: &mut Draft, wrong: &[Wrong]) {
    let (lang, t) = (cx.lang, cx.t);
    section(ui, &t, tr(lang, "set.vpn.section"));
    card(ui, &t, |ui| {
        let (name, about) = (tr(lang, "set.vpn"), tr(lang, "set.vpn.about"));
        let on = d.vpn_on;
        if setting(ui, cx, "set.vpn", name, about, |ui| switch(ui, &t, Id::unique(("set", "set.vpn")), on, true, name).clicked()) {
            d.vpn_on = !on;
            // Switched on with none picked: the VPN that is on now, if one is.
            if d.vpn_on
                && d.vpn.is_empty()
                && let Some(s) = seen(ui).into_iter().find(|s| s.looks_vpn() && s.tunnel().is_some())
            {
                (d.vpn, d.vpn_addr) = (s.name.clone(), n333_run_std::vpn::Choice::of(&s).addr);
            }
        }
        if !d.vpn_on {
            return;
        }
        divider(ui, &t);
        let open_id = Id::unique("vpn-open");
        let open = ui.data(|m| m.get_temp::<bool>(open_id)).unwrap_or(false);
        let shown = if d.vpn.is_empty() { tr(lang, "set.vpn.pick").to_string() } else { d.vpn.clone() };
        let (which, which_about) = (tr(lang, "set.vpn.which"), tr(lang, "set.vpn.which.about"));
        let clicked = setting(ui, cx, "set.vpn.which", which, which_about, |ui| picker(ui, &t, &shown, 180.0, open).clicked());
        let mut open = open ^ clicked;
        if wrong.contains(&Wrong::Vpn) && !open {
            widgets::note(ui, RichText::new(tr(lang, "set.vpn.bad")).size(tokens::META).color(t.bad));
            ui.add_space(8.0);
        }
        if open && list(ui, cx, d) {
            open = false;
        }
        ui.data_mut(|m| m.insert_temp(open_id, open));
    });
}

/// The list of network connections to pick the VPN from: only what can be a
/// VPN and the one picked, the rest (the home network's own) behind a button.
/// True when one was picked.
fn list(ui: &mut Ui, cx: &Cx<'_>, d: &mut Draft) -> bool {
    let (lang, t) = (cx.lang, cx.t);
    let mut picked_now = false;
    let list = seen(ui);
    ui.add_space(4.0);
    if !list.iter().any(|s| s.looks_vpn() && s.tunnel().is_some()) {
        // A notice, as the shared banner: none of these can be the VPN now.
        widgets::banner(ui, &t, |ui| ui.add(egui::Label::new(RichText::new(tr(lang, "set.vpn.none")).size(tokens::LABEL).color(t.ink)).wrap()));
        ui.add_space(8.0);
    }

    let all_id = Id::unique("vpn-all");
    let all = ui.data(|m| m.get_temp::<bool>(all_id)).unwrap_or(false);
    let hidden = list.iter().filter(|s| !s.looks_vpn() && s.name != d.vpn).count();
    // The list is as tall as its rows up to a limit, from the frame they change:
    // a scroll area left to measure them itself grows a frame or more late.
    let missing = usize::from(!d.vpn.is_empty() && !list.iter().any(|s| s.name == d.vpn));
    let rows = missing + list.iter().filter(|s| all || s.looks_vpn() || s.name == d.vpn).count();
    let tall = (rows as f32 * (tokens::CONTROL_SM + ui.spacing().item_spacing.y)).min(LIST_MOST);
    ScrollArea::vertical().max_height(LIST_MOST).min_scrolled_height(tall).id_salt("vpn-list").show(ui, |ui| {
        // The VPN picked and off now stays in the list, at the top.
        if !d.vpn.is_empty() && !list.iter().any(|s| s.name == d.vpn) {
            choice(ui, &t, &d.vpn, tr(lang, "set.vpn.down"), true);
        }
        let picked = d.vpn.clone();
        for s in list.iter().filter(|s| all || s.looks_vpn() || s.name == picked) {
            if choice(ui, &t, &s.name, &second(cx, s), s.name == d.vpn).clicked() {
                (d.vpn, d.vpn_addr) = (s.name.clone(), n333_run_std::vpn::Choice::of(s).addr);
                picked_now = true;
            }
        }
    });
    if hidden > 0 {
        ui.add_space(4.0);
        let label = tr(lang, if all { "set.vpn.only" } else { "set.vpn.all" });
        if widgets::quiet_button(ui, &t, label).clicked() {
            ui.data_mut(|m| m.insert_temp(all_id, !all));
        }
    }
    ui.add_space(8.0);
    picked_now
}
