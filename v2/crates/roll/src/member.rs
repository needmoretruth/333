//! Members, sorted by identity.

use alloc::vec::Vec;
use n333_rules::{ATTENDANCE_WINDOW, FRESH, Ring, Standing, candidate, eligible};
use n333_wire::Identity;

/// A disk position meaning "no record".
pub const NONE: u32 = u32::MAX;

/// What a node keeps in memory about one member: 64 bytes.
///
/// Epochs are `u32` here (they are `u64` on the wire): the main network reaches
/// epoch 2^32 in 2.7 million years, and a test network of one-second epochs in 2106.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Member {
    /// The identity.
    pub id: Identity,
    /// The epoch of its enrollment.
    pub enrolled: u32,
    /// The newest epoch whose leaf of this member is known from any record.
    pub live: u32,
    /// Where its enrollment record is on disk.
    pub enrollment_at: u32,
    /// Where its identity document is on disk (a fixed 146-byte record, read to check
    /// its signatures and proofs).
    pub inception_at: u32,
    /// Where its best live proof record is on disk (or [`NONE`]), for gossip.
    pub live_at: u32,
    /// Where its newest address statement is on disk, or [`NONE`].
    pub address_at: u32,
    /// Present verdicts in the attendance window.
    pub present: u16,
    /// Absent verdicts in the attendance window.
    pub absent: u16,
    /// Leaves known before `live`: bit `k` is epoch `live - 1 - k`. Freshness (who may
    /// verify) reads it.
    pub recent: u32,
}

impl Member {
    /// Whether the member is a candidate in `epoch`.
    #[must_use]
    pub fn candidate(&self, epoch: u64) -> bool {
        candidate(epoch, u64::from(self.enrolled), u64::from(self.live))
    }

    /// Whether a leaf of `epoch` is known.
    #[must_use]
    pub fn has_leaf(&self, epoch: u64) -> bool {
        let live = u64::from(self.live);
        match live.checked_sub(epoch) {
            Some(0) => true,
            Some(k) if k <= 32 => self.recent & (1 << (k - 1)) != 0,
            _ => false,
        }
    }

    /// Notes a revealed leaf of `epoch`. Returns whether anything changed.
    pub fn saw_leaf(&mut self, epoch: u64) -> bool {
        let Ok(e) = u32::try_from(epoch) else {
            return false;
        };
        if self.has_leaf(epoch) {
            return false;
        }
        if e > self.live {
            let shift = e - self.live;
            // The old `live` becomes bit `shift - 1`; older bits move up with it.
            let wide = if shift > 32 { 0 } else { (u64::from(self.recent) << shift) | (1u64 << (shift - 1)) };
            // Masked to 32 bits, so it fits.
            self.recent = u32::try_from(wide & 0xffff_ffff).unwrap_or(0);
            self.live = e;
        } else if let Some(k) = self.live.checked_sub(e).filter(|k| (1..=32).contains(k)) {
            self.recent |= 1 << (k - 1);
        }
        true
    }

    /// Whether the member showed fresh presence for verifying in `epoch`.
    #[must_use]
    pub fn fresh(&self, epoch: u64) -> bool {
        FRESH.iter().any(|back| epoch.checked_sub(*back).is_some_and(|e| self.has_leaf(e)))
    }

    /// What eligibility to verify in an epoch depends on.
    #[must_use]
    pub fn standing(&self, epoch: u64) -> Standing {
        Standing { enrolled: u64::from(self.enrolled), live: u64::from(self.live), fresh: self.fresh(epoch) }
    }
}

/// The members a node knows, sorted by identity.
///
/// A sorted vector, not a map: no per-entry overhead, and the index of a member is
/// its rank by identity, which is the order the draw breaks ties in.
#[derive(Clone, Debug, Default)]
pub struct Roll {
    members: Vec<Member>,
    changed: u64,
}

impl Roll {
    /// The member with identity `id` and its index.
    #[must_use]
    pub fn find(&self, id: &Identity) -> Option<(u32, &Member)> {
        let i = self.members.binary_search_by(|m| m.id.cmp(id)).ok()?;
        Some((u32::try_from(i).ok()?, self.members.get(i)?))
    }

    /// The member at `index`.
    #[must_use]
    pub fn get(&self, index: u32) -> Option<&Member> {
        self.members.get(usize::try_from(index).ok()?)
    }

    /// The member at `index`, to change in place (positions, counters).
    pub fn get_mut(&mut self, index: u32) -> Option<&mut Member> {
        self.members.get_mut(usize::try_from(index).ok()?)
    }

    /// Adds a member, or does nothing if the identity is already on the roll.
    /// Returns whether it was added.
    pub fn insert(&mut self, member: Member) -> bool {
        match self.members.binary_search_by(|m| m.id.cmp(&member.id)) {
            Ok(_) => false,
            Err(i) => {
                self.members.insert(i, member);
                self.changed += 1;
                true
            }
        }
    }

    /// Notes a change that can move the draw (a new best live proof).
    pub fn touch(&mut self) {
        self.changed += 1;
    }

    /// A counter that moves whenever the draw may have changed.
    #[must_use]
    pub const fn changed(&self) -> u64 {
        self.changed
    }

    /// Every member.
    pub fn iter(&self) -> impl Iterator<Item = &Member> {
        self.members.iter()
    }

    /// How many members.
    #[must_use]
    pub fn len(&self) -> usize {
        self.members.len()
    }

    /// Whether there are no members.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.members.is_empty()
    }

    /// The candidates of `epoch` with their indices.
    pub fn candidates(&self, epoch: u64) -> impl Iterator<Item = (u32, &Identity)> {
        (0u32..).zip(self.members.iter()).filter(move |(_, m)| m.candidate(epoch)).map(|(i, m)| (i, &m.id))
    }

    /// The indices of the eligible verifiers of `epoch` (`n333_rules::eligible`).
    #[must_use]
    pub fn eligible(&self, epoch: u64) -> Vec<u32> {
        eligible(epoch, self.members.iter().map(move |m| m.standing(epoch)))
    }

    /// The draw ring of `epoch`: its eligible verifiers in ring order.
    #[must_use]
    pub fn ring(&self, epoch: u64) -> Ring {
        let ids = self.eligible(epoch);
        Ring::new(epoch, ids.into_iter().filter_map(|i| Some((i, &self.get(i)?.id))))
    }

    /// How many active peers (candidates) `epoch` has.
    #[must_use]
    pub fn active(&self, epoch: u64) -> usize {
        self.candidates(epoch).count()
    }

    /// Bytes of memory the roll holds per member (for measurement).
    #[must_use]
    pub fn bytes_per_member(&self) -> usize {
        core::mem::size_of::<Member>()
    }

    /// Counters can never exceed the window; this is the bound they are kept under.
    #[must_use]
    pub fn window() -> u16 {
        u16::try_from(ATTENDANCE_WINDOW).unwrap_or(u16::MAX)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn m(b: u8, enrolled: u32, live: u32) -> Member {
        Member {
            id: Identity([b; 32]),
            enrolled,
            live,
            enrollment_at: 0,
            inception_at: 0,
            live_at: NONE,
            address_at: NONE,
            present: 0,
            absent: 0,
            recent: u32::MAX,
        }
    }

    #[test]
    fn leaves_and_freshness() {
        let mut x = m(1, 10, 10);
        x.recent = 0;
        assert!(x.has_leaf(10) && !x.has_leaf(9));
        assert!(x.saw_leaf(12));
        assert!(x.has_leaf(12) && x.has_leaf(10) && !x.has_leaf(11));
        assert!(x.saw_leaf(11));
        assert!(!x.saw_leaf(11));
        assert!(x.fresh(13) && x.fresh(14) && x.fresh(15) && !x.fresh(16));
        assert!(x.saw_leaf(100));
        assert!(!x.has_leaf(12) && !x.fresh(101) && x.fresh(102));
    }

    #[test]
    fn sixty_four_bytes_and_sorted() {
        assert_eq!(core::mem::size_of::<Member>(), 64);
        let mut r = Roll::default();
        assert!(r.insert(m(9, 10, 10)));
        assert!(r.insert(m(3, 10, 10)));
        assert!(!r.insert(m(3, 11, 11)));
        assert_eq!(r.find(&Identity([3; 32])).map(|x| x.0), Some(0));
        assert_eq!(r.find(&Identity([9; 32])).map(|x| x.0), Some(1));
        assert_eq!(r.changed(), 2);
    }

    #[test]
    fn candidates_follow_the_rules() {
        let mut r = Roll::default();
        r.insert(m(1, 100, 100));
        r.insert(m(2, 101, 101));
        r.insert(m(3, 50, 60));
        assert_eq!(r.active(101), 1, "1 and 2 are novices; 3 is live until 393");
        assert_eq!(r.active(102), 2);
        assert_eq!(r.active(103), 3);
        assert_eq!(r.ring(103).len(), 2, "3 is a candidate but not fresh: it is judged, it does not verify");
        assert_eq!(r.active(393), 3);
        assert_eq!(r.active(394), 2);
    }
}
