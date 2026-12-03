//! Which identities a node watches once it knows more than K, and how it judges
//! the whole network from them (spec/sample.md).
//!
//! Every identity's newest address record has a sample key: its item id, the first
//! 8 bytes of a hash over the exact signed bytes. A new key costs a new signature,
//! and nobody can pick where it falls. Each node watches the K identities whose
//! keys are nearest its own centre (XOR distance), and estimates how many
//! identities were present from how far out it had to reach for K of them: K keys
//! spread evenly over the key space sit `2^64 / N` apart, so the reach tells N.

/// Epochs an identity stays in the samples after its address record was signed
/// or after a node last counted it present, whichever is later.
///
/// FROZEN (rule 1, spec/sample.md): 111 epochs (26 days on the main network).
/// Without an end, every identity that ever existed would keep a place in the
/// samples, and with years of churn most watched places would hold the dead. The
/// estimate's error grows as `1 / sqrt(present share * K)`: an identity that left
/// keeps its place for this long after it was last seen, so a shorter life keeps
/// the share present high (simulated, spec/sample.md: 111 against 333 epochs).
/// Its leaves keep a running identity in, so it signs no record to stay.
pub const RECORD_LIFE: u64 = 111;

/// Epochs a node may have run through none of before it signs its record anew
/// when it comes back (by then the nodes that sampled it are about to let it go,
/// and a new record is fresh on its own), and how often a pinned identity outside
/// this node's sample is asked for its newest records (program default,
/// spec/sample.md 2 and 5).
pub const RESIGN_AGE: u64 = 99;

/// How far a key lies from a centre: the keys' XOR as a number.
///
/// FROZEN (rule 1): XOR, so every node's nearest set is a different slice of the
/// same evenly spread keys and the distances of the nearest follow one law
/// whatever the centre.
#[must_use]
pub const fn distance(key: u64, centre: u64) -> u64 {
    key ^ centre
}

/// Whether an address record of epoch `stated` is new enough to enter a sample
/// on its own in epoch `epoch`, before any leaf of its identity was counted.
///
/// FROZEN (rule 1): from its own epoch (one ahead is accepted, as for every
/// record) until [`RECORD_LIFE`] epochs later.
#[must_use]
pub const fn fresh(stated: u64, epoch: u64) -> bool {
    alive(stated, 0, epoch)
}

/// Whether an identity whose address record is of epoch `stated` and that this
/// node last counted present in epoch `seen` (0: never) is in the sample in
/// epoch `epoch`.
///
/// FROZEN (rule 1): while the later of the two is less than [`RECORD_LIFE`]
/// epochs old. Liveness is what the sample needs of the record after its first
/// days, and the leaves show it; re-signing to show it was half of a node's
/// traffic (`n333-lab sample`, spec/sample.md 7).
#[must_use]
pub const fn alive(stated: u64, seen: u64, epoch: u64) -> bool {
    let last = if seen > stated { seen } else { stated };
    stated <= epoch.saturating_add(1) && epoch < last.saturating_add(RECORD_LIFE)
}

/// The estimated number of present identities from a sample that holds every
/// fresh identity whose key lies within `reach`: `held` of them lie within it
/// and `present` of those were present in the epoch.
///
/// FROZEN (rule 1, spec/sample.md): `(held - 1) * 2^64 / (reach + 1) * present
/// / held`, in integer arithmetic, rounded down once. `reach` is the distance of
/// the farthest held key; for the `held`-th smallest of N evenly spread values,
/// `(held - 1) / (reach / 2^64)` is an unbiased estimate of N (the k-minimum-
/// values estimator), here of the identities with fresh records, with a relative
/// error of about `1 / sqrt(held)`; the present share of the sample carries it
/// over to the present identities. Every held identity counts, also one that
/// entered the sample in the epoch itself: it entered because it had just signed,
/// so leaving it out would leave out the present ones (simulated: -1.2% bias).
/// A sample that never had to leave anybody out is the whole network and is
/// counted exactly (`reach` = `u64::MAX`).
#[must_use]
pub fn estimate(held: u64, reach: u64, present: u64) -> u64 {
    if reach == u64::MAX {
        return present;
    }
    if held == 0 {
        return 0;
    }
    // One division, so only the final result is rounded: the numerator fits in
    // 128 bits while held and present stay below 2^32 (K is thousands), and
    // saturates beyond.
    let num = u128::from(held - 1).saturating_mul(u128::from(present));
    let den = (u128::from(reach) + 1).saturating_mul(u128::from(held));
    let out = num.checked_shl(64).filter(|n| n >> 64 == num).map_or(u128::MAX, |n| n / den);
    u64::try_from(out).unwrap_or(u64::MAX)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn freshness_ends() {
        assert!(fresh(100, 100));
        assert!(fresh(101, 100), "one epoch ahead, as every record");
        assert!(!fresh(102, 100));
        assert!(fresh(100, 210));
        assert!(!fresh(100, 211));
        assert!(alive(100, 300, 410), "seen within the life");
        assert!(!alive(100, 300, 411));
        assert!(!alive(102, 300, 100), "a record from the future stays out");
        assert_eq!(alive(100, 0, 210), fresh(100, 210));
    }

    #[test]
    fn estimate_reads_the_reach() {
        // 1,600 keys spread evenly: the 101st nearest is a sixteenth of the way out.
        let reach = (1 << 60) - 1;
        assert_eq!(estimate(101, reach, 101), 1_600);
        assert_eq!(estimate(101, reach, 0), 0);
        assert_eq!(estimate(101, reach, 50), 792, "rounded down once");
        assert_eq!(estimate(7, u64::MAX, 5), 5, "nobody left out: exact");
        assert_eq!(estimate(0, 0, 0), 0);
        assert_eq!(estimate(u64::from(u32::MAX), 0, u64::from(u32::MAX)), u64::MAX, "saturates");
    }
}
