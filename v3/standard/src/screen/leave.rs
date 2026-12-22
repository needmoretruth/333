//! Leaving Tor. A node that ran through Tor shows this computer's IP address the
//! moment it connects without it, and nothing takes that back, so the window
//! says what others then see and asks: under the Tor module's row when its switch
//! goes off (Tor stays on meanwhile), and in the state card of a node held back
//! because its Tor is off (`n333_modkit::way`). A press by mistake opens words,
//! never a connection. The switch pressed again closes them.

use super::{Cx, tor};
use crate::catalog::tr;
use crate::link::Order;
use crate::ui::fonts::strong;
use crate::ui::tokens;
use crate::ui::widgets::{self, button, para};
use egui::{Id, RichText, Ui, vec2};

/// The key of the state card's panel (a module's is keyed by its name).
const HELD: &str = "held";

fn panel_id(key: &str) -> Id {
    Id::unique(("leave-panel", key))
}

fn is_open(ui: &Ui, key: &str) -> bool {
    ui.data(|d| d.get_temp::<bool>(panel_id(key))).unwrap_or(false)
}

fn set_open(ui: &Ui, key: &str, open: bool) {
    ui.data_mut(|d| d.insert_temp(panel_id(key), open));
}

/// Whether switching `name` off asks first: the node goes through it.
fn asks(cx: &Cx<'_>, name: &str) -> bool {
    cx.snap.through_tor.as_deref() == Some(name)
}

/// What switching `name` off does: opens the question, or closes it when it is
/// open, for the module the node goes through (`true`); nothing here for others.
pub(super) fn holds(ui: &Ui, cx: &Cx<'_>, name: &str) -> bool {
    let asked = asks(cx, name);
    if asked {
        set_open(ui, name, !is_open(ui, name));
    }
    asked
}

/// What the user chose.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Choice {
    /// Tor: it stays on, or comes back.
    Tor,
    /// Tor off and no connection.
    Stay,
    /// Without Tor.
    Leave,
}

/// The question under module `name`'s row, while it is open.
pub(super) fn panel(ui: &mut Ui, cx: &mut Cx<'_>, name: &str) {
    if !tor::is_tor(name) || !is_open(ui, name) {
        return;
    }
    if !asks(cx, name) {
        // Tor went off meanwhile, here or on the command line.
        set_open(ui, name, false);
        return;
    }
    // Under the VPN lock the node goes on through the VPN, and nowhere else.
    let vpn = cx.snap.vpn_way;
    let words = if vpn { ["leave.vpn.title", "leave.vpn.body", "leave.vpn.go"] } else { ["leave.title", "leave.body", "leave.go"] };
    let Some(choice) = question(ui, cx, words, Some("leave.keep"), !vpn) else { return };
    set_open(ui, name, false);
    match choice {
        Choice::Tor => {}
        Choice::Leave if !vpn => cx.orders.push(Order::Direct),
        Choice::Stay | Choice::Leave => cx.orders.push(Order::Switch(name.to_string(), false)),
    }
}

/// The two ways on of a node held back, in the state card: Tor on again, or
/// without it, which asks first.
pub(super) fn ways(ui: &mut Ui, cx: &mut Cx<'_>) {
    let (lang, t) = (cx.lang, cx.t);
    let has_tor = cx.snap.can_tor || cx.snap.installed.iter().any(|(n, _)| tor::is_tor(n));
    let on = has_tor.then_some("leave.tor_on");
    ui.add_space(12.0);
    let choice = if is_open(ui, HELD) {
        question(ui, cx, ["leave.title", "leave.body", "leave.go"], on, false)
    } else {
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing = vec2(tokens::GAP, tokens::GAP);
            let tor = on.is_some_and(|key| button(ui, &t, tr(lang, key), true, true).clicked());
            if button(ui, &t, tr(lang, "leave.without"), false, true).clicked() {
                set_open(ui, HELD, true);
            }
            tor.then_some(Choice::Tor)
        })
        .inner
    };
    let Some(choice) = choice else { return };
    set_open(ui, HELD, false);
    cx.orders.push(if choice == Choice::Leave { Order::Direct } else { Order::TorOn });
}

/// What others see once the node leaves Tor (`words`: the title, the body, the
/// button that leaves), with `tor` on the main button, and `stay`: Tor off with
/// no connection, as a link.
fn question(ui: &mut Ui, cx: &Cx<'_>, words: [&str; 3], tor: Option<&str>, stay: bool) -> Option<Choice> {
    let (lang, t) = (cx.lang, cx.t);
    let [title, body, go] = words.map(|k| tr(lang, k));
    let mut choice = None;
    widgets::banner(ui, &t, |ui| {
        widgets::note(ui, RichText::new(title).family(strong()).size(tokens::TEXT).color(t.ink));
        ui.add_space(4.0);
        para(ui, &t, body);
        if stay {
            ui.add_space(6.0);
            if widgets::word_link(ui, &t, tr(lang, "leave.stay")).clicked() {
                choice = Some(Choice::Stay);
            }
        }
        ui.add_space(tokens::GAP * 1.5);
        if let Some(main) = widgets::choices(ui, &t, tor.map(|key| tr(lang, key)), go) {
            choice = Some(if main { Choice::Tor } else { Choice::Leave });
        }
    });
    ui.add_space(tokens::GAP);
    choice
}
