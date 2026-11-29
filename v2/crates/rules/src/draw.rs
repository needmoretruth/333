//! The ring draw: who verifies whom in an epoch.
//!
//! Every member has a fixed point on a ring of 2^32 places, the hash of its
//! identity, and every prover a fresh aim each epoch. A prover's verifiers are the
//! first three eligible members (see `eligible`) clockwise from its aim, itself
//! skipped. Points are fixed so that a node can keep a small neighbourhood of the
//! ring instead of the whole roll (owner, B36); aims change every epoch so that
//! nobody keeps the same verifiers. Nobody picks verifiers and everybody computes the
//! same ones from the same records. With fewer than four eligible members a prover
//! has fewer verifiers; nobody is invented to fill the places.

use alloc::vec::Vec;
use n333_crypto::{domain, hash_parts};
use n333_wire::Identity;

/// How many verifiers each prover is drawn.
///
/// FROZEN (design): three.
pub const DRAWN: usize = 3;

/// How many verifiers clockwise a prover presents to, and whose testimony counts.
///
/// FROZEN (rule 1): the three drawn and one more. Eligibility depends on leaves
/// that travel in records, so a prover and a judge can disagree by one member at
/// the edge of the draw; the extra place keeps an honest presence counted then. The
/// prover still has no choice: the four are fixed by the records. Silence is judged
/// over the three drawn only.
pub const REACH: usize = DRAWN + 1;

/// A member's fixed point on the ring.
///
/// FROZEN: the first four bytes of `H("333.v2.draw.pt", identity)`. Four bytes keep a
/// ring entry at eight bytes in memory; equal points are ordered by identity.
#[must_use]
pub fn point(id: &Identity) -> u32 {
    let [a, b, c, d, ..] = hash_parts(domain::DRAW_POINT, &[&id.0]);
    u32::from_be_bytes([a, b, c, d])
}

/// A prover's aim in `epoch`: the first four bytes of `H("333.v2.draw.am", epoch,
/// identity)`. FROZEN.
#[must_use]
pub fn aim(epoch: u64, id: &Identity) -> u32 {
    let [a, b, c, d, ..] = hash_parts(domain::DRAW_AIM, &[&epoch.to_be_bytes(), &id.0]);
    u32::from_be_bytes([a, b, c, d])
}

/// The eligible verifiers of one epoch, in ring order.
///
/// Holds `(point, index)` pairs, eight bytes per member, where `index` is the
/// caller's index of the member. Indices must increase with identity, so that
/// ordering equal points by index orders them by identity, as every node does.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Ring {
    epoch: u64,
    slots: Vec<(u32, u32)>,
}

impl Ring {
    /// The ring of `epoch` over its eligible verifiers (`(index, identity)`, indices
    /// increasing with identity).
    pub fn new<'a>(epoch: u64, eligible: impl Iterator<Item = (u32, &'a Identity)>) -> Self {
        let mut slots: Vec<(u32, u32)> = eligible.map(|(i, id)| (point(id), i)).collect();
        slots.sort_unstable();
        Self { epoch, slots }
    }

    /// The epoch of this ring.
    #[must_use]
    pub const fn epoch(&self) -> u64 {
        self.epoch
    }

    /// How many candidates the epoch has.
    #[must_use]
    pub fn len(&self) -> usize {
        self.slots.len()
    }

    /// Whether the epoch has no candidates.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.slots.is_empty()
    }

    /// Whether the candidate with `index` is on the ring.
    #[must_use]
    pub fn contains(&self, index: u32) -> bool {
        self.slots.iter().any(|s| s.1 == index)
    }

    /// The indices of all candidates, in ring order.
    pub fn indices(&self) -> impl Iterator<Item = u32> + '_ {
        self.slots.iter().map(|s| s.1)
    }

    /// The drawn verifiers of prover (`index`, `id`), in clockwise order.
    ///
    /// The prover need not be a candidate for the ring to answer, but only
    /// candidates are judged; the caller checks that.
    #[must_use]
    pub fn draw(&self, index: u32, id: &Identity) -> Vec<u32> {
        self.first(index, id, DRAWN)
    }

    /// The first `k` eligible members clockwise from the prover's aim, itself skipped.
    ///
    /// A prover presents to one or two more than the three drawn, so that a member
    /// it did not know was eligible still finds its presence counted.
    #[must_use]
    pub fn first(&self, index: u32, id: &Identity, k: usize) -> Vec<u32> {
        let a = aim(self.epoch, id);
        let start = self.slots.partition_point(|s| s.0 < a);
        let n = self.slots.len();
        let mut out = Vec::with_capacity(k);
        for step in 0..n {
            // `(start + step) % n` is below `n`, the length of `slots`.
            let Some(&(_, v)) = self.slots.get((start + step) % n) else {
                break;
            };
            if v != index {
                out.push(v);
            }
            if out.len() == k {
                break;
            }
        }
        out
    }

    /// The verifiers whose testimony counts for the prover: the first [`REACH`].
    #[must_use]
    pub fn reach(&self, index: u32, id: &Identity) -> Vec<u32> {
        self.first(index, id, REACH)
    }

    /// The slot (0, 1 or 2) of verifier `verifier` in the draw of the prover, if drawn.
    #[must_use]
    pub fn slot(&self, prover: u32, prover_id: &Identity, verifier: u32) -> Option<usize> {
        self.draw(prover, prover_id).iter().position(|v| *v == verifier)
    }
}

#[cfg(test)]
mod tests;
