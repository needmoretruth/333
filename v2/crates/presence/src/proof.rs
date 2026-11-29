//! A presence proof: one leaf and its path to the root of its batch.

use crate::tree::{MAX_HEIGHT, MIN_HEIGHT, Node, parent};
use alloc::vec::Vec;

/// Length of an encoded proof for a tree of `height`.
///
/// FROZEN layout: index (4 bytes big-endian) + leaf (32) + `height` siblings
/// bottom-up. At the default height of 20 that is 676 bytes.
#[must_use]
pub const fn proof_len(height: u32) -> usize {
    4 + 32 + 32 * height as usize
}

/// The leaf of one epoch with the siblings that lead from it to its batch root.
#[derive(Clone, PartialEq, Eq)]
pub struct Proof {
    /// Position of the leaf in its batch.
    pub index: u32,
    /// The secret of that epoch, now shown.
    pub leaf: Node,
    /// Siblings from the leaf's level upwards; the length is the tree height.
    pub path: Vec<Node>,
}

impl core::fmt::Debug for Proof {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        write!(f, "Proof(index {}, height {})", self.index, self.path.len())
    }
}

impl Proof {
    /// The height of the tree this proof belongs to.
    #[must_use]
    pub fn height(&self) -> u32 {
        u32::try_from(self.path.len()).unwrap_or(u32::MAX)
    }

    /// The root this proof leads to. SHA-256 is computed once per level.
    #[must_use]
    pub fn root(&self) -> Node {
        let mut node = self.leaf;
        let mut pos = self.index;
        for (level, sibling) in (1..).zip(self.path.iter()) {
            let up = pos >> 1;
            node = if pos & 1 == 0 { parent(level, up, &node, sibling) } else { parent(level, up, sibling, &node) };
            pos = up;
        }
        node
    }

    /// Whether this proves leaf `index` of a tree of `height` under `root`.
    ///
    /// The index and height are checked separately from the path because the
    /// protocol always knows which epoch and which tree it expects; a valid proof
    /// of another epoch is not evidence.
    #[must_use]
    pub fn proves(&self, root: &Node, height: u32, index: u32) -> bool {
        self.height() == height && self.index == index && index >> height == 0 && self.root() == *root
    }

    /// The encoding: index, leaf, siblings.
    #[must_use]
    pub fn to_bytes(&self) -> Vec<u8> {
        let mut out = Vec::with_capacity(proof_len(self.height()));
        out.extend_from_slice(&self.index.to_be_bytes());
        out.extend_from_slice(&self.leaf);
        for node in &self.path {
            out.extend_from_slice(node);
        }
        out
    }

    /// Reads the encoding. `None` unless the length fits a height the protocol allows.
    #[must_use]
    pub fn from_bytes(bytes: &[u8]) -> Option<Self> {
        let siblings = bytes.len().checked_sub(36)?;
        let height = u32::try_from(siblings / 32).ok()?;
        if siblings % 32 != 0 || !(MIN_HEIGHT..=MAX_HEIGHT).contains(&height) {
            return None;
        }
        let (head, rest) = bytes.split_at(4);
        let (leaf, path_bytes) = rest.split_at(32);
        let path = path_bytes.chunks_exact(32).map(|c| c.try_into().unwrap_or([0; 32])).collect();
        Some(Self { index: u32::from_be_bytes(head.try_into().ok()?), leaf: leaf.try_into().ok()?, path })
    }
}
