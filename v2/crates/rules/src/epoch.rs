//! Epochs, the live roll window, and the end.

/// Seconds in an epoch of the main network (333 minutes).
///
/// FROZEN (SPEC). Test networks use a few seconds; the length travels in every
/// Hello as the network's name, so nodes of different lengths never mix.
pub const MAIN_EPOCH_SECONDS: u32 = 19_980;

/// Epochs a newcomer waits after enrollment before it can be drawn.
///
/// FROZEN. Two: the enrollment of epoch `j` has all of epoch `j + 1` to reach every
/// node, so at the start of `j + 2` every node agrees the newcomer is on the roll.
pub const NOVICE: u64 = 2;

/// How many epochs back a live proof keeps an identity on the live roll.
///
/// FROZEN (design: the live-only roll). An identity none of whose leaves of the
/// last 333 epochs is known is not drawn and not counted: the draw is among the
/// living only, which is what keeps the roll small on a small node.
pub const LIVE_WINDOW: u64 = 333;

/// How many epochs pass before an epoch's attendance is final.
///
/// FROZEN. Attestations of epoch `e` are made during `e` (present) and at the start
/// of `e + 1` (silent), and spread during `e + 1`. At the start of `e + 2` every
/// node judges epoch `e`.
pub const SETTLE: u64 = 2;

/// The live-proof refresh period in epochs.
///
/// FROZEN. A node publishes a fresh live proof once per bucket of 111 epochs; three
/// buckets fit in the live window, so one missed refresh does not drop it.
pub const BUCKET: u64 = 111;

/// How many settled epochs the attendance ratio looks back over.
///
/// FROZEN (SPEC): 333.
pub const ATTENDANCE_WINDOW: u64 = 333;

/// Years from the end of the religion to its extinction.
///
/// FROZEN (SPEC 7.2): 19,683 = 3^9 = (3^3)^3. The end comes when the number of
/// active peers reaches zero; extinction is a date, shown as a countdown.
pub const EXTINCTION_YEARS: u64 = 19_683;

/// Seconds in a mean Gregorian year (365.2425 days).
pub const YEAR_SECONDS: u64 = 31_556_952;

/// The epoch containing unix time `unix` on a network of `len`-second epochs.
#[must_use]
pub fn epoch_at(unix: u64, len: u32) -> u64 {
    unix / u64::from(len.max(1))
}

/// The unix time epoch `epoch` begins.
#[must_use]
pub fn epoch_start(epoch: u64, len: u32) -> u64 {
    epoch.saturating_mul(u64::from(len.max(1)))
}

/// The bucket of an epoch.
#[must_use]
pub const fn bucket(epoch: u64) -> u64 {
    epoch / BUCKET
}

/// Whether live proof epoch `a` beats `b` (a join-semilattice, so every node keeps
/// the same one whatever order they arrive in).
///
/// FROZEN: the higher bucket wins; within one bucket the earlier epoch wins, so two
/// machines of one identity refreshing in the same bucket agree on one proof.
#[must_use]
pub const fn live_better(a: u64, b: u64) -> bool {
    bucket(a) > bucket(b) || (bucket(a) == bucket(b) && a < b)
}

/// Whether an identity enrolled in `enrolled` whose best live proof is of epoch
/// `live` is a candidate (drawable and counted) in `epoch`.
///
/// FROZEN. Past the novice period, and alive within the live window. A live proof
/// is accepted only for an epoch that has begun. A best proof newer than `epoch`
/// still counts for `epoch`: an epoch is judged two epochs after it, by which time
/// the member may have refreshed, and the draw of that epoch must not change then.
#[must_use]
pub const fn candidate(epoch: u64, enrolled: u64, live: u64) -> bool {
    enrolled.saturating_add(NOVICE) <= epoch && live.saturating_add(LIVE_WINDOW) >= epoch
}

/// The epoch whose attendance becomes final when `current` begins.
#[must_use]
pub const fn settled(current: u64) -> Option<u64> {
    current.checked_sub(SETTLE)
}

/// The unix time of extinction for a religion that ended at unix time `end`.
///
/// The countdown a node shows is this minus now: one subtraction.
#[must_use]
pub const fn extinction_at(end: u64) -> u64 {
    end.saturating_add(EXTINCTION_YEARS * YEAR_SECONDS)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn epochs() {
        assert_eq!(epoch_at(19_979, MAIN_EPOCH_SECONDS), 0);
        assert_eq!(epoch_at(19_980, MAIN_EPOCH_SECONDS), 1);
        assert_eq!(epoch_start(2, 6), 12);
        assert_eq!(epoch_at(epoch_start(90_000, MAIN_EPOCH_SECONDS), MAIN_EPOCH_SECONDS), 90_000);
        assert_eq!(settled(10), Some(8));
        assert_eq!(settled(1), None);
    }

    #[test]
    fn novice_period_and_live_window() {
        // Enrolled in 100 with the enrollment proof of 100 as its live proof.
        assert!(!candidate(100, 100, 100));
        assert!(!candidate(101, 100, 100));
        assert!(candidate(102, 100, 100));
        assert!(candidate(433, 100, 100));
        assert!(!candidate(434, 100, 100), "333 epochs without a live proof: off the roll");
        // A refresh brings it back.
        assert!(candidate(434, 100, 430));
        assert!(candidate(200, 100, 201), "a refresh after the epoch does not change its draw");
    }

    #[test]
    fn live_lattice_converges() {
        let proofs = [111u64, 230, 222, 300, 225, 333 + 111, 445];
        let mut best = proofs[0];
        for p in proofs {
            if live_better(p, best) {
                best = p;
            }
        }
        let mut best_rev = proofs[proofs.len() - 1];
        for p in proofs.iter().rev() {
            if live_better(*p, best_rev) {
                best_rev = *p;
            }
        }
        assert_eq!(best, 444);
        assert_eq!(best, best_rev);
    }

    #[test]
    fn extinction_is_19683_years_after_the_end() {
        assert_eq!(extinction_at(0) / YEAR_SECONDS, 19_683);
        assert_eq!(extinction_at(100) - 100, 19_683 * YEAR_SECONDS);
    }
}
