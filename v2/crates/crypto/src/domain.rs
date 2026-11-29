//! Every domain-separation string of the protocol, in one place.
//!
//! FROZEN. These strings are inside every hash and every signature of 333 v2.
//! Changing one changes every identity, every presence proof and every record ever
//! made, so they can never change after release. A hash input starts with the
//! domain's length (one byte) and then the domain, so no domain can be mistaken for
//! the start of another.
//!
//! Why each exists is said beside it; the shape is always `333.v2.<what>`.

/// A presence-tree leaf: the secret of one identity for one epoch.
pub const LEAF: &[u8] = b"333.v2.leaf";
/// An inner node of a presence tree. Its level and position are hashed with it, so
/// a node cannot be moved to another place in the tree.
pub const NODE: &[u8] = b"333.v2.node";
/// An identity: the hash of its identity document.
pub const IDENTITY: &[u8] = b"333.v2.ident";
/// The commitment to the next key bundle (pre-rotation): the hash of the public
/// keys the identity will rotate to.
pub const NEXT_KEYS: &[u8] = b"333.v2.next";
/// Deriving the SLH-DSA key of one key generation from the identity seed.
pub const KEY_SLH: &[u8] = b"333.v2.key.slh";
/// The point of a candidate on the draw ring.
pub const DRAW_POINT: &[u8] = b"333.v2.draw.pt";
/// The aim of a prover on the draw ring.
pub const DRAW_AIM: &[u8] = b"333.v2.draw.am";
/// The short id of an element in set reconciliation.
pub const ITEM: &[u8] = b"333.v2.item";
/// The checksum and the index sequence of an element in set reconciliation.
pub const RIBLT: &[u8] = b"333.v2.riblt";
/// The message representative every signature is made over.
pub const SIGNATURE: &[u8] = b"333.v2.sig";
/// A signed enrollment record: a member brings a newcomer in.
pub const REC_ENROLL: &[u8] = b"333.v2.rec.enroll";
/// A signed witness record: one verifier, one epoch, one signature over the root of
/// every prover it saw, so a signature is shared by all the provers it covers.
pub const REC_WITNESS: &[u8] = b"333.v2.rec.witness";
/// A leaf of a witness tree: one prover and the presence leaf it showed.
pub const SEEN: &[u8] = b"333.v2.seen";
/// An inner node of a witness tree.
pub const SEEN_NODE: &[u8] = b"333.v2.seen.node";
/// A signed batch record: the root of an identity's next presence tree, so an
/// identity proves presence forever, one batch after another.
pub const REC_BATCH: &[u8] = b"333.v2.rec.batch";
/// The seed of one presence-tree batch, derived from the identity seed.
pub const BATCH_SEED: &[u8] = b"333.v2.batch";
/// A signed address record: where an identity can be reached.
pub const REC_ADDR: &[u8] = b"333.v2.rec.addr";
/// The hash of the one file, `333.txt`.
pub const FILE: &[u8] = b"333.v2.file";
