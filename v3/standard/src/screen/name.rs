//! How many 3s a new name starts with, wherever one is made: on the first run, for
//! one more node ([`super::nodes`]) and when the name moves ([`super::moving`]).
//! Every name starts with three; more are looked for, which takes time
//! (`333-nano --threes N`, spec/stable.md 4.4): said in the two largest
//! units at the speed this computer measured, louder the longer it is, asked again over a day and
//! once more over a week, and never refused. While the search runs its place shows
//! how it stands, with a button that ends it and takes the best name found. The 3s
//! give no power.

use super::{Cx, section_explained};
use crate::catalog::{count, rough, say, span, tr};
use crate::grow::MOST;
use crate::ui::fonts::strong;
use crate::ui::tokens;
use crate::ui::widgets::{self, ask, button, card, note, para, segments, step, wait_bar};
use egui::{FontFamily, FontId, Id, Label, RichText, Ui};
use n333_run_std::naming;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Mutex, PoisonError};
use std::time::{Duration, Instant};

/// The counts that are one press away.
const QUICK: [u8; 4] = [3, 6, 9, 12];

/// The fewest: what every name has.
const LEAST: u8 = n333_wire::MARK_STEP;

/// From here on the window asks once more before it looks, in seconds.
const DAY: f64 = 86_400.0;
/// And from here on twice.
const WEEK: f64 = 7.0 * DAY;

/// The most names a second [`rate`] measured, as the bits of an `f64` (of two positive
/// ones the larger has the larger bits); 0 before the first.
static RATE: AtomicU64 = AtomicU64::new(0);

/// How many times it is measured, and how long after one the next may begin: other
/// programs that hold the threads, as this window does while it opens, only ever make
/// the figure too low, so the best of them is the nearest.
const TAKES: u8 = 4;
const APART: Duration = Duration::from_secs(3);

/// The measurements begun, and when the last one was.
static TAKEN: Mutex<(u8, Option<Instant>)> = Mutex::new((0, None));

/// The speed measured so far.
fn known() -> Option<f64> {
    Some(f64::from_bits(RATE.load(Ordering::Relaxed))).filter(|r| *r > 0.0)
}

/// Names this computer tries a second on the threads a search takes, measured on
/// a thread of its own (about a third of a second each time) while the choice is
/// shown; not while a search runs, which holds the threads and tells the speed itself
/// ([`speed`]).
fn rate(ui: &Ui, cx: &Cx<'_>) -> Option<f64> {
    let mut taken = TAKEN.lock().unwrap_or_else(PoisonError::into_inner);
    if taken.0 < TAKES {
        if taken.1.is_none_or(|last| last.elapsed() >= APART) && !busy(cx) {
            *taken = (taken.0 + 1, Some(Instant::now()));
            std::thread::spawn(|| RATE.fetch_max(naming::rate(naming::threads()).to_bits(), Ordering::Relaxed));
        }
        ui.ctx().request_repaint_after(Duration::from_millis(if known().is_none() { 100 } else { 500 }));
    }
    known()
}

/// Takes the speed a search really has for what this computer does.
fn learned(real: f64) {
    TAKEN.lock().unwrap_or_else(PoisonError::into_inner).0 = TAKES;
    RATE.store(real.to_bits(), Ordering::Relaxed);
}

/// What a wait of so many seconds asks of the user.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
enum Wait {
    /// None, or one to sit through.
    Short,
    /// The computer has to stay on: said beside the time.
    Long,
    /// More than a day: asked before it begins.
    Days,
    /// More than a week: asked twice.
    Weeks,
}

fn wait(seconds: f64) -> Wait {
    match seconds {
        s if s > WEEK => Wait::Weeks,
        s if s > DAY => Wait::Days,
        s if s > naming::LONG => Wait::Long,
        _ => Wait::Short,
    }
}

/// The choice of the first run, under `title`; returns it.
pub(super) fn pick(ui: &mut Ui, cx: &Cx<'_>, title: &str) -> u8 {
    let t = cx.t;
    section_explained(ui, cx, title);
    para(ui, &t, tr(cx.lang, "name.about"));
    ui.add_space(12.0);
    let id = Id::unique("first-name-threes");
    let picked = card(ui, &t, |ui| {
        ui.add_space(16.0);
        let picked = choose(ui, cx, id, LEAST);
        // Nobody has to wait to begin.
        if known().is_some_and(|r| wait(naming::expected_seconds(picked, r)) > Wait::Short) {
            ui.add_space(8.0);
            para(ui, &t, tr(cx.lang, "name.long.first"));
        }
        ui.add_space(16.0);
        picked
    });
    ui.add_space(tokens::GAP);
    picked
}

/// The choice itself, in a card of its place's own; `start` until the user picks.
pub(super) fn choose(ui: &mut Ui, cx: &Cx<'_>, id: Id, start: u8) -> u8 {
    let (lang, t) = (cx.lang, cx.t);
    // While a search runs its count is the choice: also one the window began
    // again on opening, before it was asked anything.
    let running = standing(cx.home).map(|s| s.want);
    let mut picked = running.or_else(|| ui.data(|d| d.get_temp::<u8>(id))).unwrap_or(start).clamp(LEAST, MOST);
    let free = running.is_none();
    let now = picked;
    // The name as it will start, and one more or one fewer.
    widgets::row(
        ui,
        t.look.control,
        |ui| {
            let font = FontId::new(t.look.figure, FontFamily::Monospace);
            widgets::line(ui, super::me::written(&format!("{}...", super::me::threes(now)), &font, t.seal_ink, t.faint));
        },
        |ui| {
            ui.spacing_mut().item_spacing.x = tokens::GAP;
            if step(ui, &t, true, tr(lang, "name.more"), free && picked < MOST).clicked() {
                picked += 1;
            }
            let figure = say(lang, "name.count", &[&picked.to_string()]);
            let wide = widgets::text_width(ui, &say(lang, "name.count", &["88"]), t.look.section, strong());
            let (rect, _) = ui.allocate_exact_size(egui::vec2(wide, t.look.control), egui::Sense::hover());
            ui.painter().text(rect.center(), egui::Align2::CENTER_CENTER, figure, FontId::new(t.look.section, strong()), t.ink);
            if step(ui, &t, false, tr(lang, "name.fewer"), free && picked > LEAST).clicked() {
                picked -= 1;
            }
        },
    );
    ui.add_space(14.0);
    let words = QUICK.map(|n| (n, say(lang, "name.count", &[&n.to_string()])));
    let items: Vec<(u8, &str)> = words.iter().map(|(n, w)| (*n, w.as_str())).collect();
    if let Some(n) = segments(ui, &t, id.with("quick"), &items, picked).filter(|_| free) {
        picked = n;
    }
    ui.add_space(18.0);
    time(ui, cx, picked);
    ui.data_mut(|d| d.insert_temp(id, picked));
    picked
}

/// How long that takes here, and what it asks of the user.
fn time(ui: &mut Ui, cx: &Cx<'_>, threes: u8) {
    let (lang, t) = (cx.lang, cx.t);
    let measured = rate(ui, cx).map(|r| naming::expected_seconds(threes, r));
    let said = match measured {
        _ if threes == LEAST => tr(lang, "name.plain").to_string(),
        None => tr(lang, "name.measuring").to_string(),
        Some(s) if s < 1.0 => tr(lang, "name.soon").to_string(),
        Some(s) => say(lang, "name.takes", &[&span(lang, s)]),
    };
    note(ui, RichText::new(said).family(strong()).size(t.look.section).color(t.ink));
    ui.add_space(4.0);
    let seconds = measured.filter(|_| threes > LEAST).unwrap_or(0.0);
    para(ui, &t, tr(lang, if threes == LEAST { "name.plain.about" } else { "name.luck" }));
    if wait(seconds) > Wait::Short {
        ui.add_space(12.0);
        widgets::warning(ui, &t, tr(lang, "name.long"));
    }
}

/// What was asked and waits for its answers: which question is open.
#[derive(Clone)]
struct Asked<T> {
    what: T,
    again: bool,
}

/// Holds `asked`, which begins a search for `threes` (one for each of `names`), until the user agreed to how
/// long that takes: at once up to a day, asked once over it and twice over a week.
pub(super) fn agreed<T: Clone + Send + Sync + 'static>(ui: &Ui, cx: &Cx<'_>, id: Id, (threes, names): (u8, u32), asked: Option<T>) -> Option<T> {
    let (lang, t, id) = (cx.lang, cx.t, id.with("agreed"));
    let held = asked.map(|what| Asked { what, again: false }).or_else(|| ui.data(|d| d.get_temp::<Asked<T>>(id)))?;
    let done = |ui: &Ui| ui.data_mut(|d| d.remove::<Asked<T>>(id));
    if threes <= LEAST {
        done(ui);
        return Some(held.what);
    }
    ui.data_mut(|d| d.insert_temp(id, held.clone()));
    // All of them at once take as long as one does at a part of the speed.
    let speed = rate(ui, cx)? / f64::from(names.max(1));
    let seconds = naming::expected_seconds(threes, speed);
    let long = wait(seconds);
    if long < Wait::Days {
        done(ui);
        return Some(held.what);
    }
    let (number, takes) = (threes.to_string(), span(lang, seconds));
    let [title, body, go] = if held.again {
        let fewer = span(lang, naming::expected_seconds(threes - 1, speed));
        [say(lang, "name.week.title", &[&takes]), say(lang, "name.week.body", &[&fewer]), tr(lang, "name.week.go").into()]
    } else {
        [say(lang, "name.day.title", &[&takes]), say(lang, "name.day.body", &[&number]), tr(lang, "name.day.go").into()]
    };
    match ask(ui, &t, id.with(held.again), &title, &body, &go, tr(lang, "name.day.keep"))? {
        true if long == Wait::Weeks && !held.again => {
            ui.data_mut(|d| d.insert_temp(id, Asked { again: true, ..held }));
            ui.ctx().request_repaint();
            None
        }
        yes => {
            done(ui);
            yes.then_some(held.what)
        }
    }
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
/// choice showed; the nano's if the window never measured), so the time shown
/// keeps to what the user picked from and then settles on the true speed, which every
/// time shown from then on is worked out from.
fn speed(ui: &Ui, s: &Standing) -> f64 {
    let id = Id::unique(("name-search-seen", s.want));
    let now = ui.input(|i| i.time);
    let (since, from) = ui.data_mut(|d| {
        let seen = d.get_temp_mut_or_insert_with(id, || (now, s.tried));
        // Fewer than before: another search.
        if s.tried < seen.1 {
            *seen = (now, s.tried);
        }
        *seen
    });
    let (secs, tried) = (now - since, s.tried.saturating_sub(from));
    #[allow(clippy::cast_precision_loss, reason = "a rate")]
    let real = (secs >= 2.0 && tried > 0).then(|| tried as f64 / secs);
    if let Some(real) = real {
        learned(real);
    }
    real.or_else(known).unwrap_or(s.rate)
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

/// What the file `naming.stop` says to end a search without making a name
/// (`333-nano`, `name::QUIT`); empty, the best name found is made.
const QUIT: &str = "quit";

/// While a search runs: what it looks for and how long that takes
/// on average, the shared long wait's bar, how many names it tried and the best
/// so far, the button that stops it with the best name found and the one that makes
/// none. `foot` when it is in the bar at the window's foot. Returns whether it showed.
pub(super) fn searching(ui: &mut Ui, cx: &Cx<'_>, foot: bool) -> bool {
    // Looked at again also before the search says anything: nothing else wakes the window
    // when it begins, and the buttons that end it would wait for the mouse.
    ui.ctx().request_repaint_after(Duration::from_millis(250));
    let Some(s) = standing(cx.home) else { return false };
    let (lang, mut t) = (cx.lang, cx.t);
    if foot {
        // On the bar at the foot, which has the grey of the buttons itself.
        (t.raised, t.raised_strong) = (t.raised_strong, t.edge_strong);
    }
    let speed = speed(ui, &s);
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss, reason = "a span shown to a person")]
    let average = rough(lang, (naming::expected_seconds(s.want, speed).round() as u64).max(1));
    let line = say(lang, "name.looking", &[&super::me::threes(s.want), &average]);
    ui.add(Label::new(RichText::new(line).size(t.look.text).color(t.ink)).wrap().selectable(false));
    ui.add_space(8.0);
    wait_bar(ui, &t, share(&s));
    ui.add_space(8.0);
    let tried =
        if s.tried == 0 { tr(lang, "name.starting").to_string() } else { say(lang, "name.tried", &[&count(lang, s.tried), &super::me::threes(s.threes)]) };
    ui.add(Label::new(RichText::new(tried).size(t.look.meta).color(t.dim)).wrap().selectable(false));
    // Begun again, from nothing, when the window opens next, where that needs nothing typed.
    let resumes = [crate::grow::SEARCH, crate::entry::SEARCH].iter().any(|f| cx.home.join(f).exists());
    para(ui, &t, tr(lang, if resumes { "name.window" } else { "name.window.ends" }));
    ui.add_space(14.0);
    let stopping = cx.home.join("naming.stop").exists();
    let stop = |how: &str| drop(std::fs::write(cx.home.join("naming.stop"), how));
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing = egui::vec2(tokens::GAP, tokens::GAP);
        if button(ui, &t, tr(lang, if stopping { "name.stopping" } else { "name.stop" }), false, !stopping).clicked() {
            stop("");
        }
        if !stopping && button(ui, &t, tr(lang, "name.quit"), false, true).clicked() {
            stop(QUIT);
        }
    });
    true
}

/// Whether a search runs in this home, whatever for.
pub(super) fn busy(cx: &Cx<'_>) -> bool {
    cx.home.join("naming").exists()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_longer_it_takes_the_more_it_is_asked() {
        let h = 3600.0;
        assert_eq!([1.0, 6.0 * h, 6.1 * h, 24.0 * h, 24.1 * h, 168.0 * h, 169.0 * h].map(wait), {
            use Wait::{Days, Long, Short, Weeks};
            [Short, Short, Long, Long, Days, Days, Weeks]
        });
    }
}
