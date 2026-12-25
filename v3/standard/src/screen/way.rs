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
//! The node itself is switched off, on and on again in the general settings ([`node`]).

use super::home::Stage;
use super::settings::{light, place};
use super::{Cx, section_explained, tor, vpn, with_mark};
use crate::catalog::{say, tr};
use crate::entry::Pick;
use crate::link::{Node, Order};
use crate::status::Round;
use crate::ui::fonts::strong;
use crate::ui::tokens;
use crate::ui::widgets::{self, Item, Tile, Work, button, card, divider, para, quiet_button};
use egui::{Id, RichText, Ui};
use n333_modkit::way::{State, Way};

/// The three choices.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Kind {
    Direct,
    Tor,
    Vpn,
}

/// Whether a way is picked on the first screen, whole or not.
pub(super) fn touched(ui: &Ui) -> bool {
    ui.data(|d| d.get_temp::<Option<Kind>>(kind_id(FIRST))).flatten().is_some()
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

/// The key of the choices in the settings.
const CARD: &str = "card";

/// Opens the connection's page with nothing picked.
pub(super) fn seek(ui: &Ui) {
    unpick(ui);
    super::pages::open(ui, super::pages::Page::Set(super::settings::Group::Connection));
}

/// Takes back what was picked in the settings.
fn unpick(ui: &Ui) {
    ui.data_mut(|d| {
        d.insert_temp(kind_id(CARD), None::<Kind>);
        d.insert_temp(vpn_id(CARD), None::<vpn::Picked>);
    });
    tor::close(ui, CARD);
}

/// Whether a Tor module is here to go through.
fn has_tor(cx: &Cx<'_>) -> bool {
    cx.snap.can_tor || cx.snap.installed.iter().any(|(n, _)| tor::is_tor(n))
}

/// The three ways: the key of each one's name, its sentence and its icon.
const WAYS: [(Kind, &str, &str, &str); 3] = [
    (Kind::Direct, "way.direct", "way.direct.about", "globe"),
    (Kind::Tor, "way.tor", "way.tor.about", "lock"),
    (Kind::Vpn, "way.vpn", "way.vpn.about", "shield"),
];

/// The three choices of the first run, beside each other where there is room, and under
/// them what the picked one asks.
fn choices(ui: &mut Ui, cx: &Cx<'_>) -> Asked {
    let (lang, t) = (cx.lang, cx.t);
    let id = kind_id(FIRST);
    let mut kind: Option<Kind> = ui.data(|d| d.get_temp::<Option<Kind>>(id)).flatten();
    let tiles = WAYS.map(|(k, name, about, icon)| {
        let there = k != Kind::Tor || has_tor(cx);
        Tile { icon, name: tr(lang, name), about: tr(lang, if there { about } else { "way.tor.missing" }), tag: "", picked: kind == Some(k), enabled: there }
    });
    let (pressed, _) = widgets::tiles(ui, &t, if ui.available_width() >= THREE { 3 } else { 1 }, &tiles);
    if let Some((k, ..)) = pressed.and_then(|n| WAYS.get(n)).filter(|(k, ..)| kind != Some(*k)) {
        kind = Some(*k);
        tor::close(ui, FIRST);
    }
    ui.data_mut(|d| d.insert_temp(id, kind));
    let Some(k) = kind else { return Asked::Nothing };
    if k != Kind::Direct {
        ui.add_space(tokens::GAP);
    }
    details(ui, cx, FIRST, k, "first.bridge.save")
}

/// What the way `kind` asks before it can be taken: a bridge, or which VPN.
fn details(ui: &mut Ui, cx: &Cx<'_>, key: &str, kind: Kind, save: &str) -> Asked {
    match kind {
        Kind::Direct => Asked::Ready(Pick::Direct),
        Kind::Tor => match tor::under(ui, cx, key, save) {
            tor::Under::Closed => Asked::Ready(Pick::Tor(Vec::new())),
            tor::Under::Open => Asked::Panel,
            tor::Under::Go(bridges) => Asked::Now(Pick::Tor(bridges)),
        },
        Kind::Vpn => which_vpn(ui, cx, key),
    }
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
    para(ui, &cx.t, tr(cx.lang, if making && super::name::busy(cx) { "way.making" } else { "way.first" }));
    ui.add_space(14.0);
    if making {
        begun(ui, cx);
    }
    ui.add_enabled_ui(!making, |ui| choices(ui, cx)).inner
}

const fn kind_of(pick: &Pick) -> Kind {
    match pick {
        // Without the internet there is a page of its own, with no choice of a way.
        Pick::Direct | Pick::Offline => Kind::Direct,
        Pick::Tor(_) => Kind::Tor,
        Pick::Vpn(_) => Kind::Vpn,
    }
}

/// Picks the way the search under way was begun with, also when an earlier window began it.
fn begun(ui: &Ui, cx: &Cx<'_>) {
    let kept = std::fs::read_to_string(cx.home.join(crate::entry::SEARCH)).ok();
    let Some(pick) = kept.as_deref().and_then(crate::entry::Entry::from_kept).map(|e| e.pick).filter(|p| *p != Pick::Offline) else { return };
    ui.data_mut(|d| {
        d.insert_temp(kind_id(FIRST), Some(kind_of(&pick)));
        if let Pick::Vpn(name) = pick {
            d.insert_temp(vpn_id(FIRST), Some(vpn::Picked { name, looks_vpn: true }));
        }
    });
    tor::close(ui, FIRST);
}

/// The key of what the first run still waits for before it can begin, `asked` being what
/// the choices came to.
pub(super) fn missing(ui: &Ui, asked: &Asked) -> &'static str {
    match (ui.data(|d| d.get_temp::<Option<Kind>>(kind_id(FIRST))).flatten(), asked) {
        (None, _) => "first.pick",
        (Some(Kind::Vpn), _) => "first.pick.vpn",
        (_, Asked::Panel) => "first.pick.bridge",
        _ => "",
    }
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

/// The least width the three ways stand beside each other in.
const THREE: f32 = 640.0;

/// The three ways of a node that has its name: the one it goes marked, one that cannot
/// be taken with the reason, and under them what the picked one asks and the button that
/// takes it. Picking connects nothing.
///
/// What a tile says of itself is what is so: a picked one is not the one in use until the
/// node goes that way.
fn ways(ui: &mut Ui, cx: &mut Cx<'_>, now: Option<Kind>) -> Option<Pick> {
    let (lang, t) = (cx.lang, cx.t);
    let id = kind_id(CARD);
    let mut kind: Option<Kind> = ui.data(|d| d.get_temp::<Option<Kind>>(id)).flatten();
    let changing = ui.data(|d| d.get_temp::<Going>(going_id())).filter(|g| !g.done).map(|g| kind_of(&g.pick));
    let real = match meanwhile(cx) {
        Some(Meanwhile::Direct) => Some(Kind::Direct),
        Some(Meanwhile::Vpn) => Some(Kind::Vpn),
        None => now,
    };
    let tag = |k: Kind| match (changing, kind) {
        (Some(c), _) if c == k => "way.changing",
        (Some(_), _) => "",
        _ if real == Some(k) => "way.used",
        _ if now == Some(k) => "way.waits",
        (_, Some(picked)) if picked == k => "way.unapplied",
        _ => "",
    };
    let tiles: Vec<Tile<'_>> = WAYS
        .iter()
        .map(|(k, name, about, icon)| {
            let there = *k != Kind::Tor || has_tor(cx);
            Tile {
                icon,
                name: tr(lang, name),
                about: tr(lang, if there { about } else { "way.tor.missing" }),
                tag: Some(tag(*k)).filter(|key| !key.is_empty()).map_or("", |key| tr(lang, key)),
                picked: kind.or(changing).or(now) == Some(*k),
                enabled: there,
            }
        })
        .collect();
    let columns = if ui.available_width() >= THREE { 3 } else { 1 };
    let (pressed, places) = widgets::tiles(ui, &t, columns, &tiles);
    for ((_, key, ..), rect) in WAYS.iter().zip(places) {
        light(ui, &t, key, rect, 0.0);
    }
    if let Some((k, ..)) = pressed.and_then(|n| WAYS.get(n)) {
        // The one that is used already is picked to change its bridge or its VPN.
        kind = if kind == Some(*k) && now == Some(*k) { None } else { Some(*k) };
        tor::close(ui, CARD);
    }
    ui.data_mut(|d| d.insert_temp(id, kind));
    let k = kind?;
    ui.add_space(16.0);
    asks(ui, cx, k)
}

/// What the picked way asks, and the button that takes it: the way to take, once pressed.
fn asks(ui: &mut Ui, cx: &mut Cx<'_>, k: Kind) -> Option<Pick> {
    let (lang, t) = (cx.lang, cx.t);
    warn(ui, cx, k);
    let pick = match details(ui, cx, CARD, k, "tor.bridge.go") {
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
                    unpick(ui);
                }
            }
            // Leaving Tor or the VPN is not what the screen asks for.
            let main = leaving(cx, Kind::Direct).is_none() || p != Pick::Direct;
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = tokens::GAP;
                let go = button(ui, &t, tr(lang, label), main, true).clicked();
                if button(ui, &t, tr(lang, "kill.ask.keep"), false, true).clicked() {
                    unpick(ui);
                }
                go
            })
            .inner
            .then_some(p)
        }
        _ => None,
    };
    if pick.is_some() {
        unpick(ui);
    }
    pick
}

/// A change of the way that was asked for here: which one, when, and whether the node
/// went that way since. It is shown until the page is left.
#[derive(Clone, Debug)]
struct Going {
    pick: Pick,
    since: f64,
    seen: f64,
    done: bool,
}

fn going_id() -> Id {
    Id::unique("way-going")
}

/// How long the page may be away before a change that is done is not told any more, and
/// how long an order may take to show in what the node says, in seconds.
const LEFT: f64 = 1.0;
const TAKEN: f64 = 2.0;

/// How the change asked for here goes, or how the node is connected now, and the button
/// that helps where it is not.
fn standing(ui: &mut Ui, cx: &mut Cx<'_>) {
    let now = ui.input(|i| i.time);
    let status = cx.snap.status.as_ref().filter(|_| cx.snap.node == Node::Running);
    let stage = super::home::stage_of(ui, cx, status);
    let mut going = ui.data(|d| d.get_temp::<Going>(going_id())).filter(|g| !(g.done && now - g.seen > LEFT));
    let mut retry = None;
    if let Some(g) = going.as_mut() {
        g.seen = now;
        match told(ui, cx, g, &stage) {
            Told::Going => {}
            Told::Retry => retry = Some(g.pick.clone()),
            Told::Elsewhere => going = None,
        }
    }
    if going.is_none() {
        stood(ui, cx, &stage);
    }
    ui.data_mut(|d| {
        if let Some(g) = going {
            d.insert_temp(going_id(), g);
        } else {
            d.remove::<Going>(going_id());
        }
    });
    if let Some(p) = retry {
        take(ui, cx, p);
    }
    ui.add_space(16.0);
}

/// What came of telling how a change goes.
enum Told {
    /// It was told.
    Going,
    /// It failed, and the user wants it tried again.
    Retry,
    /// It went that way, and something is in the way since: the node's own words tell it.
    Elsewhere,
}

/// How the change `g` goes: being done, done, or not done and why.
fn told(ui: &mut Ui, cx: &Cx<'_>, g: &mut Going, stage: &Stage) -> Told {
    let (lang, t) = (cx.lang, cx.t);
    let arrived = if let Pick::Tor(_) = &g.pick { now(cx).0 == "way.tor" } else { same(cx, &g.pick) };
    let fresh = g.seen - g.since < TAKEN;
    if let Some(why) = cx.snap.problem.as_ref().filter(|_| !fresh && !arrived) {
        let why = crate::catalog::from_nano(lang, why);
        let again = widgets::stand(ui, &t, Work::Failed, tr(lang, "way.failed"), &why, tr(lang, "button.retry"));
        return if again { Told::Retry } else { Told::Going };
    }
    let (doing, about, did) = match g.pick {
        Pick::Direct | Pick::Offline => ("way.going.direct", "", "way.done.direct"),
        Pick::Tor(_) => ("way.going.tor", "home.tor.under", "way.done.tor"),
        Pick::Vpn(_) => ("way.going.vpn", "", "way.done.vpn"),
    };
    if !fresh && arrived && stage.connected() {
        g.done = true;
        widgets::stand(ui, &t, Work::Done, tr(lang, did), "", "");
        return Told::Going;
    }
    if fresh || !arrived || (stage.seeking() && !g.done) {
        widgets::stand(ui, &t, Work::Running, tr(lang, doing), if about.is_empty() { "" } else { tr(lang, about) }, "");
        ui.ctx().request_repaint_after(std::time::Duration::from_millis(300));
        return Told::Going;
    }
    Told::Elsewhere
}

/// Asks the node to go the way `pick`, and tells here how it goes.
fn take(ui: &Ui, cx: &mut Cx<'_>, pick: Pick) {
    let now = ui.input(|i| i.time);
    ui.data_mut(|d| d.insert_temp(going_id(), Going { pick: pick.clone(), since: now, seen: now, done: false }));
    cx.orders.push(Order::Way(pick));
}

/// How the node is connected at this moment.
fn stood(ui: &mut Ui, cx: &mut Cx<'_>, stage: &Stage) {
    let (lang, t) = (cx.lang, cx.t);
    let Some((title, under, press)) = super::home::stood(cx, stage) else {
        let (title, under) = match (super::chrome::goes(cx, stage).0, meanwhile(cx)) {
            (_, Some(Meanwhile::Direct)) => ("way.now.direct", "way.is.direct.about"),
            (_, Some(Meanwhile::Vpn)) => ("way.now.vpn", ""),
            ("way.tor", _) => ("way.is.tor", "way.is.tor.about"),
            ("way.vpn", _) => ("way.is.vpn", "way.is.vpn.about"),
            _ => ("way.is.direct", "way.is.direct.about"),
        };
        widgets::stand(ui, &t, Work::Done, tr(lang, title), if under.is_empty() { "" } else { tr(lang, under) }, "");
        return;
    };
    let how = match stage {
        s if s.seeking() || *s == Stage::Stopping => Work::Running,
        s if s.alarm() == Some(true) => Work::Failed,
        _ => Work::Note,
    };
    let under = if let Stage::Failed(why) = stage { super::apply::why_off(lang, why, &cx.snap.settings) } else { under };
    let go = press.as_ref().map_or("", |(key, _)| tr(lang, key));
    if widgets::stand(ui, &t, how, &title, &under, go)
        && let Some((_, order)) = press
    {
        match order {
            Order::Way(pick) => take(ui, cx, pick),
            order => cx.orders.push(order),
        }
    }
}

/// The key of the way the node goes, for the list of the settings.
pub(super) fn now_named(cx: &Cx<'_>) -> String {
    tr(cx.lang, chosen(cx)).to_string()
}

/// The way the user chose: Tor stays that while it is off and its kill switch too.
fn chosen(cx: &Cx<'_>) -> &'static str {
    let loose = cx.snap.way.as_ref().is_some_and(|s| s.has_kill_switch() && !s.kill_switch && matches!(s.way, Way::Held(_)));
    if loose { "way.tor" } else { now(cx).0 }
}

/// Tor through a VPN, for whoever wants both: a switch, and which VPN.
fn tor_vpn(ui: &mut Ui, cx: &mut Cx<'_>, vpn: &str) {
    let (lang, t) = (cx.lang, cx.t);
    let id = Id::unique("tor-vpn-open");
    let mut open = ui.data(|d| d.get_temp::<bool>(id)).unwrap_or(false);
    let on = !vpn.is_empty() || open;
    divider(ui, &t);
    let (name, about) = (tr(lang, "tor.vpn"), tr(lang, "tor.vpn.about"));
    let item = Item::new(name).icon("layout-grid").about(about);
    if with_mark(ui, cx, "tor.vpn", item, |item, ui| item.switch(ui, &t, Id::unique(("set", "tor.vpn")), on, true)) {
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
    let item = Item::new(name).icon("shield-check").about(about);
    let pressed = with_mark(ui, cx, "kill", item, |item, ui| item.switch(ui, &t, Id::unique("kill-switch"), on, true));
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

/// The way the node goes while its own is gone and its kill switch is off.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Meanwhile {
    Direct,
    Vpn,
}

fn meanwhile(cx: &Cx<'_>) -> Option<Meanwhile> {
    match cx.snap.status.as_ref().filter(|_| cx.snap.node == Node::Running)?.round? {
        Round::Soon => None,
        Round::Direct => Some(Meanwhile::Direct),
        Round::Vpn => Some(Meanwhile::Vpn),
    }
}

/// The node itself: off, on, and on again.
pub(super) fn node(ui: &mut Ui, cx: &mut Cx<'_>) {
    let (lang, t) = (cx.lang, cx.t);
    let on = !matches!(cx.snap.node, Node::Stopped | Node::Stopping | Node::Failed(_));
    let steady = matches!(cx.snap.node, Node::Running | Node::Stopped | Node::Failed(_));
    place(ui, &t, "way.node", |ui| {
        let item = Item::new(tr(lang, "way.node")).icon("zap").about(tr(lang, "way.node.about"));
        if with_mark(ui, cx, "way.node", item, |item, ui| item.switch(ui, &t, Id::unique("node-switch"), on, steady)) {
            cx.orders.push(if on { Order::Stop } else { Order::Start });
        }
    });
    if on {
        divider(ui, &t);
        place(ui, &t, "button.restart", |ui| {
            let busy = !steady;
            let item = Item::new(tr(lang, "button.restart")).icon("refresh-cw").value(if busy { tr(lang, "restart.going") } else { "" });
            if busy {
                item.show(ui, &t);
            } else if item.about(tr(lang, "restart.about")).with(ui, &t, |ui| quiet_button(ui, &t, tr(lang, "restart.go")).clicked()) {
                cx.orders.push(Order::Restart);
            }
        });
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
    let word = tr(lang, "way.invite.go");
    let busy = job.as_ref().is_some_and(|j| j.running);
    let item = Item::new(tr(lang, "way.invite")).icon("mail").about(tr(lang, "way.invite.about"));
    if item.with(ui, &t, |ui| button(ui, &t, word, false, !busy).clicked()) {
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

/// The connection: how it is now, the three ways, what holds everything back while the
/// way is gone, and the invitation.
pub(super) fn show(ui: &mut Ui, cx: &mut Cx<'_>) {
    let (lang, t) = (cx.lang, cx.t);
    ui.add_space(12.0);
    standing(ui, cx);
    let used = chosen(cx);
    let kind = WAYS.iter().find(|w| w.1 == used).map(|w| w.0);
    let vpn = now(cx).1;
    let pick = place(ui, &t, "way.title", |ui| ways(ui, cx, kind));
    if let Some(p) = pick {
        take(ui, cx, p);
    }
    if !vpn.is_empty() {
        ui.add_space(10.0);
        widgets::note(ui, RichText::new(say(lang, "way.through", &[&vpn])).size(t.look.meta).color(t.dim));
    }
    // What stops it was said at the top; these are the module's own lines, as it wrote them.
    if let Some(Way::Tor(name)) = cx.snap.way.as_ref().map(|s| s.way.clone()).filter(|_| *cx.expert) {
        ui.add_space(10.0);
        super::modules::problems(ui, cx, &name);
    }
    ui.add_space(tokens::GAP * 2.0);
    card(ui, &t, |ui| {
        place(ui, &t, "kill", |ui| match cx.snap.way.clone().filter(State::has_kill_switch) {
            Some(s) => kill_switch(ui, cx, &s),
            None => {
                let item = Item::new(tr(lang, "kill")).icon("shield-check").about(tr(lang, "kill.direct"));
                with_mark(ui, cx, "kill", item, |item, ui| item.switch(ui, &t, Id::unique("kill-switch"), false, false));
            }
        });
        if *cx.expert && now(cx).0 == "way.tor" {
            tor_vpn(ui, cx, &vpn);
        }
        if cx.snap.node == Node::Running {
            divider(ui, &t);
            place(ui, &t, "way.invite", |ui| invite(ui, cx));
        }
    });
}
