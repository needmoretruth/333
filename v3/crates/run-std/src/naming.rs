//! Searching a document's nonces for a name with more threes (spec/stable.md
//! 4.4), on as many threads as asked and in nonce order: a search that runs to
//! its end finds the first nonce whose name starts with the threes wanted, on
//! any machine, however often it stopped and went on from where it stood;
//! stopped early, it keeps the best name it found. One node number holds 2^32
//! nonces, fewer than nine threes take on average, so the search goes on into
//! the next numbers, each with its own chain ([`Unnamed::document`]).

use n333_engine::{Named, Unnamed};
use n333_wire::{Inception, MARK_STEP};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Mutex, PoisonError};
use std::time::{Duration, Instant};

/// Nonces a thread tries at a time (some 40 ms on a PC thread).
const CHUNK: u64 = 1 << 16;

/// How often the caller hears where the search stands.
const REPORT: Duration = Duration::from_millis(250);

/// How a search uses the machine.
#[derive(Clone, Copy, Debug)]
pub struct How {
    /// Threads that search.
    pub threads: usize,
    /// The share of its time each thread searches, the rest it sleeps
    /// (1: flat out; a node searching ahead of a switch uses half a thread,
    /// so the node and the machine go on as before).
    pub pace: f64,
}

impl How {
    /// The machine's [`threads`], flat out: making an identity.
    #[must_use]
    pub fn all() -> Self {
        Self { threads: threads(), pace: 1.0 }
    }

    /// Half of one thread: searching ahead of a switch in spare time.
    #[must_use]
    pub const fn spare() -> Self {
        Self { threads: 1, pace: 0.5 }
    }
}

/// The threads a search takes: all this machine runs at once but one, so the
/// node, the window and whatever else is open go on while it looks (on a
/// machine of two, both: half the speed would cost more than it leaves).
#[must_use]
pub fn threads() -> usize {
    let all = std::thread::available_parallelism().map_or(1, std::num::NonZero::get);
    if all > 2 { all - 1 } else { all }
}

/// A span of time in the parts a person says it in, so the nano and the window
/// say one time alike: `[years, days, hours, minutes, seconds]`, a year of
/// 365 days.
#[must_use]
pub fn parts(seconds: f64) -> [u64; 5] {
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss, reason = "a span shown to a person")]
    let s = seconds.max(0.0).round() as u64;
    [s / 31_536_000, s % 31_536_000 / 86_400, s % 86_400 / 3600, s % 3600 / 60, s % 60]
}

/// A search longer than this is said to be long, in seconds: six hours.
pub const LONG: f64 = 6.0 * 3600.0;

/// What the threads share while they search one node number's nonces.
struct Shared {
    /// The next chunk to take.
    next: AtomicU64,
    /// The first chunk that held a name with the threes wanted (`u64::MAX`:
    /// none yet); no chunk after it is taken.
    limit: AtomicU64,
    /// Set once the search is to end.
    quit: AtomicBool,
    state: Mutex<State>,
}

/// What the threads found.
#[derive(Default)]
struct State {
    /// Chunks from 0 to this one are all done.
    done_to: u64,
    /// Chunks done past `done_to`.
    ahead: Vec<u64>,
    /// The smallest nonce with the threes wanted, and its threes.
    hit: Option<(u64, u8)>,
    /// The most threes found, and the nonce.
    best: Option<(u8, u64)>,
}

impl State {
    fn done(&mut self, chunk: u64) {
        self.ahead.push(chunk);
        while let Some(at) = self.ahead.iter().position(|c| *c == self.done_to) {
            self.ahead.swap_remove(at);
            self.done_to += 1;
        }
    }

    fn found(&mut self, nonce: u64, threes: u8, want: u8) {
        if threes >= want && self.hit.is_none_or(|(n, _)| nonce < n) {
            self.hit = Some((nonce, threes));
        }
        if self.best.is_none_or(|(t, n)| threes > t || (threes == t && nonce < n)) {
            self.best = Some((threes, nonce));
        }
    }
}

/// Tries nonces `lo` to `hi` (not included) of `doc`: the first with at
/// least `want` threes, and the best seen above `floor` threes.
fn chunk(doc: &Inception, lo: u64, hi: u64, floor: u8, want: u8) -> Vec<(u64, u8)> {
    let mut out = Vec::new();
    let (mut pos, mut floor) = (lo, floor);
    while pos < hi {
        let Some(n) = doc.search(pos, 1, hi - pos, |id| id.threes() > floor) else { break };
        let threes = Inception { nonce: n, ..*doc }.identity().threes();
        out.push((n, threes));
        if threes >= want {
            break;
        }
        (pos, floor) = (n + 1, threes);
    }
    out
}

/// One thread: takes chunks in order until the search ends.
fn worker(doc: &Inception, base: u64, end: u64, want: u8, pace: f64, s: &Shared) {
    while !s.quit.load(Ordering::Relaxed) {
        let i = s.next.fetch_add(1, Ordering::Relaxed);
        let lo = base.saturating_add(i.saturating_mul(CHUNK));
        if lo >= end || i > s.limit.load(Ordering::Relaxed) {
            break;
        }
        let floor = s.state.lock().unwrap_or_else(PoisonError::into_inner).best.map_or(2, |(t, _)| t.min(want - 1).max(2));
        let t = Instant::now();
        let found = chunk(doc, lo, (lo + CHUNK).min(end), floor, want);
        let mut st = s.state.lock().unwrap_or_else(PoisonError::into_inner);
        for (n, threes) in found {
            st.found(n, threes, want);
            if threes >= want {
                s.limit.fetch_min(i, Ordering::Relaxed);
            }
        }
        st.done(i);
        drop(st);
        if pace < 1.0 {
            std::thread::sleep(t.elapsed().mul_f64((1.0 - pace) / pace.max(0.01)));
        }
    }
}

/// One node number's nonces from `base` to `end`, searched for a name of
/// `want` threes made in `created`.
struct Span<'a> {
    doc: &'a Inception,
    base: u64,
    end: u64,
    want: u8,
    created: u64,
}

impl Span<'_> {
    /// Where the search stands: complete, at the nonce it hit; otherwise at
    /// the best so far, with every chunk before the watermark done.
    fn named(&self, st: &State, complete: bool) -> Option<Named> {
        let (threes, nonce) = match (complete, st.hit) {
            (true, Some((n, t))) => (t, n),
            _ => st.best?,
        };
        // Complete, the search stands right past the nonce it found.
        let upto = if complete { nonce + 1 } else { self.base.saturating_add(st.done_to.saturating_mul(CHUNK)).min(self.end) };
        Some(Named { created: self.created, nonce, threes, upto, complete, name: None })
    }

    /// Searches on `how` until complete, the span is done or `stop` is set;
    /// returns where it stood and whether the whole search ends here.
    fn run(&self, best: Option<(u8, u64)>, how: How, stop: &AtomicBool, progress: &mut dyn FnMut(&Named)) -> (Option<Named>, bool) {
        let s = Shared {
            next: AtomicU64::new(0),
            limit: AtomicU64::new(u64::MAX),
            quit: AtomicBool::new(false),
            state: Mutex::new(State { best, ..State::default() }),
        };
        std::thread::scope(|scope| {
            for _ in 0..how.threads.max(1) {
                scope.spawn(|| worker(self.doc, self.base, self.end, self.want, how.pace, &s));
            }
            loop {
                std::thread::sleep(REPORT);
                let st = s.state.lock().unwrap_or_else(PoisonError::into_inner);
                let limit = s.limit.load(Ordering::Relaxed);
                let complete = st.hit.is_some() && st.done_to > limit;
                let span_done = self.base.saturating_add(st.done_to.saturating_mul(CHUNK)) >= self.end;
                let now = self.named(&st, complete);
                drop(st);
                if let Some(n) = &now {
                    progress(n);
                }
                if complete || span_done || stop.load(Ordering::Relaxed) {
                    s.quit.store(true, Ordering::Relaxed);
                    break (now, complete || stop.load(Ordering::Relaxed));
                }
            }
        })
    }
}

/// Searches the nonces of `unnamed` (made in `created`) for a name with
/// `want` threes, from where `resume` stood; calls `progress` as it goes and
/// returns where it ended: complete, or stopped by `stop`, or out of node
/// numbers. `None` when no chain could be made.
pub fn search(
    unnamed: &Unnamed,
    created: u64,
    want: u8,
    resume: Option<Named>,
    how: How,
    stop: &AtomicBool,
    progress: &mut dyn FnMut(&Named),
) -> Option<Named> {
    if let Some(r) = resume.filter(|r| r.complete && r.threes >= want) {
        return Some(r);
    }
    let want = want.max(MARK_STEP);
    let mut upto = resume.map_or(u64::from(unnamed.node()) << 32, |r| r.upto);
    let mut best = resume.map(|r| (r.threes, r.nonce));
    loop {
        let node = u32::try_from(upto >> 32).ok()?;
        let doc = unnamed.document(node)?;
        let end = (u64::from(node) + 1) << 32;
        let (last, finished) = Span { doc: &doc, base: upto, end, want, created }.run(best, how, stop, progress);
        if finished {
            return last;
        }
        best = last.map(|n| (n.threes, n.nonce));
        upto = end;
    }
}

/// Names this machine tries a second on `threads` threads, measured now on
/// a document of version 2 (both suites name in two families, so every
/// document after the first costs the same): the best of three takes of a
/// tenth of a second each, so a moment when other programs held the threads
/// does not make the time it shows too long. Each thread tries names until the
/// take is over, as in a search: with a fixed part each, one thread the machine
/// held back would make the others wait, and the figure several times too low.
#[must_use]
pub fn rate(threads: usize) -> f64 {
    /// How long one take lasts, and the names a thread tries between two looks
    /// at the time.
    const TAKE: Duration = Duration::from_millis(100);
    const STEP: u64 = 1 << 11;
    let doc = Inception {
        created: 1,
        height: 12,
        key: n333_crypto::PublicKey([7; n333_crypto::PUBLIC_KEY_LEN]),
        anchor: [1; 32],
        next: [0; 32],
        recovery: Some([[2; 32], [3; 32]]),
        bridges: Some([[4; 32], [5; 32]]),
        after: None,
        nonce: 0,
    };
    let n = threads.max(1) as u64;
    let take = |round: u64| {
        let next = AtomicU64::new(round << 40);
        let t = Instant::now();
        let tried: u64 = std::thread::scope(|scope| {
            let one = || {
                let mut tried = 0;
                while t.elapsed() < TAKE {
                    let _ = doc.search(next.fetch_add(STEP, Ordering::Relaxed), 1, STEP, |id| id.threes() > 60);
                    tried += STEP;
                }
                tried
            };
            let all: Vec<_> = (0..n).map(|_| scope.spawn(one)).collect();
            all.into_iter().map(|h| h.join().unwrap_or(0)).sum()
        });
        #[allow(clippy::cast_precision_loss, reason = "a rate")]
        let tried = tried as f64;
        tried / t.elapsed().as_secs_f64().max(1e-6)
    };
    (0..3).map(take).fold(0.0, f64::max)
}

/// Seconds a search for `want` threes takes on average at `rate` names a
/// second: each name has one chance in 16^want.
#[must_use]
pub fn expected_seconds(want: u8, rate: f64) -> f64 {
    16f64.powi(i32::from(want)) / rate.max(1.0)
}

/// The search a running node does in spare time once a release names a
/// switch: for each local identity whose crossing must keep its mark, one at a
/// time, on half a thread, so the new name is ready before the switch and
/// starts with as many threes as the old one's step (spec/stable.md 4.4).
#[derive(Default)]
pub struct Ahead {
    job: Option<Job>,
}

/// One search running on its own thread.
struct Job {
    old: n333_wire::Identity,
    stop: std::sync::Arc<AtomicBool>,
    found: std::sync::mpsc::Receiver<Named>,
    thread: std::thread::JoinHandle<()>,
}

impl Ahead {
    /// Keeps what the running search found in the engine, and starts the next
    /// one the engine needs once none runs.
    pub fn tick(&mut self, engine: &mut crate::node::Node) {
        if let Some(job) = &self.job {
            for n in job.found.try_iter() {
                engine.set_named(&job.old, n);
            }
            let wanted = engine.names_ahead().iter().any(|a| a.old == job.old && !a.found.is_some_and(|f| f.complete));
            if !wanted {
                job.stop.store(true, Ordering::Relaxed);
            }
            if job.thread.is_finished() {
                self.job = None;
            }
            return;
        }
        let Some(next) = engine.names_ahead().into_iter().find(|a| !a.found.is_some_and(|f| f.complete)) else { return };
        let Some(unmade) = engine.unnamed_ahead(&next) else { return };
        let stop = std::sync::Arc::new(AtomicBool::new(false));
        let (tx, rx) = std::sync::mpsc::channel();
        let halt = stop.clone();
        let thread = std::thread::spawn(move || {
            // The document's keys are made here, off the node's loop.
            let Some(unnamed) = unmade.unnamed() else { return };
            let last = search(&unnamed, next.created, next.want, next.found, How::spare(), &halt, &mut |n| {
                let _ = tx.send(*n);
            });
            // Done: the name it makes, for the status (one chain built).
            if let Some(n) = last {
                let name = if n.complete { unnamed.named(Some(n.nonce)).map(|(l, _)| l.id) } else { None };
                let _ = tx.send(Named { name, ..n });
            }
        });
        self.job = Some(Job { old: next.old, stop, found: rx, thread });
    }
}

impl Drop for Ahead {
    fn drop(&mut self) {
        if let Some(job) = &self.job {
            job.stop.store(true, Ordering::Relaxed);
        }
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;
    use n333_crypto::Backup;
    use n333_engine::Local;

    #[test]
    fn a_search_finds_the_first_nonce_on_any_threads_and_goes_on_where_it_stopped() {
        let unnamed = || Local::unnamed_from(&Backup::from_bytes([9; 32]), 100, 4, n333_crypto::Suite::One);
        let stop = AtomicBool::new(false);
        let one = search(&unnamed(), 100, 4, None, How { threads: 1, pace: 1.0 }, &stop, &mut |_| {}).unwrap();
        let four = search(&unnamed(), 100, 4, None, How { threads: 4, pace: 1.0 }, &stop, &mut |_| {}).unwrap();
        assert!(one.complete && one.threes >= 4, "{one:?}");
        assert_eq!(one, four, "the first nonce, whatever the threads");
        let doc = unnamed().document(0).unwrap();
        let first = doc.search(0, 1, 1 << 32, |id| id.threes() >= 4).unwrap();
        assert_eq!(one.nonce, first);
        // Stopped at once, then on again from where it stood: the same name
        // (the stopped search may already have ended, on a fast machine).
        let halted = AtomicBool::new(true);
        let part = search(&unnamed(), 100, 4, None, How { threads: 2, pace: 1.0 }, &halted, &mut |_| {});
        let on = search(&unnamed(), 100, 4, part, How { threads: 3, pace: 1.0 }, &stop, &mut |_| {}).unwrap();
        assert_eq!(on.nonce, first);
        let (local, _) = unnamed().named(Some(on.nonce)).unwrap();
        assert_eq!(local.id.threes(), on.threes);
    }

    #[test]
    fn the_rate_is_measured_and_the_time_follows_it() {
        assert!(rate(1) > 1_000.0);
        assert!((expected_seconds(6, 16f64.powi(6)) - 1.0).abs() < 1e-9);
    }
}
