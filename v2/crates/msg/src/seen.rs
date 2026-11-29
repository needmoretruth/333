//! The witness tree: one verifier's provers of one epoch under one root.
//!
//! A verifier signs once an epoch, over the root of this tree, instead of once per
//! prover. Each prover then carries its leaf's path to the signed root. With an
//! average of three provers per verifier that cuts the signatures a node makes and
//! receives, which are almost all of its traffic and of an archive's disk.

use alloc::vec::Vec;
use n333_crypto::{Digest, domain, hash_parts};
use n333_wire::Identity;

/// The leaf of one prover: its identity and the presence leaf it showed.
///
/// FROZEN: `H("333.v2.seen", prover, leaf)`.
#[must_use]
pub fn seen_leaf(prover: &Identity, leaf: &Digest) -> Digest {
    hash_parts(domain::SEEN, &[&prover.0, leaf])
}

/// FROZEN: `H("333.v2.seen.node", left, right)`. Leaves and nodes use different
/// domains, so a node can never pass for a leaf.
fn node(left: &Digest, right: &Digest) -> Digest {
    hash_parts(domain::SEEN_NODE, &[left, right])
}

/// One level up: pairs are hashed, an odd last node moves up unchanged.
fn up(level: &[Digest]) -> Vec<Digest> {
    level.chunks(2).map(|pair| if let [l, r] = pair { node(l, r) } else { pair.first().copied().unwrap_or([0; 32]) }).collect()
}

/// The root over `leaves` in the order given (the verifier sorts them by prover).
///
/// FROZEN shape: pairs from the left, an odd last node promoted. No leaves give the
/// zero root, which no verifier signs.
#[must_use]
pub fn seen_root(leaves: &[Digest]) -> Digest {
    let mut level = leaves.to_vec();
    while level.len() > 1 {
        level = up(&level);
    }
    level.first().copied().unwrap_or([0; 32])
}

/// The siblings of leaf `index` from the bottom up, skipping levels where it was
/// promoted without a sibling.
#[must_use]
pub fn seen_path(leaves: &[Digest], index: usize) -> Vec<Digest> {
    let mut path = Vec::new();
    let mut level = leaves.to_vec();
    let mut i = index;
    while level.len() > 1 {
        if let Some(sibling) = level.get(i ^ 1) {
            path.push(*sibling);
        }
        level = up(&level);
        i /= 2;
    }
    path
}

/// Whether `leaf` at `index` of `count` leaves leads to `root` along `path`.
#[must_use]
pub fn seen_proves(leaf: &Digest, index: u32, count: u32, path: &[Digest], root: &Digest) -> bool {
    if index >= count {
        return false;
    }
    let (mut node_now, mut i, mut width) = (*leaf, index, count);
    let mut siblings = path.iter();
    while width > 1 {
        let has_sibling = (i ^ 1) < width;
        if has_sibling {
            let Some(s) = siblings.next() else {
                return false;
            };
            node_now = if i & 1 == 0 { node(&node_now, s) } else { node(s, &node_now) };
        }
        i /= 2;
        width = width.div_ceil(2);
    }
    siblings.next().is_none() && node_now == *root
}

#[cfg(test)]
mod tests {
    use super::*;

    fn leaves(n: u8) -> Vec<Digest> {
        (0..n).map(|i| seen_leaf(&Identity([i; 32]), &[i ^ 0x55; 32])).collect()
    }

    #[test]
    fn every_leaf_proves_for_every_size() {
        for n in 1..=17u8 {
            let l = leaves(n);
            let root = seen_root(&l);
            for i in 0..usize::from(n) {
                let path = seen_path(&l, i);
                assert!(seen_proves(&l[i], i as u32, u32::from(n), &path, &root), "n {n} i {i}");
                let other = (i + 1) % usize::from(n);
                if other != i {
                    assert!(!seen_proves(&l[other], i as u32, u32::from(n), &path, &root), "n {n} i {i}");
                }
            }
        }
    }

    #[test]
    fn a_wrong_count_or_extra_sibling_fails() {
        let l = leaves(5);
        let root = seen_root(&l);
        let mut path = seen_path(&l, 4);
        assert!(seen_proves(&l[4], 4, 5, &path, &root));
        assert!(!seen_proves(&l[4], 5, 5, &path, &root));
        path.push([0; 32]);
        assert!(!seen_proves(&l[4], 4, 5, &path, &root));
    }
}
