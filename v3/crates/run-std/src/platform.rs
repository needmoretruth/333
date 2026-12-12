//! What the engine asks of the machine it runs on.

use n333_engine::Platform;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

/// Randomness from the operating system; the real signature scheme; the
/// snapshot an archive beside the node published, read from its directory;
/// the longest step of the loop's work on the input at hand.
#[derive(Debug, Default)]
pub struct OsPlatform {
    snapshot: Option<PathBuf>,
    /// When the last step ended, once an input began.
    last: Option<Instant>,
    /// The longest step since the input began.
    slow: (Duration, &'static str),
    /// The loop thread's time on a processor and waiting for one, in
    /// nanoseconds, when the input began (where the system tells them).
    sched: Option<(u64, u64)>,
}

/// This thread's time on a processor and waiting in a run queue so far, in
/// nanoseconds: Linux tells them in `/proc/thread-self/schedstat`; elsewhere
/// `None`. What a hold spent in neither, it spent blocked (on the disk, on
/// memory paged out).
fn sched() -> Option<(u64, u64)> {
    let s = std::fs::read_to_string("/proc/thread-self/schedstat").ok()?;
    let mut n = s.split_whitespace().map(str::parse::<u64>);
    Some((n.next()?.ok()?, n.next()?.ok()?))
}

impl OsPlatform {
    /// The platform of the node whose home is `home`: it serves the snapshot an
    /// archive beside it published there (`serving::snapshot_dir`).
    #[must_use]
    pub fn beside(home: &Path) -> Self {
        Self { snapshot: Some(crate::serving::snapshot_dir(home)), ..Self::default() }
    }

    /// The loop takes an input: its steps are timed from now.
    pub(crate) fn begin(&mut self) {
        (self.last, self.slow, self.sched) = (Some(Instant::now()), (Duration::ZERO, ""), sched());
    }

    /// How long the loop thread was on a processor and how long it waited for
    /// one since the input began, where the system tells.
    pub(crate) fn split(&self) -> Option<(Duration, Duration)> {
        let ((on, wait), (on0, wait0)) = (sched()?, self.sched?);
        Some((Duration::from_nanos(on.saturating_sub(on0)), Duration::from_nanos(wait.saturating_sub(wait0))))
    }

    /// The longest step since the input began, and its name.
    pub(crate) const fn slowest(&self) -> (Duration, &'static str) {
        self.slow
    }
}

impl Platform for OsPlatform {
    fn random(&mut self) -> [u8; 32] {
        let mut b = [0u8; 32];
        // The operating system's generator does not fail on the systems the nano
        // edition runs on; if it ever did, signing with these bytes would still be
        // safe (SLH-DSA's randomizer is optional), and the peer picks merely repeat.
        let _ = getrandom::fill(&mut b);
        b
    }

    fn snapshot_part(&mut self, name: &str, offset: u64, most: usize) -> Option<(u64, Vec<u8>)> {
        crate::serving::part(self.snapshot.as_deref()?, name, offset, most)
    }

    fn step(&mut self, what: &'static str) {
        let Some(last) = self.last else { return };
        let now = Instant::now();
        if now - last > self.slow.0 {
            self.slow = (now - last, what);
        }
        self.last = Some(now);
    }
}
