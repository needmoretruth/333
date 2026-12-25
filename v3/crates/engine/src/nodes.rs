//! The nodes of one identity: documents that sign with one key (spec/stable.md 4.2).
//!
//! Every node is a believer of its own: its own document, its own chain, its own
//! leaf each epoch, counted by every observer on its own. What makes several
//! nodes one identity's is the key their records are signed with, which only the
//! identity's holder has. So this node keeps, for each watched document, the
//! first eight bytes of that key (`Entry::owner`), and with them:
//!
//! - chooses among identities, not nodes, whom to contact (owner, B20): of the
//!   nodes of one identity only the one seen longest is a candidate neighbour;
//! - keeps every node of a pinned or local identity past K, as it keeps that
//!   identity (`kin`), and a pinned identity's nodes are all pinned neighbours,
//!   so an observer that watches an identity sees all its nodes' chains.

use crate::engine::Engine;
use crate::journal::Journal;
use crate::platform::Platform;
use crate::policy::Candidate;
use alloc::collections::{BTreeMap, BTreeSet};
use alloc::vec::Vec;
use n333_crypto::PublicKey;
use n333_wire::{Identity, Inception};

/// The owner of a document that signs with `key`: the key's first eight bytes
/// (the key is random, so these tell identities apart; the value never leaves
/// this node).
#[must_use]
pub(crate) fn owner_of(key: &PublicKey) -> u64 {
    let mut b = [0u8; 8];
    if let Some(head) = key.0.get(..8) {
        b.copy_from_slice(head);
    }
    u64::from_be_bytes(b)
}

/// Of the candidates that are nodes of one identity, the one seen longest
/// (ties: the smaller identity), in the order they came.
pub(crate) fn one_per_identity(cands: Vec<(Candidate, u64)>) -> Vec<Candidate> {
    let mut best: BTreeMap<u64, (u32, Identity)> = BTreeMap::new();
    for (c, owner) in &cands {
        let slot = best.entry(*owner).or_insert((c.age, c.id));
        if (c.age, core::cmp::Reverse(c.id)) > (slot.0, core::cmp::Reverse(slot.1)) {
            *slot = (c.age, c.id);
        }
    }
    cands.into_iter().filter(|(c, owner)| best.get(owner).is_some_and(|b| b.1 == c.id)).map(|(c, _)| c).collect()
}

impl<J: Journal, P: Platform> Engine<J, P> {
    /// Whether `id` may go into the watch table past K: a pinned or local
    /// identity, one this node prays for (`crate::guest`), another node of one, or one the neighbour choice keeps
    /// (`policy::keep`).
    pub(crate) fn beyond_limit(&self, id: &Identity) -> bool {
        self.cfg.pinned.contains(id) || self.local_ids.contains_key(id) || self.guests.contains_key(id) || self.kin.contains(id) || self.nb.kept.contains(id)
    }

    /// The owners of the local identities and of the pinned ones watched.
    fn kept_owners(&self) -> BTreeSet<u64> {
        let local = self.locals.iter().map(|l| owner_of(l.public()));
        let pinned = self.cfg.pinned.iter().filter_map(|p| self.watch.find(p).map(|(_, e)| e.owner));
        local.chain(pinned).collect()
    }

    /// Whether a document that signs with the key of `owner` is a node of a
    /// pinned or local identity.
    pub(crate) fn kept_owner(&self, owner: u64) -> bool {
        self.kept_owners().contains(&owner)
    }

    /// Finds the nodes of pinned and local identities again (a local identity
    /// came, an identity rotated, an epoch began).
    pub(crate) fn refresh_kin(&mut self) {
        let owners = self.kept_owners();
        let kin = self
            .watch
            .iter()
            .filter(|e| owners.contains(&e.owner))
            .map(|e| e.id)
            .filter(|id| !self.cfg.pinned.contains(id) && !self.local_ids.contains_key(id))
            .collect();
        self.kin = kin;
    }

    /// The pinned identities and every other node of theirs this node watches:
    /// the user pinned an identity, so all its nodes come first.
    pub(crate) fn pinned_nodes(&self) -> Vec<Identity> {
        let owners: BTreeSet<u64> = self.cfg.pinned.iter().filter_map(|p| self.watch.find(p).map(|(_, e)| e.owner)).collect();
        let mut out = self.cfg.pinned.clone();
        out.extend(self.kin.iter().filter(|id| self.watch.find(id).is_some_and(|(_, e)| owners.contains(&e.owner))));
        out
    }

    /// The documents of the nodes of this process's identities that run
    /// elsewhere and that this node watches: `333-nano rotate` makes their
    /// recovery records beside the local nodes' ones.
    #[must_use]
    pub fn identity_nodes(&self) -> Vec<Inception> {
        let owners: BTreeSet<u64> = self.locals.iter().map(|l| owner_of(l.public())).collect();
        let ids = self.watch.iter().filter(|e| owners.contains(&e.owner) && !self.local_ids.contains_key(&e.id)).map(|e| e.id);
        ids.filter_map(|id| self.inception_of(&id)).collect()
    }

    /// The other watched nodes of the identity `id` is a node of.
    pub(crate) fn siblings(&self, id: &Identity) -> Vec<Identity> {
        let Some((_, me)) = self.watch.find(id) else {
            return Vec::new();
        };
        self.watch.iter().filter(|e| e.owner == me.owner && e.id != *id).map(|e| e.id).collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn cand(b: u8, age: u32) -> Candidate {
        Candidate { id: Identity([b; 32]), ip: None, age }
    }

    #[test]
    fn of_one_identity_the_node_seen_longest_is_the_candidate() {
        let cands = alloc::vec![(cand(1, 5), 7), (cand(2, 9), 7), (cand(3, 1), 8), (cand(4, 9), 7)];
        let kept: Vec<u8> = one_per_identity(cands).iter().map(|c| c.id.0[0]).collect();
        assert_eq!(kept, [2, 3], "the oldest of owner 7 (the smaller of two equals), and owner 8's only node");
    }
}
