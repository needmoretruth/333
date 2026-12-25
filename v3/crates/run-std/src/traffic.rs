//! What this node sent and received since it started: the bytes of its
//! connections with other nodes as they cross the socket, sealing included and
//! the system's headers not. Kept in memory only, as two sums: with whom they
//! were exchanged is not kept.

use std::sync::atomic::{AtomicU64, Ordering};

static SENT: AtomicU64 = AtomicU64::new(0);
static RECEIVED: AtomicU64 = AtomicU64::new(0);
static SINCE: AtomicU64 = AtomicU64::new(0);

fn add(to: &AtomicU64, bytes: usize) {
    to.fetch_add(u64::try_from(bytes).unwrap_or(0), Ordering::Relaxed);
}

/// The node starts at unix second `now`.
pub(crate) fn begin(now: u64) {
    SINCE.store(now, Ordering::Relaxed);
}

/// `bytes` went out to another node.
pub(crate) fn sent(bytes: usize) {
    add(&SENT, bytes);
}

/// `bytes` came from another node.
pub(crate) fn received(bytes: usize) {
    add(&RECEIVED, bytes);
}

/// The status line (spec/stable.md 10).
pub(crate) fn line() -> String {
    let [sent, received, since] = [&SENT, &RECEIVED, &SINCE].map(|n| n.load(Ordering::Relaxed));
    format!("traffic sent={sent} received={received} since={since}\n")
}
