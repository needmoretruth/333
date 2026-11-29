//! Leaves, inner nodes and subtrees.

use alloc::vec::Vec;
use n333_crypto::{Seed, domain, hash_parts};

/// A node of the tree, leaf or inner.
pub type Node = [u8; 32];

/// The smallest batch height an identity may choose: 16 epochs a batch.
pub const MIN_HEIGHT: u32 = 4;

/// The largest batch height: 2^24 epochs, about ten thousand years a batch.
pub const MAX_HEIGHT: u32 = 24;

/// The batch height a new identity gets unless it asks for another.
///
/// Not frozen: the height is written in each identity document and is only a
/// performance knob (owner, D-94: "333 is infinite"). An identity has no lifetime;
/// its presence trees are batches, each committed by a signed batch record before
/// the last one runs out. 2^20 epochs x 19,980 s is 664 years a batch, so most
/// identities never chain; making one costs about 3.1 million SHA-256 blocks (a
/// tenth of a second on a PC, done once, possibly on another machine).
pub const DEFAULT_HEIGHT: u32 = 20;

/// The seed of batch number `batch` of an identity.
///
/// FROZEN: `H("333.v2.batch", seed, batch as 4 bytes big-endian)`. Each batch is a
/// fresh tree, so revealing every leaf of one says nothing about the next.
#[must_use]
pub fn batch_seed(seed: &Seed, batch: u32) -> Seed {
    Seed::from_bytes(hash_parts(domain::BATCH_SEED, &[seed.as_bytes(), &batch.to_be_bytes()]))
}

/// The secret leaf of epoch number `index` (counted from the start of its batch).
///
/// FROZEN: `H("333.v2.leaf", seed, index as 4 bytes big-endian)`. One SHA-256 block.
#[must_use]
pub fn leaf(seed: &Seed, index: u32) -> Node {
    hash_parts(domain::LEAF, &[seed.as_bytes(), &index.to_be_bytes()])
}

/// The inner node at `level` (1 to the height) and position `index` in that level.
///
/// FROZEN: `H("333.v2.node", level as 1 byte, index as 4 bytes, left, right)`. The
/// position is hashed in so that a node cannot be presented at another place.
#[must_use]
pub fn parent(level: u32, index: u32, left: &Node, right: &Node) -> Node {
    // Levels are at most MAX_HEIGHT (24), so the byte holds them.
    let level = u8::try_from(level).unwrap_or(u8::MAX);
    hash_parts(domain::NODE, &[&[level], &index.to_be_bytes(), left, right])
}

/// A partly built subtree on the treehash stack.
#[derive(Clone, Copy)]
struct Pending {
    level: u32,
    index: u32,
    node: Node,
}

/// Computes the root of the subtree at (`level`, `sub_index`) and, for the leaf
/// `target` inside it, the siblings along the way up (`path[0..level]`).
///
/// Memory is one stack entry per level (treehash), not the whole subtree: the
/// running node builds a 1,024-leaf subtree each epoch and should not hold 32 KB to
/// do it. If `target` is outside the subtree, the path is left untouched.
pub fn subtree_with_path(seed: &Seed, level: u32, sub_index: u32, target: u32, path: &mut [Node]) -> Node {
    let first = sub_index << level;
    let count = 1u32 << level;
    let mut stack = [Pending { level: 0, index: 0, node: [0; 32] }; MAX_HEIGHT as usize + 1];
    let mut top = 0usize;
    for j in first..first + count {
        let mut cur = Pending { level: 0, index: j, node: leaf(seed, j) };
        loop {
            capture(&cur, target, level, path);
            let below = top.checked_sub(1).and_then(|i| stack.get(i)).copied();
            match below {
                Some(left) if left.level == cur.level => {
                    top -= 1;
                    let up = cur.level + 1;
                    cur = Pending { level: up, index: cur.index >> 1, node: parent(up, cur.index >> 1, &left.node, &cur.node) };
                }
                _ => break,
            }
        }
        if let Some(slot) = stack.get_mut(top) {
            *slot = cur;
            top += 1;
        }
    }
    stack.first().map_or([0; 32], |p| p.node)
}

/// Records `node` in `path` if it is the sibling of `target` at its level.
fn capture(node: &Pending, target: u32, below: u32, path: &mut [Node]) {
    if node.level < below
        && node.index == (target >> node.level) ^ 1
        && let Some(slot) = path.get_mut(node.level as usize)
    {
        *slot = node.node;
    }
}

/// The nodes at level `split` for positions `range`, each the root of a full subtree.
///
/// Building a whole tree is computing all 2^(height - split) of these and then the few
/// levels above; the callers on a machine with threads split the range between them.
#[must_use]
pub fn split_nodes(seed: &Seed, split: u32, range: core::ops::Range<u32>) -> Vec<Node> {
    let mut none: [Node; 0] = [];
    range.map(|i| subtree_with_path(seed, split, i, u32::MAX, &mut none)).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Builds every level of a small subtree the plain way, to check treehash.
    fn naive(seed: &Seed, level: u32, sub: u32) -> Vec<Vec<Node>> {
        let first = sub << level;
        let mut levels = alloc::vec![(first..first + (1 << level)).map(|j| leaf(seed, j)).collect::<Vec<_>>()];
        for l in 1..=level {
            let below = &levels[l as usize - 1];
            let base = sub << (level - l);
            let next = (0..below.len() / 2).map(|k| parent(l, base + k as u32, &below[2 * k], &below[2 * k + 1])).collect();
            levels.push(next);
        }
        levels
    }

    #[test]
    fn treehash_matches_the_plain_build_and_finds_the_path() {
        let seed = Seed::from_bytes([3; 32]);
        let (level, sub) = (5, 6);
        let levels = naive(&seed, level, sub);
        let target = (sub << level) + 19;
        let mut path = [[0u8; 32]; 5];
        let root = subtree_with_path(&seed, level, sub, target, &mut path);
        assert_eq!(root, levels[5][0]);
        for l in 0..5u32 {
            let pos = (((target >> l) ^ 1) - (sub << (level - l))) as usize;
            assert_eq!(path[l as usize], levels[l as usize][pos], "level {l}");
        }
    }

    #[test]
    fn leaves_differ_by_index_and_seed() {
        let a = Seed::from_bytes([1; 32]);
        let b = Seed::from_bytes([2; 32]);
        assert_ne!(leaf(&a, 0), leaf(&a, 1));
        assert_ne!(leaf(&a, 0), leaf(&b, 0));
    }

    #[test]
    fn position_is_part_of_a_node() {
        let (x, y) = ([1u8; 32], [2u8; 32]);
        assert_ne!(parent(1, 0, &x, &y), parent(1, 1, &x, &y));
        assert_ne!(parent(1, 0, &x, &y), parent(2, 0, &x, &y));
        assert_ne!(parent(1, 0, &x, &y), parent(1, 0, &y, &x));
    }
}
