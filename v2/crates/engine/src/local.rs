//! An identity this process holds the seed of.

use alloc::vec::Vec;
use n333_crypto::{SecretKey, Seed};
use n333_presence::{Checkpoints, Tweak, Value, batch_seed};
use n333_wire::{Identity, Inception, Prefix};

/// A local identity: its seed and signing key in memory, everything else on disk.
///
/// The checkpoints of each presence chain (8 KB at the default height) are not
/// kept: they are read from storage for the moment a value is revealed.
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
    /// Derives the keys of generations 0 and 1, makes presence chain 0 (tweaked
    /// with the key, so the key comes first), and varies the nonce until the
    /// identity's hash starts with `333` (about 4,096 hashes). Returns the identity
    /// and the encoded checkpoints of chain 0 to store.
    #[must_use]
    pub fn create(seed: Seed, epoch: u64, height: u8) -> Option<(Self, Vec<u8>)> {
        let key = SecretKey::derive(&seed, 0);
        let public = key.public();
        let (anchor, marks) = Checkpoints::build(&batch_seed(&seed, 0), &Tweak::new(&public, 0), u32::from(height))?;
        let next = SecretKey::derive(&seed, 1).public().commitment();
        let mut inception = Inception { created: epoch, height, key: public, anchor, next, nonce: 0 };
        inception.nonce = inception.search(0, 1, u64::MAX, |id| id.prefix() == Prefix::Faithful)?;
        Some((Self { id: inception.identity(), inception, seed, key }, marks.to_bytes()))
    }

    /// Makes the chain of a later batch: its anchor, for the batch record, and its
    /// checkpoints (a second or so at the default height on a PC; it is done long
    /// before the batch begins).
    #[must_use]
    pub fn build_batch(&self, batch: u32) -> Option<(Value, Checkpoints)> {
        Checkpoints::build(&batch_seed(&self.seed, batch), &self.inception.tweak(batch), u32::from(self.inception.height))
    }

    /// Opens an identity from its seed and document; `None` if the seed's key is not
    /// the document's key.
    #[must_use]
    pub fn open(seed: Seed, inception: Inception) -> Option<Self> {
        let key = SecretKey::derive(&seed, 0);
        (key.public() == inception.key).then(|| Self { id: inception.identity(), inception, seed, key })
    }

    /// Opens an identity from its seed, its document and its signing key already
    /// derived (`SecretKey::to_bytes` on the computer that made it): a board cannot
    /// afford [`Self::open`]'s derivation. `None` if the key is not the document's.
    #[must_use]
    pub fn with_key(seed: Seed, inception: Inception, key: SecretKey) -> Option<Self> {
        (key.public() == inception.key).then(|| Self { id: inception.identity(), inception, seed, key })
    }

    /// The chain value `epoch` reveals, given the stored checkpoints of its batch.
    #[must_use]
    pub fn value(&self, epoch: u64, stored: &[u8]) -> Option<Value> {
        let at = self.inception.leaf_at(epoch)?;
        let marks = Checkpoints::from_bytes(stored).filter(|m| m.height() == u32::from(self.inception.height))?;
        marks.value(&self.inception.tweak(at.batch), at.index)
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

    /// The storage key of one batch's checkpoints.
    #[must_use]
    pub fn chain_key(id: &Identity, batch: u32) -> alloc::string::String {
        alloc::format!("chain-{id}-{batch}")
    }
}
