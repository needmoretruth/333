//! The name a new identity gets: every name's hash starts with three 3s, and
//! the first run lets the user look longer for one with six or nine, with the
//! time that takes at the speed this computer measured, then shows how the
//! search stands with a button that stops it and keeps the best name found
//! (`333-nano --threes N`, spec/stable.md 4.4). The mark such a name carries
//! shows on every node and gives no power.

use super::Cx;
use crate::catalog::{ago, count, say, tr};
use crate::ui::tokens;
use crate::ui::widgets::{button, option, para, section};
use egui::{Id, Label, RichText, Ui};
use n333_run_std::naming;
use std::sync::{Once, OnceLock};

/// The counts the window offers: the one every name has, and two steps more.
const CHOICES: [u8; 3] = [3, 6, 9];

/// Names this computer tries a second on all its threads, measured once on
/// a thread of its own (about a fifth of a second) the first time it is asked.
fn rate() -> Option<f64> {
    static RATE: OnceLock<f64> = OnceLock::new();
    static ASKED: Once = Once::new();
    ASKED.call_once(|| {
        std::thread::spawn(|| {
            let _ = RATE.set(naming::rate(naming::threads()));
        });
    });
    RATE.get().copied()
}

/// Seconds a search for `threes` takes on average at `rate`, as a person says it.
fn takes(cx: &Cx<'_>, threes: u8, rate: f64) -> String {
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss, reason = "a span shown to a person")]
    let s = naming::expected_seconds(threes, rate).round() as u64;
    ago(cx.lang, s.max(1))
}

/// The choice of how many 3s the name starts with; returns it.
pub(super) fn pick(ui: &mut Ui, cx: &Cx<'_>) -> u8 {
    let (lang, t) = (cx.lang, cx.t);
    let id = Id::unique("first-name-threes");
    // While a search runs, its count is the choice: also one the window started
    // again on opening, before this window was asked anything.
    let mut picked = standing(cx.home).map(|s| s.want).or_else(|| ui.data(|d| d.get_temp::<u8>(id))).unwrap_or(CHOICES[0]);
    section(ui, &t, tr(lang, "name.title"));
    ui.add_space(14.0);
    // While the nano searches, the speed it measured, so the two agree.
    let measured = standing(cx.home).map(|s| s.rate).or_else(rate);
    if measured.is_none() {
        ui.ctx().request_repaint_after(std::time::Duration::from_millis(200));
    }
    for (i, n) in CHOICES.into_iter().enumerate() {
        if i > 0 {
            ui.add_space(tokens::GAP);
        }
        let about = match (i, measured) {
            (0, _) => tr(lang, "name.plain").to_string(),
            (_, Some(r)) => say(lang, "name.takes", &[&takes(cx, n, r)]),
            (_, None) => tr(lang, "name.measuring").to_string(),
        };
        if option(ui, &t, &say(lang, "name.threes", &[&n.to_string()]), &about, picked == n).clicked() {
            picked = n;
        }
    }
    ui.data_mut(|d| d.insert_temp(id, picked));
    ui.add_space(8.0);
    para(ui, &t, tr(lang, "name.about"));
    picked
}

/// How the search stands, from the file the nano keeps in the home while it
/// looks: the count wanted, the best found, names tried and the rate.
struct Standing {
    want: u8,
    threes: u8,
    tried: u64,
    rate: f64,
}

fn standing(home: &std::path::Path) -> Option<Standing> {
    let text = std::fs::read_to_string(home.join("naming")).ok()?;
    let get = |key: &str| text.lines().find_map(|l| l.strip_prefix(key)?.strip_prefix(' ')).map(str::trim);
    Some(Standing {
        want: get("want")?.parse().ok()?,
        threes: get("threes")?.parse().ok()?,
        tried: get("tried")?.parse().ok()?,
        rate: get("rate")?.parse().ok()?,
    })
}

/// While the first run's search runs: how it stands and the button that stops
/// it with the best name found. Returns whether it showed.
pub(super) fn searching(ui: &mut Ui, cx: &Cx<'_>) -> bool {
    let Some(s) = standing(cx.home) else { return false };
    let (lang, t) = (cx.lang, cx.t);
    ui.ctx().request_repaint_after(std::time::Duration::from_millis(250));
    let line = say(lang, "name.looking", &[&s.want.to_string(), &takes(cx, s.want, s.rate)]);
    ui.add(Label::new(RichText::new(line).size(tokens::TEXT).color(t.ink)).wrap().selectable(false));
    ui.add_space(6.0);
    let best = say(lang, "name.best", &[&s.threes.to_string(), &count(s.tried)]);
    ui.add(Label::new(RichText::new(best).size(tokens::META).color(t.dim)).wrap().selectable(false));
    ui.add_space(14.0);
    let stopping = cx.home.join("naming.stop").exists();
    if button(ui, &t, tr(lang, if stopping { "name.stopping" } else { "name.stop" }), false, !stopping).clicked() {
        let _ = std::fs::write(cx.home.join("naming.stop"), b"");
    }
    true
}
