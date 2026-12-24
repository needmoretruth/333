//! `--threes N`: making a name that starts with more threes (spec/stable.md
//! 4.4), on every thread of this computer. It says first how long that takes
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
use std::sync::atomic::{AtomicBool, Ordering};

/// The most threes a name can start with (32 bytes, 64 hex digits).
pub(crate) const MOST: u8 = 64;

/// Reads `--threes N`: 3 to 64.
pub(crate) fn parse(text: &str) -> Option<u8> {
    text.parse().ok().filter(|n| (n333_wire::MARK_STEP..=MOST).contains(n))
}

/// A span of seconds as a person says it, up to years.
pub(crate) fn span(seconds: f64) -> String {
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss, reason = "a span shown to a person")]
    let s = seconds.max(0.0).round() as u64;
    match s {
        0..120 => say("time.seconds", &[&s.max(1).to_string()]),
        120..7200 => say("time.minutes", &[&(s / 60).to_string()]),
        7200..172_800 => say("time.hours", &[&(s / 3600).to_string(), &(s % 3600 / 60).to_string()]),
        172_800..63_115_200 => say("time.days", &[&(s / 86_400).to_string()]),
        _ => say("time.years", &[&group(s / 31_557_600)]),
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

/// Set by 333 Standard: the search's input is the window's and ends with it.
const WINDOW_INPUT: &str = "N333_WINDOW_INPUT";

/// The file whose presence stops a search.
#[must_use]
pub(crate) fn stop_file(home: &Path) -> PathBuf {
    home.join("naming.stop")
}

/// Watches standard input while a search runs. Enter on a terminal stops it with
/// the best name; a closed input does not, unless the input is the window's
/// (`N333_WINDOW_INPUT=1`), whose end is the window's: then the search stops and
/// the returned flag says no name is to be made.
fn watch_input(stop: &Arc<AtomicBool>) -> Arc<AtomicBool> {
    let (enter, gone) = (stop.clone(), Arc::new(AtomicBool::new(false)));
    let window = std::env::var(WINDOW_INPUT).is_ok_and(|v| v == "1");
    let ended = gone.clone();
    std::thread::spawn(move || {
        let mut line = String::new();
        let n = std::io::stdin().read_line(&mut line);
        if window && n.as_ref().is_ok_and(|n| *n == 0) {
            ended.store(true, Ordering::Relaxed);
            enter.store(true, Ordering::Relaxed);
        } else if n.is_ok_and(|n| n > 0) {
            enter.store(true, Ordering::Relaxed);
        }
    });
    gone
}

/// Searches `unnamed`'s nonces (made in `created`) for a name with `want`
/// threes; returns the nonce to make it with and what to say about it.
/// Nothing to search for three: every name starts so.
///
/// # Errors
/// When the window that ran the search closed: no name is to be made.
pub(crate) fn find(home: &Path, unnamed: &Unnamed, created: u64, want: u8) -> Result<(Option<u64>, String), String> {
    if want <= n333_wire::MARK_STEP {
        return Ok((None, String::new()));
    }
    let threads = naming::threads();
    let rate = naming::rate(threads);
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss, reason = "names a second, shown")]
    let shown_rate = group(rate.round() as u64);
    n333_modkit::errln!("{}", say("name.looking", &[&want.to_string(), &threads.to_string(), &shown_rate, &span(naming::expected_seconds(want, rate))]));
    let _ = std::fs::remove_file(stop_file(home));
    let stop = Arc::new(AtomicBool::new(false));
    let gone = watch_input(&stop);
    let start = u64::from(unnamed.node()) << 32;
    let terminal = std::io::stderr().is_terminal();
    let (file, halt) = (progress_file(home), stop_file(home));
    let mut report = |n: &Named| {
        let tried = n.upto.saturating_sub(start);
        let _ = std::fs::write(&file, format!("want {want}\nthrees {}\ntried {tried}\nrate {}\nthreads {threads}\n", n.threes, rate.round()));
        if halt.exists() {
            stop.store(true, Ordering::Relaxed);
        }
        if terminal {
            n333_modkit::err!("\r{}", say("name.progress", &[&n.threes.to_string(), &group(tried)]));
            let _ = std::io::stderr().flush();
        }
    };
    // Shown at once: the first chain takes a moment before the first try.
    let _ = std::fs::write(&file, format!("want {want}\nthrees 3\ntried 0\nrate {}\nthreads {threads}\n", rate.round()));
    let found = naming::search(unnamed, created, want, None, How::all(), &stop, &mut report);
    if terminal {
        n333_modkit::errln!();
    }
    let _ = std::fs::remove_file(&file);
    let _ = std::fs::remove_file(stop_file(home));
    if gone.load(Ordering::Relaxed) {
        return Err(say("name.window_closed", &[]));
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
        assert_eq!(span(11.4), "11 seconds");
        assert_eq!(span(9_000.0), "2 h 30 min");
        assert_eq!(span(400_000.0), "4 days");
        assert_eq!(span(3.2e8), "10 years");
        assert_eq!(group(1_234_567), "1,234,567");
        assert_eq!((parse("9"), parse("2"), parse("65"), parse("x")), (Some(9), None, None, None));
    }
}
