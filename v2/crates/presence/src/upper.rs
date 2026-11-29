//! The upper levels of a tree, kept on disk, and proving a leaf with them.

use crate::proof::Proof;
use crate::tree::{MAX_HEIGHT, MIN_HEIGHT, Node, parent, split_nodes, subtree_with_path};
use alloc::vec::Vec;
use n333_crypto::Seed;

/// The level from which a node keeps the tree on disk.
///
/// Not frozen: any split gives the same proofs. Ten keeps 2,047 nodes of a
/// height-20 tree (65 KB on disk) and recomputes a 1,024-leaf subtree (about 3,000
/// SHA-256 blocks) per proof, once an epoch. Nothing of the tree stays in memory
/// between proofs. Lower trees use a lower split.
pub const DEFAULT_SPLIT: u32 = 10;

/// Where the upper nodes of a tree can be read from.
pub trait Upper {
    /// The height of the whole tree.
    fn height(&self) -> u32;
    /// The level from which nodes are stored.
    fn split(&self) -> u32;
    /// The node at `level` (at least [`Upper::split`]) and `index`.
    fn node(&self, level: u32, index: u32) -> Option<Node>;
}

/// Upper nodes held in memory, level by level from `split` to the root.
#[derive(Clone)]
pub struct UpperTree {
    height: u32,
    split: u32,
    /// All stored levels, bottom first, flattened.
    nodes: Vec<Node>,
}

/// The split a tree of `height` is stored from.
#[must_use]
pub const fn split_for(height: u32) -> u32 {
    if height < DEFAULT_SPLIT { height / 2 } else { DEFAULT_SPLIT }
}

impl UpperTree {
    /// Builds a whole tree of `height` from `seed` on one thread.
    ///
    /// Machines with threads build the split nodes in parallel with
    /// [`split_nodes`] and call [`UpperTree::from_split_nodes`].
    #[must_use]
    pub fn build(seed: &Seed, height: u32) -> Option<Self> {
        if !(MIN_HEIGHT..=MAX_HEIGHT).contains(&height) {
            return None;
        }
        let split = split_for(height);
        let count = 1u32.checked_shl(height.checked_sub(split)?)?;
        Self::from_split_nodes(height, split, split_nodes(seed, split, 0..count))
    }

    /// Builds the levels above `split` from the nodes at `split`.
    ///
    /// Returns `None` unless the height is allowed and exactly 2^(height - split)
    /// nodes are given.
    #[must_use]
    pub fn from_split_nodes(height: u32, split: u32, bottom: Vec<Node>) -> Option<Self> {
        if !(MIN_HEIGHT..=MAX_HEIGHT).contains(&height) || split > height || bottom.len() != 1usize << (height - split) {
            return None;
        }
        let mut nodes = bottom;
        let mut start = 0usize;
        for level in split + 1..=height {
            let width = 1usize << (height - level + 1);
            for k in 0..width / 2 {
                let left = nodes.get(start + 2 * k).copied()?;
                let right = nodes.get(start + 2 * k + 1).copied()?;
                nodes.push(parent(level, u32::try_from(k).ok()?, &left, &right));
            }
            start += width;
        }
        Some(Self { height, split, nodes })
    }

    /// Reads nodes back from their stored form: height, split, then every level.
    #[must_use]
    pub fn from_bytes(bytes: &[u8]) -> Option<Self> {
        let (&[height, split], rest) = bytes.split_first_chunk::<2>()?;
        let (height, split) = (u32::from(height), u32::from(split));
        if !(MIN_HEIGHT..=MAX_HEIGHT).contains(&height) || split > height {
            return None;
        }
        let want = ((1usize << (height - split + 1)) - 1) * 32;
        if rest.len() != want {
            return None;
        }
        let nodes = rest.chunks_exact(32).map(|c| c.try_into().unwrap_or([0; 32])).collect();
        Some(Self { height, split, nodes })
    }

    /// The stored form.
    #[must_use]
    pub fn to_bytes(&self) -> Vec<u8> {
        // Heights and splits are at most MAX_HEIGHT (24), so a byte holds them.
        let head = [u8::try_from(self.height).unwrap_or(0), u8::try_from(self.split).unwrap_or(0)];
        head.iter().copied().chain(self.nodes.iter().flatten().copied()).collect()
    }

    /// The root: what the identity document (or a batch record) commits to.
    #[must_use]
    pub fn root(&self) -> Node {
        self.nodes.last().copied().unwrap_or([0; 32])
    }
}

impl Upper for UpperTree {
    fn height(&self) -> u32 {
        self.height
    }

    fn split(&self) -> u32 {
        self.split
    }

    fn node(&self, level: u32, index: u32) -> Option<Node> {
        if level < self.split || level > self.height {
            return None;
        }
        let mut start = 0usize;
        for l in self.split..level {
            start += 1usize << (self.height - l);
        }
        self.nodes.get(start + index as usize).copied()
    }
}

/// Proves leaf `index`: recomputes the subtree below the split, reads the rest.
#[must_use]
pub fn prove(seed: &Seed, index: u32, upper: &impl Upper) -> Option<Proof> {
    let (height, split) = (upper.height(), upper.split());
    if index.checked_shr(height).is_none_or(|x| x != 0) || height > MAX_HEIGHT {
        return None;
    }
    let mut path = alloc::vec![[0u8; 32]; height as usize];
    let below = path.get_mut(..split as usize)?;
    let _ = subtree_with_path(seed, split, index >> split, index, below);
    for level in split..height {
        let sibling = (index >> level) ^ 1;
        *path.get_mut(level as usize)? = upper.node(level, sibling)?;
    }
    Some(Proof { index, leaf: crate::tree::leaf(seed, index), path })
}

#[cfg(test)]
mod tests;
