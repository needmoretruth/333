//! Resuming a proof: a node that holds an identity's proof of an earlier leaf needs
//! only the lowest siblings of a later one (design 2.2).

use crate::proof::Proof;
use crate::tree::{Node, parent};
use alloc::vec::Vec;

/// How many of the lowest siblings a node holding the proof of leaf `from` needs to
/// check leaf `to` of the same tree of `height`; the whole path (`height`) when
/// `to` is not later than `from`.
///
/// Above the level where the two leaves meet the siblings are the same; at the level
/// just below, the sibling of `to` is `from`'s own ancestor, which the holder
/// computes; only the siblings under it are new. One leaf on, that is on average one
/// sibling: the mean carry of a binary counter.
#[must_use]
pub const fn lower_needed(from: u32, to: u32, height: u32) -> u32 {
    if to <= from {
        return height;
    }
    let meet = 32 - (from ^ to).leading_zeros();
    let n = meet.saturating_sub(1);
    if n > height { height } else { n }
}

/// The ancestor of `old`'s leaf at `level` (the leaf itself at level 0).
fn ancestor(old: &Proof, level: usize) -> Node {
    let mut node = old.leaf;
    let mut pos = old.index;
    for (lv, sibling) in (1..).zip(old.path.iter().take(level)) {
        let up = pos >> 1;
        node = if pos & 1 == 0 { parent(lv, up, &node, sibling) } else { parent(lv, up, sibling, &node) };
        pos = up;
    }
    node
}

/// The proof of leaf `to` from the proof `old` of an earlier leaf of the same tree,
/// the new `leaf` and the `lower` siblings sent for it.
///
/// `None` unless `lower` holds exactly the [`lower_needed`] siblings. The result is
/// not checked here: the caller checks it against the root like any other proof, so
/// a wrong sibling or a wrong old proof only makes a proof that fails.
#[must_use]
pub fn resume(old: &Proof, to: u32, leaf: Node, lower: &[Node]) -> Option<Proof> {
    let height = old.height();
    let need = usize::try_from(lower_needed(old.index, to, height)).ok()?;
    if to <= old.index || to >> height != 0 || lower.len() != need {
        return None;
    }
    let mut path = Vec::with_capacity(old.path.len());
    path.extend_from_slice(lower);
    if need < old.path.len() {
        path.push(ancestor(old, need));
        path.extend_from_slice(old.path.get(need + 1..)?);
    }
    Some(Proof { index: to, leaf, path })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::upper::{UpperTree, prove};
    use n333_crypto::Seed;

    #[test]
    fn every_later_leaf_resumes_from_every_earlier_one() {
        let seed = Seed::from_bytes([5; 32]);
        let tree = UpperTree::build(&seed, 6).unwrap();
        let proofs: Vec<Proof> = (0..64).map(|i| prove(&seed, i, &tree).unwrap()).collect();
        for a in 0..64u32 {
            for b in a + 1..64 {
                let (old, new) = (&proofs[a as usize], &proofs[b as usize]);
                let n = lower_needed(a, b, 6) as usize;
                let back = resume(old, b, new.leaf, &new.path[..n]).unwrap();
                assert_eq!(&back, new, "{a} -> {b}");
                assert!(back.proves(&tree.root(), 6, b));
                assert!(resume(old, b, new.leaf, &new.path[..6]).is_none() || n == 6, "too many siblings is refused");
            }
        }
        assert!(resume(&proofs[5], 5, proofs[5].leaf, &[]).is_none(), "not later");
    }

    #[test]
    fn one_leaf_on_is_one_sibling_on_average() {
        let total: u32 = (0..(1u32 << 20) - 1).map(|i| lower_needed(i, i + 1, 20)).sum();
        let mean = f64::from(total) / f64::from((1u32 << 20) - 1);
        assert!((mean - 1.0).abs() < 0.001, "{mean}");
        assert_eq!(lower_needed(4, 5, 20), 0, "the new sibling is the old leaf");
        assert_eq!(lower_needed(7, 8, 20), 3);
        assert_eq!(lower_needed(9, 9, 20), 20);
    }
}
