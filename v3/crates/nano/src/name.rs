//! `--threes N`: making a name that starts with more threes (spec/stable.md
//! 4.4), on every thread of this computer but one. It says first how long that takes
//! here on average, from the speed it measures, and stops on Enter (or when
//! 333 Standard leaves the file `naming.stop` in the home) with the best name
//! found so far. While it runs it keeps where it stands in the file `naming`
//! in the home, which 333 Standard reads. Run by the window (`WINDOW_INPUT`), its
//! input is the window's: when that closes, the window has ended, and the search
//! stops without making a name, so it never runs where nobody sees it.

use crate::catalog::say;
use n333_engine::{Named, Unnamed};
use n333_run_std::naming::{self, How};
use std::io::{IsTerminal, Write};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};

/// The most threes a name can start with (32 bytes, 64 hex digits).
pub(crate) const MOST: u8 = 64;

/// Reads `--threes N`: 3 to 64.
pub(crate) fn parse(text: &str) -> Option<u8> {
    text.parse().ok().filter(|n| (n333_wire::MARK_STEP..=MOST).contains(n))
}

/// A span of seconds to the second, from the largest part that is not zero
/// ("2 h 14 min 33 s").
pub(crate) fn span(seconds: f64) -> String {
    const UNITS: [&str; 5] = ["span.years", "span.days", "span.hours", "span.minutes", "span.seconds"];
    let parts = naming::parts(seconds.max(1.0));
    let from = parts.iter().position(|p| *p > 0).unwrap_or(4);
    let said = parts.iter().zip(UNITS).skip(from);
    said.map(|(n, unit)| say(if *n == 1 && unit != "span.hours" { one(unit) } else { unit }, &[&group(*n)])).collect::<Vec<_>>().join(" ")
}

/// The words of one of a unit whose name changes with the count.
fn one(unit: &'static str) -> &'static str {
    match unit {
        "span.years" => "span.year",
        "span.days" => "span.day",
        unit => unit,
    }
}

/// A count with thousands separated by commas.
pub(crate) fn group(n: u64) -> String {
    let digits = n.to_string();
    let mut out = String::new();
    for (i, c) in digits.chars().enumerate() {
        if i > 0 && (digits.len() - i).is_multiple_of(3) {
            out.push(',');
        }
        out.push(c);
    }
    out
}

/// The file where a search keeps where it stands, for the window.
#[must_use]
pub(crate) fn progress_file(home: &Path) -> PathBuf {
    home.join("naming")
}

/// Says how the search stands, whole at every moment: the window reads this file while
/// it is written, and one cut short looked like no search at all.
fn tell(file: &Path, text: &str) {
    let next = file.with_extension("new");
    let _ = std::fs::write(&next, text).and_then(|()| std::fs::rename(&next, file));
}

/// Set by 333 Standard: the search's input is the window's and ends with it.
const WINDOW_INPUT: &str = "N333_WINDOW_INPUT";

fn from_window() -> bool {
    std::env::var(WINDOW_INPUT).is_ok_and(|v| v == "1")
}

/// The file whose presence stops a search.
#[must_use]
pub(crate) fn stop_file(home: &Path) -> PathBuf {
    home.join("naming.stop")
}

/// What that file says when the search is to end without a name.
const QUIT: &str = "quit";

/// The searches of this process share one reader of the input: `node add` runs
/// several one after another, and a reader left from an earlier one took the
/// Enter meant for the one that runs.
static READING: AtomicBool = AtomicBool::new(false);
/// How many times Enter was pressed at a search, and whether the window is gone.
static ENTERS: AtomicU64 = AtomicU64::new(0);
static GONE: AtomicBool = AtomicBool::new(false);

/// Watches standard input while a search runs. Enter on a terminal stops it with
/// the best name; a closed input does not, unless the input is the window's
/// (`N333_WINDOW_INPUT=1`), whose end is the window's: then the search stops and
/// `GONE` says no name is to be made.
fn watch_input() {
    if READING.swap(true, Ordering::Relaxed) {
        return;
    }
    let window = from_window();
    std::thread::spawn(move || {
        let mut line = String::new();
        let n = std::io::stdin().read_line(&mut line);
        if window && n.as_ref().is_ok_and(|n| *n == 0) {
            GONE.store(true, Ordering::Relaxed);
        } else if n.is_ok_and(|n| n > 0) {
            ENTERS.fetch_add(1, Ordering::Relaxed);
            READING.store(false, Ordering::Relaxed);
        }
    });
}

/// Says on the terminal what is looked for and how long that takes. The window says both
/// itself, and shows what is written here as what went wrong.
fn foretell(want: u8, threads: usize, rate: f64) {
    if from_window() {
        return;
    }
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss, reason = "names a second, shown")]
    let shown_rate = group(rate.round() as u64);
    n333_modkit::errln!("{}", say("name.looking", &[&want.to_string(), &threads.to_string(), &shown_rate, &span(naming::expected_seconds(want, rate))]));
    if naming::expected_seconds(want, rate) > naming::LONG {
        n333_modkit::errln!("{}", say("name.long", &[]));
    }
}

/// Searches `unnamed`'s nonces (made in `created`) for a name with `want`
/// threes; returns the nonce to make it with and what to say about it.
/// Nothing to search for three: every name starts so.
///
/// # Errors
/// When the window that ran the search closed, or its user wants none after all: no
/// name is to be made.
pub(crate) fn find(home: &Path, unnamed: &Unnamed, created: u64, want: u8) -> Result<(Option<u64>, String), String> {
    if want <= n333_wire::MARK_STEP {
        return Ok((None, String::new()));
    }
    let threads = naming::threads();
    let rate = naming::rate(threads);
    foretell(want, threads, rate);
    let _ = std::fs::remove_file(stop_file(home));
    let stop = Arc::new(AtomicBool::new(false));
    let enters = ENTERS.load(Ordering::Relaxed);
    watch_input();
    let start = u64::from(unnamed.node()) << 32;
    let terminal = std::io::stderr().is_terminal();
    let (file, halt) = (progress_file(home), stop_file(home));
    let mut quit = false;
    let mut report = |n: &Named| {
        let tried = n.upto.saturating_sub(start);
        tell(&file, &format!("want {want}\nthrees {}\ntried {tried}\nrate {}\nthreads {threads}\n", n.threes, rate.round()));
        if let Ok(how) = std::fs::read_to_string(&halt) {
            quit |= how.trim() == QUIT;
            stop.store(true, Ordering::Relaxed);
        }
        if GONE.load(Ordering::Relaxed) || ENTERS.load(Ordering::Relaxed) != enters {
            stop.store(true, Ordering::Relaxed);
        }
        if terminal {
            n333_modkit::err!("\r{}", say("name.progress", &[&n.threes.to_string(), &group(tried)]));
            let _ = std::io::stderr().flush();
        }
    };
    // Shown at once: the first chain takes a moment before the first try.
    tell(&file, &format!("want {want}\nthrees 3\ntried 0\nrate {}\nthreads {threads}\n", rate.round()));
    let found = naming::search(unnamed, created, want, None, How::all(), &stop, &mut report);
    if terminal {
        n333_modkit::errln!();
    }
    let _ = std::fs::remove_file(&file);
    let _ = std::fs::remove_file(stop_file(home));
    if GONE.load(Ordering::Relaxed) {
        return Err(say("name.window_closed", &[]));
    }
    if quit {
        return Err(say("name.quit", &[]));
    }
    Ok(match found {
        Some(n) if n.complete => (Some(n.nonce), say("name.found", &[&n.threes.to_string()])),
        Some(n) => (Some(n.nonce), say("name.stopped", &[&n.threes.to_string()])),
        None => (None, String::new()),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn spans_and_counts_read_as_people_say_them() {
        assert_eq!(span(0.2), "1 s");
        assert_eq!(span(11.4), "11 s");
        assert_eq!(span(8073.0), "2 h 14 min 33 s");
        assert_eq!(span(90_061.0), "1 day 1 h 1 min 1 s");
        assert_eq!(span(400_000.0), "4 days 15 h 6 min 40 s");
        assert_eq!(span(3.2e8), "10 years 53 days 16 h 53 min 20 s");
        assert_eq!(group(1_234_567), "1,234,567");
        assert_eq!((parse("9"), parse("2"), parse("65"), parse("x")), (Some(9), None, None, None));
    }
}
