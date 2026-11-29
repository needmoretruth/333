//! An identity this process holds the seed of.

use alloc::vec::Vec;
use n333_crypto::{SecretKey, Seed};
use n333_presence::{Proof, UpperTree, batch_seed, prove};
use n333_wire::{Identity, Inception, Prefix};

/// A local identity: its seed and signing key in memory, everything else on disk.
///
/// The upper part of each presence batch (65 KB at the default height) is not
/// kept: it is read from storage for the moment a proof is made.
pub struct Local {
    /// The identity.
    pub id: Identity,
    /// Its identity document.
    pub inception: Inception,
    seed: Seed,
    key: SecretKey,
}

impl core::fmt::Debug for Local {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        write!(f, "Local({:?})", self.id)
    }
}

impl Local {
    /// Makes a new identity from a fresh seed in epoch `epoch`, with presence
    /// batches of `height`.
    ///
    /// Builds presence batch 0, derives the keys of generations 0 and 1, and varies
    /// the nonce until the identity's hash starts with `333` (about 4,096 hashes).
    /// Returns the identity and the encoded upper tree of batch 0 to store.
    #[must_use]
    pub fn create(seed: Seed, epoch: u64, height: u8) -> Option<(Self, Vec<u8>)> {
        let upper = UpperTree::build(&batch_seed(&seed, 0), u32::from(height))?;
        let key = SecretKey::derive(&seed, 0);
        let next = SecretKey::derive(&seed, 1).public().commitment();
        let mut inception = Inception { created: epoch, height, key: key.public(), root: upper.root(), next, nonce: 0 };
        inception.nonce = inception.search(0, 1, u64::MAX, |id| id.prefix() == Prefix::Faithful)?;
        Some((Self { id: inception.identity(), inception, seed, key }, upper.to_bytes()))
    }

    /// Builds the upper tree of a later batch (slow at large heights; it is done
    /// long before the batch begins).
    #[must_use]
    pub fn build_batch(&self, batch: u32) -> Option<UpperTree> {
        UpperTree::build(&batch_seed(&self.seed, batch), u32::from(self.inception.height))
    }

    /// Opens an identity from its seed and document; `None` if the seed's key is not
    /// the document's key.
    #[must_use]
    pub fn open(seed: Seed, inception: Inception) -> Option<Self> {
        let key = SecretKey::derive(&seed, 0);
        (key.public() == inception.key).then(|| Self { id: inception.identity(), inception, seed, key })
    }

    /// The presence proof of `epoch`, given the stored upper tree of its batch.
    #[must_use]
    pub fn prove(&self, epoch: u64, upper: &[u8]) -> Option<Proof> {
        let at = self.inception.leaf_at(epoch)?;
        let tree = UpperTree::from_bytes(upper)?;
        prove(&batch_seed(&self.seed, at.batch), at.index, &tree)
    }

    /// The signing key of generation 0.
    #[must_use]
    pub const fn key(&self) -> &SecretKey {
        &self.key
    }

    /// The seed, for writing the backup.
    #[must_use]
    pub const fn seed(&self) -> &Seed {
        &self.seed
    }

    /// The storage key of one batch's upper tree.
    #[must_use]
    pub fn upper_key(id: &Identity, batch: u32) -> alloc::string::String {
        alloc::format!("upper-{id}-{batch}")
    }
}
