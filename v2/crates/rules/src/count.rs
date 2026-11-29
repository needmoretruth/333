//! Counting by one's own reception: rules C1 to C3 (design 2.3).

use crate::epoch::RECEIVE_WINDOW;

/// What one node's record says about one identity in one epoch.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mark {
    /// This node received the identity's leaf of the epoch in time (C1).
    Present,
    /// This node was watching the identity and received nothing in time (C2).
    Absent,
    /// Anything else: this node was not watching, or was not running. Excluded
    /// epochs count for nothing either way.
    Excluded,
}

/// C1: whether a leaf of `leaf_epoch` counts when it arrives while the receiver's
/// own clock is in epoch `now`.
///
/// FROZEN (rule 1). In time means in the leaf's own epoch or the next one. Which
/// peer sent the leaf does not matter (it cannot be forged), and no other node's
/// signature, clock or count enters the decision.
#[must_use]
pub const fn received_in_time(leaf_epoch: u64, now: u64) -> bool {
    leaf_epoch <= now && now - leaf_epoch <= RECEIVE_WINDOW
}

/// C1 and C2: the mark of an epoch whose receive window has closed.
///
/// FROZEN (rule 1): present if the leaf came in time; absent only if this node was
/// watching and it did not; excluded otherwise. Nobody else's word that somebody was
/// absent exists in the protocol.
#[must_use]
pub const fn mark(received: bool, watched: bool) -> Mark {
    if received {
        Mark::Present
    } else if watched {
        Mark::Absent
    } else {
        Mark::Excluded
    }
}

/// C3: whether `present` out of `present + absent` marked epochs is standing.
///
/// FROZEN (SPEC, D-29, D-30): present in at least two thirds of the epochs that are
/// not excluded. Each node computes it from its own record, so values may differ a
/// little between nodes; it is a display and decides nothing about anybody else.
#[must_use]
pub const fn standing(present: u32, absent: u32) -> bool {
    let marked = present as u64 + absent as u64;
    marked > 0 && 3 * present as u64 >= 2 * marked
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_leaf_counts_in_its_epoch_and_the_next_only() {
        assert!(received_in_time(10, 10));
        assert!(received_in_time(10, 11), "late by one epoch: clocks and travel");
        assert!(!received_in_time(10, 12), "shown two epochs later: no backdating");
        assert!(!received_in_time(11, 10), "a leaf of an epoch this clock has not reached");
        assert!(received_in_time(0, 0));
    }

    #[test]
    fn only_a_watcher_can_mark_absent() {
        assert_eq!(mark(true, true), Mark::Present);
        assert_eq!(mark(true, false), Mark::Present);
        assert_eq!(mark(false, true), Mark::Absent);
        assert_eq!(mark(false, false), Mark::Excluded);
    }

    #[test]
    fn two_thirds_of_the_marked_epochs() {
        assert!(standing(2, 1));
        assert!(!standing(1, 1));
        assert!(standing(222, 111));
        assert!(!standing(221, 111));
        assert!(!standing(0, 0), "nothing marked, nothing to stand on");
        assert!(standing(u32::MAX, 0));
    }
}
