//! The name a new identity gets: every name's hash starts with three 3s, and
//! the first run lets the user look longer for one with six or nine, with the
//! time that takes at the speed this computer measured, then shows how the
//! search stands with a button that stops it and keeps the best name found
//! (`333-nano --threes N`, spec/stable.md 4.4). Each choice is the digits the
//! hash will start with; every node shows them and they give no power.

use super::Cx;
use crate::catalog::{count, rough, say, tr};
use crate::ui::tokens;
use crate::ui::widgets::{button, option, para, section, wait_bar};
use egui::{Id, Label, RichText, Ui};
use n333_run_std::naming;
use std::sync::{Once, OnceLock};

/// The counts the window offers: the one every name has, and two steps more.
const CHOICES: [u8; 3] = [3, 6, 9];

/// What [`rate`] measured.
static RATE: OnceLock<f64> = OnceLock::new();

/// Names this computer tries a second on all its threads, measured once on
/// a thread of its own (about a third of a second) the first time it is asked.
fn rate() -> Option<f64> {
    static ASKED: Once = Once::new();
    ASKED.call_once(|| {
        std::thread::spawn(|| {
            let _ = RATE.set(naming::rate(naming::threads()));
        });
    });
    RATE.get().copied()
}

/// Seconds a search for `threes` takes on average at `rate`, roughly, as a
/// person says an estimate ("about 5 hours").
fn takes(cx: &Cx<'_>, threes: u8, rate: f64) -> String {
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss, reason = "a span shown to a person")]
    let s = naming::expected_seconds(threes, rate).round() as u64;
    rough(cx.lang, s.max(1))
}

/// The choice of how many 3s the name starts with, under `title`; returns it.
pub(super) fn pick(ui: &mut Ui, cx: &Cx<'_>, title: &str) -> u8 {
    let (lang, t) = (cx.lang, cx.t);
    let id = Id::unique("first-name-threes");
    // While a search runs, its count is the choice: also one the window started
    // again on opening, before this window was asked anything.
    let mut picked = standing(cx.home).map(|s| s.want).or_else(|| ui.data(|d| d.get_temp::<u8>(id))).unwrap_or(CHOICES[0]);
    section(ui, &t, tr(lang, title));
    // The window's own measure, also while the nano searches, so the choices
    // keep the figure the user picked from. A search already running when the
    // window opened has the nano's: measuring beside it would count it slow.
    let measured = match standing(cx.home) {
        Some(s) => Some(RATE.get().copied().unwrap_or(s.rate)),
        None => rate(),
    };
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
        if option(ui, &t, &super::me::threes(n), &about, picked == n).clicked() {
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

/// Names a second the search really makes: the tries counted since the window
/// first saw this search, over the time since, once that is two seconds long.
/// Until then the speed measured before it began (the window's own, which the
/// choices showed; the nano's if the window never measured), so the time shown
/// keeps to what the user picked from and then settles on the true speed.
fn speed(ui: &Ui, s: &Standing) -> f64 {
    let id = Id::unique(("name-search-seen", s.want));
    let now = ui.input(|i| i.time);
    let (since, from) = ui.data_mut(|d| *d.get_temp_mut_or_insert_with(id, || (now, s.tried)));
    let (secs, tried) = (now - since, s.tried.saturating_sub(from));
    #[allow(clippy::cast_precision_loss, reason = "a rate")]
    let real = (secs >= 2.0 && tried > 0).then(|| tried as f64 / secs);
    real.or_else(|| RATE.get().copied()).unwrap_or(s.rate)
}

/// How far the search is, as the shared wait shows it: the chance it would have
/// found the name by now (each try one in 16^want), kept under the end while
/// it runs.
fn share(s: &Standing) -> f32 {
    #[allow(clippy::cast_precision_loss, reason = "a share")]
    let tries = s.tried as f64 / naming::expected_seconds(s.want, 1.0);
    #[allow(clippy::cast_possible_truncation, reason = "a share")]
    let p = (1.0 - (-tries).exp()) as f32;
    p.min(0.95)
}

/// While the first run's search runs: what it looks for and how long that takes
/// on average, the shared long wait's bar, how many names it tried and the best
/// so far, and the button that stops it with the best name found. Returns
/// whether it showed.
pub(super) fn searching(ui: &mut Ui, cx: &Cx<'_>) -> bool {
    let Some(s) = standing(cx.home) else { return false };
    let (lang, t) = (cx.lang, cx.t);
    ui.ctx().request_repaint_after(std::time::Duration::from_millis(250));
    let line = say(lang, "name.looking", &[&super::me::threes(s.want), &takes(cx, s.want, speed(ui, &s))]);
    ui.add(Label::new(RichText::new(line).size(tokens::TEXT).color(t.ink)).wrap().selectable(false));
    ui.add_space(8.0);
    wait_bar(ui, &t, share(&s));
    ui.add_space(8.0);
    let tried = if s.tried == 0 { tr(lang, "name.starting").to_string() } else { say(lang, "name.tried", &[&count(s.tried), &super::me::threes(s.threes)]) };
    ui.add(Label::new(RichText::new(tried).size(tokens::META).color(t.dim)).wrap().selectable(false));
    ui.add_space(14.0);
    let stopping = cx.home.join("naming.stop").exists();
    if button(ui, &t, tr(lang, if stopping { "name.stopping" } else { "name.stop" }), false, !stopping).clicked() {
        let _ = std::fs::write(cx.home.join("naming.stop"), b"");
    }
    true
}
