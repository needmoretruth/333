//! Who may verify in an epoch.
//!
//! A member stays on the live roll for 333 epochs after it stops, so the draw must
//! not hand a prover to members that are gone: an honest prover would find nobody
//! to present to. A verifier of epoch `e` must therefore have shown fresh presence:
//! a revealed leaf of epoch `e - 2` or `e - 3`, which every record that carries a
//! leaf can show (a testimony, a witness, a live proof, an enrollment). Two and
//! three epochs back, because the witnesses of `e - 1` are signed when it ends and
//! are still travelling when `e` begins. Anyone can judge the rule afterwards from
//! the records: a member skipped for lack of a fresh leaf either had one in some
//! record or did not.
//!
//! A verifier must also be old enough. Time cannot be bought or run in parallel, so
//! a flood of new identities gets no verifier seats until it has waited, however
//! many machines it has (owner, B57).

use crate::draw::DRAWN;
use crate::epoch::candidate;

/// The epochs before `e` whose revealed leaf makes a member fresh in `e`.
///
/// FROZEN (rule 1): `e - 2` and `e - 3`.
pub const FRESH: [u64; 2] = [2, 3];

/// How long after enrollment a member may verify.
///
/// FROZEN (rule 1), owner's choice to confirm [오너 예]: 333 epochs, about 77 days.
/// A party that enrolls many identities at once holds no verifier seat for 77
/// days, and its seats then grow only as fast as its identities keep proving
/// presence every epoch. The cost is that a newcomer verifies nobody for 77 days
/// (it is still verified and counted from its third epoch). The slice-2 simulation
/// measures this against an attacker that enrolls as fast as the admission bound
/// allows.
pub const VERIFIER_AGE: u64 = 333;

/// What the eligibility of one member depends on.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Standing {
    /// Enrollment epoch.
    pub enrolled: u64,
    /// Epoch of its best live proof.
    pub live: u64,
    /// Whether a leaf of `e - 2` or `e - 3` is known.
    pub fresh: bool,
}

/// Whether a member that is fresh and a candidate also has the age to verify.
#[must_use]
pub const fn aged(epoch: u64, enrolled: u64) -> bool {
    enrolled.saturating_add(VERIFIER_AGE) <= epoch
}

/// The indices (in the caller's order) of the eligible verifiers of `epoch`.
///
/// FROZEN (rule 1): candidates that are fresh and aged. While fewer than four such
/// members exist (a young network), the age is waived for all, so a network of
/// three newcomers and its founder can count each other from its third epoch; the
/// waiver is decided from the same records by everyone, and an attacker cannot
/// trigger it on a network that has four aged members.
#[must_use]
pub fn eligible(epoch: u64, members: impl Iterator<Item = Standing> + Clone) -> alloc::vec::Vec<u32> {
    let fresh = |s: &Standing| s.fresh && candidate(epoch, s.enrolled, s.live);
    let aged_count = members.clone().filter(|s| fresh(s) && aged(epoch, s.enrolled)).take(DRAWN + 1).count();
    let waive = aged_count <= DRAWN;
    (0u32..).zip(members).filter(|(_, s)| fresh(s) && (waive || aged(epoch, s.enrolled))).map(|(i, _)| i).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn s(enrolled: u64, live: u64, fresh: bool) -> Standing {
        Standing { enrolled, live, fresh }
    }

    #[test]
    fn stale_members_do_not_verify() {
        let m = [s(0, 1000, true), s(0, 1000, false), s(0, 1000, true)];
        assert_eq!(eligible(1000, m.iter().copied()), alloc::vec![0, 2]);
    }

    #[test]
    fn novices_never_verify_and_the_young_network_waives_the_age() {
        // A founder and three newcomers: nobody is aged but the founder, so the age
        // is waived; the newcomer still in its novice period is not a candidate.
        let m = [s(0, 400, true), s(398, 400, true), s(398, 400, true), s(399, 400, true)];
        assert_eq!(eligible(400, m.iter().copied()), alloc::vec![0, 1, 2]);
    }

    #[test]
    fn a_flood_of_new_identities_gets_no_seat() {
        let mut m: alloc::vec::Vec<Standing> = (0..4).map(|_| s(0, 1000, true)).collect();
        m.extend((0..1000).map(|_| s(900, 1000, true)));
        assert_eq!(eligible(1000, m.iter().copied()), alloc::vec![0, 1, 2, 3]);
        // After the age has passed they verify like everybody else.
        let later: alloc::vec::Vec<Standing> = m.iter().map(|x| Standing { live: 1233, ..*x }).collect();
        assert_eq!(eligible(1233, later.iter().copied()).len(), 1004);
    }
}
