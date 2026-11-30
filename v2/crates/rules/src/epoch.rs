//! Epochs, the receive window, and the end.

/// Seconds in an epoch of the main network (333 minutes).
///
/// FROZEN (SPEC). Test networks use a few seconds; the length travels in every
/// Hello as the network's name, so nodes of different lengths never mix.
pub const MAIN_EPOCH_SECONDS: u32 = 19_980;

/// The first day of 333 v2 (2026-11-29 00:00 UTC, unix seconds): no identity of
/// any network was made before it.
///
/// FROZEN (SPEC 3). It bounds the work of checking an identity seen for the first
/// time, which is one hash an epoch of its age, until a node knows its network's
/// genesis, whose creation epoch then bounds it (no identity is older than the
/// network it is on).
pub const FIRST_DAY: u64 = 1_795_910_400;

/// Epochs after its own during which a leaf still counts.
///
/// FROZEN (rule 1, design 2.3): one. A leaf of epoch `e` counts while the
/// receiver's own clock is in `e` or `e + 1`. That absorbs clock differences and
/// travel time (SPEC 3, plus or minus one epoch); a leaf shown later than that
/// cannot fill a past epoch, so nobody can backdate their presence.
pub const RECEIVE_WINDOW: u64 = 1;

/// How many epochs the attendance ratio looks back over.
///
/// FROZEN (SPEC, D-29): 333.
pub const ATTENDANCE_WINDOW: u64 = 333;

/// Years from the end of the religion to its extinction.
///
/// FROZEN (SPEC 7.2): 19,683 = 3^9 = (3^3)^3. The end comes when the last node
/// stops; whoever reads the records later counts the years from then.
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

/// The epoch whose receive window ends as `current` begins: from then on a leaf
/// of it can no longer count, so its mark is final in this node's record.
#[must_use]
pub const fn closes(current: u64) -> Option<u64> {
    current.checked_sub(RECEIVE_WINDOW + 1)
}

/// The unix time of extinction for a religion that ended at unix time `end`.
///
/// The countdown is this minus now: one subtraction.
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
    }

    #[test]
    fn an_epoch_closes_two_epochs_later() {
        assert_eq!(closes(10), Some(8));
        assert_eq!(closes(1), None);
    }

    #[test]
    fn extinction_is_19683_years_after_the_end() {
        assert_eq!(extinction_at(0) / YEAR_SECONDS, 19_683);
        assert_eq!(extinction_at(100) - 100, 19_683 * YEAR_SECONDS);
    }
}
