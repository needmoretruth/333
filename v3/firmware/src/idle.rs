//! The chip's idle time, so that an epoch's cost is measured for the whole
//! chip (the radio, the TCP/IP stack and the node together), not only for the
//! node's own loop.
//!
//! The bench build replaces the scheduler's idle task with one that spins and
//! counts the time it holds the core: whatever runs, Wi-Fi included, preempts
//! it, and the gaps it sees are not counted. It costs the power that waiting
//! for an interrupt saves, so only the bench build has it.

#[cfg(feature = "bench")]
use core::cell::Cell;
#[cfg(feature = "bench")]
use critical_section::Mutex;

/// Microseconds idle since last taken.
#[cfg(feature = "bench")]
static IDLE_US: Mutex<Cell<u64>> = Mutex::new(Cell::new(0));

/// A gap longer than this between two looks at the clock was something else
/// running.
#[cfg(feature = "bench")]
const STEP_US: u64 = 40;

/// The idle task of the bench build.
#[cfg(feature = "bench")]
pub extern "C" fn hook() -> ! {
    use esp_hal::time::Instant;
    let mut last = Instant::now();
    loop {
        let now = Instant::now();
        let gap = (now - last).as_micros();
        if gap < STEP_US {
            critical_section::with(|cs| {
                let c = IDLE_US.borrow(cs);
                c.set(c.get() + gap);
            });
        }
        last = now;
    }
}

/// Milliseconds idle since last asked; `None` when this build does not count.
pub fn take_ms() -> Option<u64> {
    #[cfg(feature = "bench")]
    return Some(critical_section::with(|cs| IDLE_US.borrow(cs).replace(0)) / 1000);
    #[cfg(not(feature = "bench"))]
    None
}
