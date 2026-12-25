//! How the node connects: directly, through Tor, or through one VPN alone. The
//! same three choices, side by side, make a new node (the first run) and change a
//! running one (the Connection card), each saying what others then see. Nothing
//! is picked for the user, and picking is not connecting: the button under the
//! choices does it. A node that ran through Tor or a VPN keeps to it until then
//! (`n333_modkit::way`), so a press by mistake opens words, never a connection.
//!
//! A way through Tor or a VPN has a kill switch in the card, on unless its user
//! turns it off: what happens while Tor or the VPN is gone.
//!
//! The Connection card also switches the node itself off, on and on again.

use super::{BESIDE, Cx, explained, explained_from, manual, named, section_explained, setting, tor, vpn};
use crate::catalog::{say, tr};
use crate::entry::Pick;
use crate::link::{Node, Order};
use crate::status::Round;
use crate::ui::fonts::strong;
use crate::ui::tokens;
use crate::ui::widgets::{self, button, card, divider, option, para, quiet_button, row, switch};
use egui::{Id, RichText, Ui};
use n333_modkit::way::{State, Way};

/// The three choices.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Kind {
    Direct,
    Tor,
    Vpn,
}

/// What the user asked for with the choices so far.
pub(super) enum Asked {
    /// Nothing whole is picked yet.
    Nothing,
    /// This one, once the button under the choices is pressed.
    Ready(Pick),
    /// A panel of its own is open and has the buttons.
    Panel,
    /// This one, now: pressed in that panel.
    Now(Pick),
}

/// The key of the choice in the first run.
const FIRST: &str = "first";

fn kind_id(key: &str) -> Id {
    Id::unique(("way-kind", key))
}

fn vpn_id(key: &str) -> Id {
    Id::unique(("way-vpn", key))
}

/// The key of the Connection card's choices.
const CARD: &str = "card";

fn open_id() -> Id {
    Id::unique("way-open")
}

fn is_open(ui: &Ui) -> bool {
    ui.data(|d| d.get_temp::<bool>(open_id())).unwrap_or(false)
}

/// Opens the connection's page with its choices.
pub(super) fn seek(ui: &Ui) {
    set_open(ui, true);
    super::pages::open(ui, super::pages::Page::Way);
}

/// Opens the Connection card's choices, with nothing picked, or closes them.
fn set_open(ui: &Ui, open: bool) {
    ui.data_mut(|d| {
        d.insert_temp(open_id(), open);
        d.insert_temp(kind_id(CARD), None::<Kind>);
        d.insert_temp(vpn_id(CARD), None::<vpn::Picked>);
    });
    tor::close(ui, CARD);
}

/// Whether a Tor module is here to go through.
fn has_tor(cx: &Cx<'_>) -> bool {
    cx.snap.can_tor || cx.snap.installed.iter().any(|(n, _)| tor::is_tor(n))
}

/// Draws the three choices under `key`, and what the picked one asks; `save` is
/// the catalogue key of the bridge page's button, `warn` what to say under the
/// picked one before the user goes on.
fn choices(ui: &mut Ui, cx: &Cx<'_>, key: &str, save: &str, warn: impl Fn(&mut Ui, Kind)) -> Asked {
    let (lang, t) = (cx.lang, cx.t);
    let id = kind_id(key);
    let mut kind: Option<Kind> = ui.data(|d| d.get_temp::<Option<Kind>>(id)).flatten();
    let mut asked = Asked::Nothing;
    for (k, name, about) in [(Kind::Direct, "way.direct", "way.direct.about"), (Kind::Tor, "way.tor", "way.tor.about"), (Kind::Vpn, "way.vpn", "way.vpn.about")]
    {
        if k == Kind::Tor && !has_tor(cx) {
            continue;
        }
        if option(ui, &t, tr(lang, name), tr(lang, about), kind == Some(k)).clicked() && kind != Some(k) {
            kind = Some(k);
            tor::close(ui, key);
        }
        ui.add_space(tokens::GAP);
        if kind != Some(k) {
            continue;
        }
        let from = ui.cursor().top();
        warn(ui, k);
        asked = match k {
            Kind::Direct => Asked::Ready(Pick::Direct),
            Kind::Tor => match tor::under(ui, cx, key, save) {
                tor::Under::Closed => Asked::Ready(Pick::Tor(Vec::new())),
                tor::Under::Open => Asked::Panel,
                tor::Under::Go(bridges) => Asked::Now(Pick::Tor(bridges)),
            },
            Kind::Vpn => which_vpn(ui, cx, key),
        };
        // Something came under it: the next choice stands clear of that too.
        if ui.cursor().top() > from {
            ui.add_space(tokens::GAP);
        }
    }
    ui.data_mut(|d| d.insert_temp(id, kind));
    asked
}

/// The VPNs to pick from, under the VPN choice.
fn which_vpn(ui: &mut Ui, cx: &Cx<'_>, key: &str) -> Asked {
    let id = vpn_id(key);
    let mut picked: Option<vpn::Picked> = ui.data(|d| d.get_temp::<Option<vpn::Picked>>(id)).flatten();
    // The one VPN that is on is the one meant, also when it comes on meanwhile.
    picked = picked.or_else(|| vpn::on_now(ui));
    if let Some(p) = vpn::list(ui, cx, picked.as_ref().map_or("", |p| p.name.as_str())) {
        picked = Some(p);
    }
    let asked = picked.as_ref().map_or(Asked::Nothing, |p| Asked::Ready(Pick::Vpn(p.name.clone())));
    if let Some(p) = picked.as_ref().filter(|p| !p.looks_vpn) {
        widgets::note(ui, RichText::new(say(cx.lang, "way.vpn.other", &[&p.name])).size(cx.t.look.meta).color(cx.t.quiet));
    }
    ui.data_mut(|d| d.insert_temp(id, picked));
    asked
}

/// The three choices of the first run. While a name is `making` they show the way it
/// was begun with and cannot be pressed: another picked now would be shown and not
/// taken, and a user who picked Tor or a VPN would go in directly.
pub(super) fn first(ui: &mut Ui, cx: &Cx<'_>, making: bool) -> Asked {
    section_explained(ui, cx, /* i */ "way.title");
    para(ui, &cx.t, tr(cx.lang, if making { "way.making" } else { "way.first" }));
    ui.add_space(12.0);
    if making {
        begun(ui, cx);
    }
    ui.add_enabled_ui(!making, |ui| choices(ui, cx, FIRST, "first.bridge.save", |_, _| ())).inner
}

/// Picks the way the search under way was begun with, also when an earlier window began it.
fn begun(ui: &Ui, cx: &Cx<'_>) {
    let kept = std::fs::read_to_string(cx.home.join(crate::entry::SEARCH)).ok();
    let Some(pick) = kept.as_deref().and_then(crate::entry::Entry::from_kept).map(|e| e.pick) else { return };
    let kind = match &pick {
        Pick::Direct => Kind::Direct,
        Pick::Tor(_) => Kind::Tor,
        Pick::Vpn(_) => Kind::Vpn,
        // It has a page of its own, with no choice of a way.
        Pick::Offline => return,
    };
    ui.data_mut(|d| {
        d.insert_temp(kind_id(FIRST), Some(kind));
        if let Pick::Vpn(name) = pick {
            d.insert_temp(vpn_id(FIRST), Some(vpn::Picked { name, looks_vpn: true }));
        }
    });
    tor::close(ui, FIRST);
}

/// Nothing is picked in the first run yet. A VPN that is off is picked without
/// being whole, and says so itself.
pub(super) fn untouched(ui: &Ui) -> bool {
    ui.data(|d| d.get_temp::<Option<Kind>>(kind_id(FIRST))).flatten().is_none()
}

/// What others see once the node leaves the way it goes now for `to`: the title
/// and the body, or nothing where that shows nothing new.
fn leaving(cx: &Cx<'_>, to: Kind) -> Option<[&'static str; 2]> {
    let now = cx.snap.way.as_ref().map(|s| &s.way);
    match (now, to) {
        (Some(Way::Tor(_) | Way::Held(Some(_))), Kind::Direct) => Some(["leave.title", "leave.body"]),
        (Some(Way::Vpn), Kind::Direct) => Some(["leave.vpn.title", "leave.vpn.body"]),
        (Some(Way::Held(None)) | None, Kind::Direct) => Some(["leave.lost.title", "leave.lost.body"]),
        (Some(Way::Tor(_) | Way::Held(Some(_))), Kind::Vpn) => Some(["leave.to_vpn.title", "leave.to_vpn.body"]),
        _ => None,
    }
}

fn warn(ui: &mut Ui, cx: &Cx<'_>, to: Kind) {
    let Some([title, body]) = leaving(cx, to) else { return };
    let (lang, t) = (cx.lang, cx.t);
    widgets::banner(ui, &t, |ui| {
        widgets::note(ui, RichText::new(tr(lang, title)).family(strong()).size(t.look.text).color(t.ink));
        ui.add_space(4.0);
        para(ui, &t, tr(lang, body));
    });
    ui.add_space(tokens::GAP);
}

/// The way the node goes now: its name, and the VPN's.
pub(super) fn now(cx: &Cx<'_>) -> (&'static str, String) {
    let Some(s) = &cx.snap.way else { return ("way.none", String::new()) };
    let vpn = s.vpn.as_deref().and_then(n333_run_std::vpn::Choice::parse).map(|c| c.name).unwrap_or_default();
    match &s.way {
        Way::Direct => ("way.direct", String::new()),
        Way::Tor(_) => ("way.tor", vpn),
        Way::Vpn => ("way.vpn", vpn),
        Way::Held(_) => ("way.none", String::new()),
    }
}

/// Whether `pick` is the way the node goes already.
fn same(cx: &Cx<'_>, pick: &Pick) -> bool {
    let (key, vpn) = now(cx);
    match pick {
        Pick::Direct => key == "way.direct",
        Pick::Offline => false,
        Pick::Tor(bridges) => key == "way.tor" && bridges.is_empty(),
        Pick::Vpn(name) => key == "way.vpn" && *name == vpn,
    }
}

/// The choices of a node that has its name, and the button that takes the picked one.
fn change(ui: &mut Ui, cx: &mut Cx<'_>) {
    let (lang, t) = (cx.lang, cx.t);
    ui.add_space(4.0);
    let asked = choices(ui, cx, CARD, "tor.bridge.go", |ui, k| warn(ui, cx, k));
    let pick = match asked {
        Asked::Now(p) => Some(p),
        Asked::Ready(p) if !same(cx, &p) => {
            let mut label = match p {
                Pick::Direct | Pick::Offline => "way.go.direct",
                Pick::Tor(_) => "way.go.tor",
                Pick::Vpn(_) => "way.go.vpn",
            };
            ui.add_space(4.0);
            if p == Pick::Direct
                && let Some(back) = super::away::before_direct(ui, cx)
            {
                label = "names.direct.keep";
                if back {
                    set_open(ui, false);
                }
            }
            // Leaving Tor or the VPN is not what the screen asks for.
            let main = leaving(cx, Kind::Direct).is_none() || p != Pick::Direct;
            button(ui, &t, tr(lang, label), main, true).clicked().then_some(p)
        }
        _ => None,
    };
    ui.add_space(12.0);
    if let Some(p) = pick {
        set_open(ui, false);
        cx.orders.push(Order::Way(p));
    }
}

/// Tor through a VPN, for whoever wants both: a switch, and which VPN.
fn tor_vpn(ui: &mut Ui, cx: &mut Cx<'_>, vpn: &str) {
    let (lang, t) = (cx.lang, cx.t);
    let id = Id::unique("tor-vpn-open");
    let mut open = ui.data(|d| d.get_temp::<bool>(id)).unwrap_or(false);
    let on = !vpn.is_empty() || open;
    divider(ui, &t);
    let (name, about) = (tr(lang, "tor.vpn"), tr(lang, "tor.vpn.about"));
    if explained(ui, cx, /* i */ "tor.vpn", name, about, |ui| switch(ui, &t, Id::unique(("set", "tor.vpn")), on, true, name).clicked()) {
        open = !on;
        if !vpn.is_empty() {
            cx.orders.push(Order::TorVpn(None));
        } else if let Some(p) = vpn::on_now(ui).filter(|_| open) {
            open = false;
            cx.orders.push(Order::TorVpn(Some(p.name)));
        }
    }
    if on && let Some(p) = vpn::list(ui, cx, vpn) {
        open = false;
        cx.orders.push(Order::TorVpn(Some(p.name)));
    }
    ui.data_mut(|d| d.insert_temp(id, open));
}

/// Whether the window that asks before Tor's kill switch goes off is open.
fn asking_id() -> Id {
    Id::unique("kill-switch-ask")
}

/// The kill switch of the way the node goes. Turning it off through Tor asks once
/// first; for a VPN the sentence under it says what that does.
fn kill_switch(ui: &mut Ui, cx: &mut Cx<'_>, state: &State) {
    let (lang, t) = (cx.lang, cx.t);
    let (tor, on) = (state.way != Way::Vpn, state.kill_switch);
    let name = tr(lang, "kill");
    let about = tr(
        lang,
        match (tor, on) {
            (true, true) => "kill.tor.on",
            (true, false) => "kill.tor.off",
            (false, true) => "kill.vpn.on",
            (false, false) => "kill.vpn.off",
        },
    );
    divider(ui, &t);
    // The node's row under it has a button more before its switch.
    let pressed =
        explained_from(ui, cx, BESIDE + 110.0, /* i */ "kill", name, about, |ui| switch(ui, &t, Id::unique("kill-switch"), on, true, name).clicked());
    if pressed && on && tor {
        ui.data_mut(|d| d.insert_temp(asking_id(), true));
    } else if pressed {
        cx.orders.push(Order::KillSwitch(!on));
    }
    if on && ui.data(|d| d.get_temp::<bool>(asking_id())).unwrap_or(false) {
        let (title, body) = (tr(lang, "kill.ask.title"), tr(lang, "kill.ask.body"));
        match widgets::ask(ui, &t, asking_id(), title, body, tr(lang, "kill.ask.off"), tr(lang, "kill.ask.keep")) {
            Some(true) => cx.orders.push(Order::KillSwitch(false)),
            Some(false) => {}
            None => return,
        }
        ui.data_mut(|d| d.remove::<bool>(asking_id()));
    }
}

/// The way the node goes at this moment, where that is not the one its user chose.
fn meanwhile(cx: &Cx<'_>) -> Option<&'static str> {
    match cx.snap.status.as_ref().filter(|_| cx.snap.node == Node::Running)?.round? {
        Round::Soon => None,
        Round::Direct => Some("way.now.direct"),
        Round::Vpn => Some("way.now.vpn"),
    }
}

/// The node itself: off, on, and on again.
fn node(ui: &mut Ui, cx: &mut Cx<'_>) {
    let (lang, t) = (cx.lang, cx.t);
    let (name, about) = (tr(lang, "way.node"), tr(lang, "way.node.about"));
    let on = !matches!(cx.snap.node, Node::Stopped | Node::Stopping | Node::Failed(_));
    let steady = matches!(cx.snap.node, Node::Running | Node::Stopped | Node::Failed(_));
    let running = cx.snap.node == Node::Running;
    let (off_on, again) = explained(ui, cx, /* i */ "way.node", name, about, |ui| {
        let r = switch(ui, &t, Id::unique("node-switch"), on, steady, name).clicked();
        ui.add_space(4.0);
        (r, running && quiet_button(ui, &t, tr(lang, "button.restart")).clicked())
    });
    if off_on {
        cx.orders.push(if on { Order::Stop } else { Order::Start });
    } else if again {
        cx.orders.push(Order::Restart);
    }
}

/// The kind of the job that asks the node for its invitation.
const INVITE: &str = "invite";

/// The invitation of this node, made when asked for: it holds this computer's
/// address, so it never shows by itself.
fn invite(ui: &mut Ui, cx: &mut Cx<'_>) {
    if cx.snap.node != Node::Running {
        return;
    }
    let (lang, t) = (cx.lang, cx.t);
    let job = cx.snap.jobs.iter().find(|j| j.kind == INVITE).cloned();
    divider(ui, &t);
    let word = tr(lang, "way.invite.go");
    let busy = job.as_ref().is_some_and(|j| j.running);
    if setting(ui, cx, tr(lang, "way.invite"), tr(lang, "way.invite.about"), |ui| button(ui, &t, word, false, !busy).clicked()) {
        cx.orders.push(super::tools::order(INVITE, vec![INVITE.into()], None));
    }
    let Some(j) = job.filter(|j| !j.running) else { return };
    let said = j.said.trim();
    if j.ok && said.contains('@') {
        ui.add(egui::Label::new(RichText::new(said).family(egui::FontFamily::Monospace).size(t.look.label).color(t.ink)).wrap().selectable(true));
        ui.add_space(8.0);
        widgets::copy(ui, &t, said, (tr(lang, "copy"), tr(lang, "copied")));
        // An invitation names a node, not the network it is on.
        if let Some(genesis) = &cx.snap.settings.genesis {
            ui.add_space(8.0);
            ui.add(egui::Label::new(RichText::new(say(lang, "way.invite.own", &[genesis])).size(t.look.meta).color(t.dim)).wrap().selectable(true));
        }
    } else {
        widgets::note(ui, RichText::new(crate::catalog::from_nano(lang, said)).size(t.look.meta).color(t.quiet));
    }
    ui.add_space(14.0);
}

/// The Connection card.
pub(super) fn show(ui: &mut Ui, cx: &mut Cx<'_>) {
    let (lang, t) = (cx.lang, cx.t);
    let (mut key, vpn) = now(cx);
    let state = cx.snap.way.clone().filter(State::has_kill_switch);
    // Tor off and its kill switch too: Tor is still the way the user chose.
    if state.as_ref().is_some_and(|s| !s.kill_switch && matches!(s.way, Way::Held(_))) {
        key = "way.tor";
    }
    let meanwhile = meanwhile(cx).map(|k| tr(lang, k));
    let open = is_open(ui);
    if t.look.heads != crate::ui::look::Heads::Card {
        ui.add_space(f32::from(t.look.card_x));
    } else {
        section_explained(ui, cx, /* i */ "way.title");
    }
    card(ui, &t, |ui| {
        let pressed = row(
            ui,
            t.look.row,
            |ui| {
                named(ui, cx, key, RichText::new(tr(lang, key)).size(t.look.text));
                if !vpn.is_empty() {
                    ui.add_space(8.0);
                    widgets::line(ui, RichText::new(&vpn).size(t.look.meta).color(t.dim));
                }
                if let Some(m) = meanwhile {
                    ui.add_space(4.0);
                    widgets::line(ui, RichText::new(m).size(t.look.meta).color(t.quiet));
                }
            },
            |ui| quiet_button(ui, &t, tr(lang, if open { "way.close" } else { "way.change" })).clicked(),
        );
        if pressed {
            set_open(ui, !open);
        }
        manual::under(ui, cx, key);
        if let Some(Way::Tor(name)) = cx.snap.way.as_ref().map(|s| s.way.clone()) {
            super::modules::problems(ui, cx, &name);
        }
        if open {
            change(ui, cx);
        }
        if *cx.expert && !open && now(cx).0 == "way.tor" {
            tor_vpn(ui, cx, &vpn);
        }
        if let Some(s) = state.filter(|_| !open) {
            kill_switch(ui, cx, &s);
        }
        divider(ui, &t);
        node(ui, cx);
        invite(ui, cx);
    });
}
