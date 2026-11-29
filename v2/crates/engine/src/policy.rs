//! Peer policy: whom this node reconciles with. Client policy, not protocol.
//!
//! Nothing here is checked by other nodes; a different implementation may choose
//! differently and still interoperate (owner, B52). The program default weights
//! members by verifiable age and continuity, the strongest trust signal there is
//! (owner, B53), but keeps a share of picks uniform so that newcomers and members
//! the weighting would starve are still reached, and it never picks only the oldest.
//! The user can pin members, who are then tried first.

use n333_roll::Member;
use n333_wire::Identity;

/// Out of 4 picks, how many are uniform rather than weighted (program default).
/// One in four keeps every member reachable and lets newcomers in.
pub const UNIFORM_SHARE: u8 = 1;

/// The weight cap in epochs: a member older than this counts as this old, so that
/// the weighting favours the established without giving the very oldest a monopoly.
pub const AGE_CAP: u64 = 999;

/// A member's weight: epochs since enrollment (capped) plus its present epochs.
#[must_use]
pub fn weight(m: &Member, epoch: u64) -> u64 {
    let age = epoch.saturating_sub(u64::from(m.enrolled)).min(AGE_CAP);
    1 + age + u64::from(m.present)
}

/// Picks one peer out of `options` (members this node can dial), given 32 random
/// bytes. Pinned members come first, in the user's order.
#[must_use]
pub fn pick<'a>(options: &[&'a Member], pinned: &[Identity], epoch: u64, random: &[u8; 32]) -> Option<&'a Member> {
    if let Some(m) = pinned.iter().find_map(|p| options.iter().find(|m| m.id == *p)) {
        return Some(m);
    }
    let n = u64::try_from(options.len()).ok().filter(|n| *n > 0)?;
    let [a, b, c, d, e, f, g, h, choice, ..] = *random;
    let r = u64::from_be_bytes([a, b, c, d, e, f, g, h]);
    if choice % 4 < UNIFORM_SHARE {
        return options.get(usize::try_from(r % n).ok()?).copied();
    }
    let total: u64 = options.iter().map(|m| weight(m, epoch)).sum();
    let mut target = r % total.max(1);
    for m in options {
        let w = weight(m, epoch);
        if target < w {
            return Some(m);
        }
        target -= w;
    }
    options.last().copied()
}

#[cfg(test)]
mod tests {
    use super::*;
    use n333_roll::NONE;

    fn member(n: u8, enrolled: u32) -> Member {
        Member {
            id: Identity([n; 32]),
            enrolled,
            live: 900,
            enrollment_at: 0,
            inception_at: 0,
            live_at: NONE,
            address_at: NONE,
            present: 0,
            absent: 0,
            recent: 0,
        }
    }

    #[test]
    fn pinned_first_then_weighted_with_a_uniform_share() {
        let old = member(1, 0);
        let young = member(2, 899);
        let options = [&old, &young];
        assert_eq!(pick(&options, &[young.id], 900, &[0; 32]).map(|m| m.id), Some(young.id));
        let mut hits = [0u32; 2];
        for i in 0..4000u32 {
            let mut r = n333_crypto::hash(b"test", &i.to_be_bytes());
            r[8] = u8::try_from(i % 4).unwrap();
            let id = pick(&options, &[], 900, &r).unwrap().id;
            hits[usize::from(id == young.id)] += 1;
        }
        // The old member is picked far more often, the newcomer still about one in
        // eight times (half of the uniform quarter).
        assert!(hits[0] > 3 * hits[1], "{hits:?}");
        assert!(hits[1] > 300, "{hits:?}");
    }
}
