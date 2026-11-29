//! What the records about one prover in one epoch mean.

use crate::draw::DRAWN;

/// The verdict on a prover for one epoch.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Verdict {
    /// A drawn verifier's witness carries the prover's presence.
    Present,
    /// No drawn verifier carries it, and at least [`ABSENT_QUORUM`] drawn verifiers
    /// were alive in the epoch and could be reached by the prover or reach it.
    Absent,
    /// Anything else: not enough is known to say either. Excluded epochs count for
    /// nothing either way, so dead, unreachable or unknown verifiers can never make
    /// an honest prover absent.
    Excluded,
}

/// How many drawn verifiers must have been alive and reachable, and silent, for a
/// prover without any testimony to be absent.
///
/// FROZEN (rule 1): two. One silent verifier could be a liar or a broken node; two
/// of three is the smallest number that is not one party's word.
pub const ABSENT_QUORUM: usize = 2;

/// What is known about one prover in one epoch, in one byte.
///
/// Bit 0: a counted testimony from a drawn verifier. Bits 1 to 3: the verifier in
/// draw slot 0, 1 or 2 was alive in the epoch (its own leaf of that epoch is in some
/// record) and the pair could connect (at least one of them stated an address).
/// Only testimonies from verifiers the observer itself computes within reach are added,
/// and only those made under a rule the observer knows and has seen switched on;
/// anything else cannot be counted, which is not the same as counting it as silence.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Tally(pub u8);

impl Tally {
    /// Adds a counted testimony.
    pub const fn present(&mut self) {
        self.0 |= 1;
    }

    /// Marks the verifier in draw slot `slot` as alive and reachable.
    pub fn reachable(&mut self, slot: usize) {
        if slot < DRAWN {
            self.0 |= 2 << slot;
        }
    }

    /// The verdict.
    ///
    /// FROZEN (rule 1): present with any counted testimony; absent with none and at
    /// least [`ABSENT_QUORUM`] alive, reachable drawn verifiers; excluded otherwise.
    #[must_use]
    pub const fn verdict(self) -> Verdict {
        if self.0 & 1 == 1 {
            Verdict::Present
        } else if ((self.0 >> 1) & 0b111).count_ones() as usize >= ABSENT_QUORUM {
            Verdict::Absent
        } else {
            Verdict::Excluded
        }
    }
}

/// Whether two members can meet in an epoch: one of them takes connections.
///
/// FROZEN (rule 1): the side with an address is dialled. A prover behind a router
/// goes to its verifier; a verifier behind a router goes to its prover and asks;
/// two members behind routers cannot meet, and their pair counts for nothing.
#[must_use]
pub const fn can_meet(prover_dialable: bool, verifier_dialable: bool) -> bool {
    prover_dialable || verifier_dialable
}

/// Whether an attendance of `present` and `absent` epochs qualifies.
///
/// FROZEN (SPEC): present in at least two thirds of the epochs that were judged
/// either way. With nothing judged there is nothing to qualify on.
#[must_use]
pub const fn qualified(present: u32, absent: u32) -> bool {
    let judged = present as u64 + absent as u64;
    judged > 0 && 3 * present as u64 >= 2 * judged
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dead_or_unreachable_verifiers_never_make_a_prover_absent() {
        let mut t = Tally::default();
        assert_eq!(t.verdict(), Verdict::Excluded, "nothing known");
        t.reachable(0);
        assert_eq!(t.verdict(), Verdict::Excluded, "one silent verifier is one word");
        t.reachable(2);
        assert_eq!(t.verdict(), Verdict::Absent, "two alive, reachable and silent");
        t.present();
        assert_eq!(t.verdict(), Verdict::Present, "one testimony outweighs silences");
        let mut out = Tally::default();
        out.reachable(7);
        assert_eq!(out.0, 0);
    }

    #[test]
    fn two_routers_cannot_meet() {
        assert!(can_meet(true, false));
        assert!(can_meet(false, true));
        assert!(can_meet(true, true));
        assert!(!can_meet(false, false));
    }

    #[test]
    fn two_thirds() {
        assert!(qualified(2, 1));
        assert!(!qualified(1, 1));
        assert!(qualified(222, 111));
        assert!(!qualified(221, 111));
        assert!(!qualified(0, 0));
        assert!(qualified(u32::MAX, 0));
    }
}
