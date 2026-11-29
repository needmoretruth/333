//! Peer policy: whom this node pushes to and reconciles with. Client policy, not
//! protocol.
//!
//! Nothing here is checked by other nodes; a different implementation may choose
//! differently and still interoperate (owner, B52). The program default weights
//! identities by how long this node has seen them and how often it counted them
//! (owner, B53), but keeps a share of picks uniform so that new identities and identities
//! the weighting would starve are still reached, and it never picks only the oldest.
//! The user can pin identities, which are then tried first. Randomness comes from this
//! node's own OS generator only: no value shared with other nodes decides a pick.

use n333_wire::Identity;

/// Out of 4 picks, how many are uniform rather than weighted (program default).
/// One in four keeps every identity reachable and reaches new identities.
pub const UNIFORM_SHARE: u8 = 1;

/// The weight cap in epochs: an identity seen longer than this counts as seen this
/// long, so that the weighting favours the established without a monopoly.
pub const AGE_CAP: u64 = 999;

/// An identity's weight: epochs this node has seen it (capped) plus the epochs it
/// counted it present.
#[must_use]
pub fn weight(seen_for: u64, present: u32) -> u64 {
    1 + seen_for.min(AGE_CAP) + u64::from(present)
}

/// Picks one identity out of `options` (identity and weight, all dialable), given
/// 32 random bytes. Pinned identities come first, in the user's order.
#[must_use]
pub fn pick(options: &[(Identity, u64)], pinned: &[Identity], random: &[u8; 32]) -> Option<Identity> {
    if let Some(p) = pinned.iter().find(|p| options.iter().any(|(id, _)| id == *p)) {
        return Some(*p);
    }
    let n = u64::try_from(options.len()).ok().filter(|n| *n > 0)?;
    let [a, b, c, d, e, f, g, h, choice, ..] = *random;
    let r = u64::from_be_bytes([a, b, c, d, e, f, g, h]);
    if choice % 4 < UNIFORM_SHARE {
        return options.get(usize::try_from(r % n).ok()?).map(|o| o.0);
    }
    let total: u64 = options.iter().map(|o| o.1).sum();
    let mut target = r % total.max(1);
    for (id, w) in options {
        if target < *w {
            return Some(*id);
        }
        target -= w;
    }
    options.last().map(|o| o.0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pinned_first_then_weighted_with_a_uniform_share() {
        let (old, young) = (Identity([1; 32]), Identity([2; 32]));
        let options = [(old, weight(900, 600)), (young, weight(1, 0))];
        assert_eq!(pick(&options, &[young], &[0; 32]), Some(young));
        let mut hits = [0u32; 2];
        for i in 0..4000u32 {
            let mut r = n333_crypto::hash(b"test", &i.to_be_bytes());
            r[8] = u8::try_from(i % 4).unwrap();
            let id = pick(&options, &[], &r).unwrap();
            hits[usize::from(id == young)] += 1;
        }
        // The old identity is picked far more often, the new one still about one in
        // eight times (half of the uniform quarter).
        assert!(hits[0] > 3 * hits[1], "{hits:?}");
        assert!(hits[1] > 300, "{hits:?}");
    }
}
