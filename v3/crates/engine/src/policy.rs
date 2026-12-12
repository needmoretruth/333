//! Neighbours: the few nodes this node pushes its leaves to, reconciles with and
//! asks first. Program default, not protocol.
//!
//! A node connects to a bounded set of nodes, never to all of them. Which and how
//! many is the user's choice first: pinned identities always come first, and
//! `neighbours` sets the count. The program fills the rest in two halves:
//!
//! - Age slots: the identities seen longest (design 2.5, in classes of powers of
//!   two, [`age`]): the epochs since this node first saw each, or since the contact
//!   its invitation named first saw it (that contact's seen periods, inherited
//!   when this node joined), while it showed its leaf in at least two thirds of
//!   the epochs this node watched it; otherwise only the epochs counted present.
//!   Every age from [`AGE_CAP`] up is one class, so the nodes that ran longest
//!   are a wide set, not a fixed core. Ties are broken by this node's secret, one
//!   slot per wide IP group first. Making a million fresh identities buys no age:
//!   only running, seen by this node or by the contact it chose, does. Without the
//!   inherited part a node just invited, which has seen nobody yet, filled its age
//!   slots by the tie secret alone, as many fresh nodes as there were.
//! - Kept past K: once this node samples, a burst of new identities whose keys
//!   land near its centre pushes the farthest entries out of its table, old ones
//!   as readily as new, and the age slots could only choose among what is left.
//!   So the neighbours and the next oldest candidates, [`KEEP`] in all, stay in
//!   the table past K like pinned identities (they count against nothing; one
//!   whose key lies inside the reach is a sample member like any other, so the
//!   estimate stays unbiased), and this node keeps fetching their leaves.
//! - Secret slots (Basalt): each slot has a secret drawn from the operating system
//!   and kept in memory, and takes the candidate that ranks first under it, by wide
//!   IP group, then site, then address. One slot's secret is drawn again every
//!   [`RESEED_EPOCHS`] epochs, so the set keeps moving and no one can learn where to
//!   stand. An attacker with many addresses in a few groups wins a slot about as
//!   often as one honest group.
//!
//! A candidate that cannot be dialled, or whose node shows another identity, is
//! skipped until the next epoch and the next best takes its slot. Randomness comes
//! from this node's generator only: no value shared with other nodes decides a pick.

use alloc::collections::BTreeSet;
use alloc::vec::Vec;
use core::net::IpAddr;
use n333_dht::route::{Level, group};
use n333_dht::{Rank, rank};
use n333_wire::Identity;

/// Secret slots of the neighbour set (program default; the other half are age slots).
pub const SECRET_SLOTS: usize = 4;

/// Epochs between two draws of one secret slot's secret (program default).
pub const RESEED_EPOCHS: u64 = 8;

/// The age from which every age is one class (program default): 1,024 epochs,
/// about 237 days. A mass of identities made at once ties with the nodes that ran
/// longest only after running this long itself; below it a node twice as old is
/// a class above. Before 2026-12-05 the age was the epochs counted present of the
/// last 333, so such a mass tied with every old node after 256 epochs.
pub const AGE_CAP: u32 = 1_024;

/// Identities kept in the table past K for the neighbour choice: the neighbours
/// and the next oldest candidates (program default), four times the age slots.
pub const KEEP: usize = 16;

/// The age class of an identity seen `age` epochs: the number of binary digits
/// of `age`, so 1, 2 to 3, 4 to 7 epochs and so on are classes.
#[must_use]
pub const fn age_class(age: u32) -> u32 {
    u32::BITS - age.leading_zeros()
}

/// The age of an identity in `epoch` for the neighbour choice: the epochs since
/// `first_seen` (by this node, or inherited from its contact) while it is steady,
/// that is counted `present` in at least two thirds of the epochs this node
/// watched it of the last 333 (`present + absent`), as for standing; otherwise the
/// epochs counted present. At most [`AGE_CAP`].
#[must_use]
pub fn age(present: u32, absent: u32, first_seen: u32, epoch: u64) -> u32 {
    let steady = u64::from(present) * 3 >= (u64::from(present) + u64::from(absent)) * 2;
    let seen = u32::try_from(epoch.saturating_sub(u64::from(first_seen))).unwrap_or(u32::MAX);
    if steady { seen.min(AGE_CAP) } else { present.min(AGE_CAP) }
}

/// One candidate neighbour: a dialable identity this node watches.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Candidate {
    /// The identity.
    pub id: Identity,
    /// Its IP address, if its stated address is an IP address.
    pub ip: Option<IpAddr>,
    /// Its age ([`age`]).
    pub age: u32,
}

/// The neighbour set and what it was chosen with.
#[derive(Clone, Debug, Default)]
pub(crate) struct Neighbours {
    /// One secret per secret slot, then one for ties among age slots.
    pub secrets: Vec<[u8; 32]>,
    /// The chosen identities, pinned first.
    pub chosen: Vec<Identity>,
    /// The identities kept in the table past K ([`keep`]).
    pub kept: BTreeSet<Identity>,
    /// Candidates that failed this epoch.
    pub failed: BTreeSet<Identity>,
    /// Identities asked for missing leaves this epoch.
    pub asked: BTreeSet<Identity>,
    /// How many identities this node watched when it last asked: more now means
    /// some arrived since, and nobody was asked for their leaves yet.
    pub watched: usize,
    /// Sample keys looked up this epoch because their bucket was empty.
    pub looked: BTreeSet<u64>,
    /// When the next missing-leaf question may go out.
    pub next_ask: u64,
    /// Rounds of questions so far this epoch (a node that samples asks own nodes
    /// from round `DIRECT_FROM` on).
    pub round: u8,
    /// Rounds of questions so far, never reset: each round asks the next contact
    /// of each bucket, so a leaf still missing in the next epoch meets new paths.
    pub turn: u32,
    /// How many dialable identities there were when the set was chosen.
    pub chosen_from: usize,
}

/// Chooses `want` neighbours from `cands`: the pinned ones that are candidates
/// first, then half of the rest by age class, then one per secret.
#[must_use]
pub fn choose(cands: &[Candidate], pinned: &[Identity], want: usize, secrets: &[[u8; 32]]) -> Vec<Identity> {
    let mut out: Vec<Identity> = pinned.iter().filter(|p| cands.iter().any(|c| c.id == **p)).copied().collect();
    let tie = secrets.last().copied().unwrap_or_default();
    let rank_of = |s: &[u8; 32], c: &Candidate| -> Rank { rank(s, c.ip, &c.id.0) };
    let age_target = want.min(out.len() + want.saturating_sub(out.len()).saturating_sub(SECRET_SLOTS.min(want / 2)));
    oldest(cands, &tie, age_target, &mut out);
    for s in secrets.iter().take(SECRET_SLOTS) {
        if out.len() >= want {
            break;
        }
        if let Some(c) = cands.iter().filter(|c| !out.contains(&c.id)).min_by_key(|c| rank_of(s, c)) {
            out.push(c.id);
        }
    }
    // Fewer secrets than slots (or many pinned): fill by the tie secret.
    let mut rest: Vec<&Candidate> = cands.iter().filter(|c| !out.contains(&c.id)).collect();
    rest.sort_unstable_by_key(|c| rank_of(&tie, c));
    out.extend(rest.into_iter().take(want.saturating_sub(out.len())).map(|c| c.id));
    out
}

/// Adds to `out` the oldest candidates not in it until it holds `target`: by age
/// class, ties by the secret `tie`, one per wide IP group first, so old nodes of
/// one provider take one slot.
pub fn oldest(cands: &[Candidate], tie: &[u8; 32], target: usize, out: &mut Vec<Identity>) {
    let mut by_age: Vec<(u32, Rank, Identity, Option<[u8; 17]>)> =
        cands.iter().map(|c| (u32::MAX - age_class(c.age), rank(tie, c.ip, &c.id.0), c.id, c.ip.map(|ip| group(ip, Level::Wide)))).collect();
    by_age.sort_unstable();
    let mut groups = Vec::new();
    for pass in 0..2 {
        for (_, _, id, g) in &by_age {
            if out.len() >= target {
                return;
            }
            if out.contains(id) || (pass == 0 && g.is_some_and(|g| groups.contains(&g))) {
                continue;
            }
            groups.extend(*g);
            out.push(*id);
        }
    }
}

/// The identities to keep in the table past K: the `chosen` neighbours, then
/// the oldest of `cands` (as the age slots choose them, also those that failed
/// this epoch) until [`KEEP`] are held.
#[must_use]
pub fn keep(cands: &[Candidate], chosen: &[Identity], secrets: &[[u8; 32]]) -> BTreeSet<Identity> {
    let mut out = chosen.to_vec();
    oldest(cands, &secrets.last().copied().unwrap_or_default(), KEEP.max(chosen.len()), &mut out);
    out.into_iter().collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use core::net::Ipv4Addr;

    fn cand(k: u8, a: u8, age: u32) -> Candidate {
        Candidate { id: Identity([k; 32]), ip: Some(IpAddr::V4(Ipv4Addr::new(10, a, k, 1))), age }
    }

    #[test]
    fn pinned_first_then_the_oldest_then_one_per_secret() {
        let secrets: Vec<[u8; 32]> = (0..5u8).map(|s| [s; 32]).collect();
        // Two hundred fresh identities in one /16, four old ones elsewhere, one pinned.
        let mut cands: Vec<Candidate> = (0..200u8).map(|k| cand(k, 66, 0)).collect();
        cands.extend((200..204u8).map(|k| cand(k, k - 190, 300)));
        let pinned = [Identity([7; 32])];
        let n = choose(&cands, &pinned, 8, &secrets);
        assert_eq!(n.len(), 8);
        assert_eq!(n[0], pinned[0]);
        // The three age slots after the pin go to old identities.
        assert!(n[1..4].iter().all(|id| id.0[0] >= 200), "{n:?}");
        assert_eq!(age_class(0), 0);
        assert_eq!((age_class(1), age_class(3), age_class(4), age_class(333)), (1, 2, 3, 9));
        // The user's count rules: two neighbours, both pinned if pinned.
        let two = [Identity([1; 32]), Identity([2; 32])];
        assert_eq!(choose(&cands, &two, 2, &secrets), two.to_vec());
        assert!(choose(&cands[..3], &[], 8, &secrets).len() == 3);
    }

    #[test]
    fn age_counts_the_seen_period_of_a_steady_identity_up_to_the_cap() {
        // Seen since epoch 100, steady: the seen period, however few epochs of it
        // fall in the window.
        assert_eq!(age(300, 33, 100, 1_000), 900);
        assert_eq!(age(0, 0, 100, 1_000), 900, "inherited: not watched here yet");
        assert_eq!(age(333, 0, 0, 100_000), AGE_CAP);
        // Unsteady: only the epochs counted present.
        assert_eq!(age(100, 233, 100, 1_000), 100);
        assert_eq!(age_class(AGE_CAP), age_class(AGE_CAP + 1_000));
        assert!(age_class(AGE_CAP - 1) < age_class(AGE_CAP));
    }

    #[test]
    fn keep_holds_the_neighbours_and_the_oldest() {
        let secrets: Vec<[u8; 32]> = (0..5u8).map(|s| [s; 32]).collect();
        let mut cands: Vec<Candidate> = (0..100u8).map(|k| cand(k, 66, 3)).collect();
        cands.extend((100..120u8).map(|k| cand(k, k, 900)));
        let chosen = [Identity([1; 32]), Identity([2; 32])];
        let kept = keep(&cands, &chosen, &secrets);
        assert_eq!(kept.len(), KEEP);
        assert!(chosen.iter().all(|c| kept.contains(c)));
        assert_eq!(kept.iter().filter(|id| id.0[0] >= 100).count(), KEEP - 2, "the rest are the old ones");
    }

    #[test]
    fn a_crowded_group_takes_few_secret_slots() {
        // All equally old: slots spread over groups, not addresses. Two hundred
        // addresses in one /16 against four lone /16s: the four lone nodes are all
        // chosen in nearly every draw of secrets.
        let mut all_lone = 0;
        for s in 0u8..100 {
            let secrets: Vec<[u8; 32]> = (0..5u8).map(|k| n333_crypto::hash(b"t", &[s, k])).collect();
            let mut cands: Vec<Candidate> = (0..200u8).map(|k| cand(k, 66, 5)).collect();
            cands.extend((200..204u8).map(|k| cand(k, k - 190, 5)));
            let n = choose(&cands, &[], 8, &secrets);
            all_lone += u32::from(n.iter().filter(|id| id.0[0] >= 200).count() == 4);
        }
        assert!(all_lone >= 85, "{all_lone}");
    }
}
