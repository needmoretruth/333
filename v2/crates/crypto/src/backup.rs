//! The backup: the one secret a user keeps, and what comes out of it.
//!
//! A node holds the seed of its current rotation and nothing else. The backup
//! makes every rotation's seed and the recovery key, each by a hash in its own
//! domain, so a seed taken from a node gives neither the backup, nor another
//! rotation's seed, nor the recovery key. With the backup the user can move the
//! identity to a seed the thief does not have (a rotation) or end it for good (a
//! retirement); without it the node runs on as before and only those two are
//! out of reach (spec/stable.md 4.1).

use crate::domain;
use crate::hash::hash_parts;
use crate::keys::{SecretKey, Seed};
use zeroize::{Zeroize, ZeroizeOnDrop};

/// The 32 secret bytes a user writes down when the identity is made, wiped from
/// memory when dropped.
#[derive(Clone, Zeroize, ZeroizeOnDrop)]
pub struct Backup([u8; 32]);

impl Backup {
    /// Wraps bytes from the operating system's randomness (or read back from the
    /// user's copy).
    #[must_use]
    pub const fn from_bytes(bytes: [u8; 32]) -> Self {
        Self(bytes)
    }

    /// The raw bytes, for the text the user writes down.
    #[must_use]
    pub const fn as_bytes(&self) -> &[u8; 32] {
        &self.0
    }

    /// The node's seed of the rotation made in `epoch` (0: the seed the identity
    /// was made with). Named by the epoch, so a rotation made again in the same
    /// epoch, on any machine, is the same rotation, and one made later is newer.
    ///
    /// FROZEN for document version 1 (every identity made under it depends on
    /// it; a later version may change it): `H("333.v2.backup.seed", backup,
    /// epoch as 8 bytes BE)`.
    #[must_use]
    pub fn seed(&self, epoch: u64) -> Seed {
        Seed::from_bytes(hash_parts(domain::BACKUP_SEED, &[&self.0, &epoch.to_be_bytes()]))
    }

    /// The recovery key: generation 0 of the seed `H("333.v2.backup.recover",
    /// backup)`, FROZEN for document version 1 as [`Self::seed`] is. One key for
    /// the identity's whole life: each rotation is checked against the document
    /// alone, so a node keeps only the newest record of an identity.
    #[must_use]
    pub fn recovery(&self) -> SecretKey {
        SecretKey::derive(&Seed::from_bytes(hash_parts(domain::BACKUP_RECOVER, &[&self.0])), 0)
    }
}

impl core::fmt::Debug for Backup {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        f.write_str("Backup(..)")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn seeds_and_recovery_key_are_apart() {
        let b = Backup::from_bytes([9; 32]);
        assert_ne!(b.seed(0).as_bytes(), b.seed(1).as_bytes());
        assert_ne!(b.seed(0).as_bytes(), b.as_bytes());
        let r = b.recovery().public();
        assert_ne!(r, SecretKey::derive(&b.seed(0), 0).public());
        assert_ne!(r, SecretKey::derive(&b.seed(0), 1).public());
        assert_eq!(r, Backup::from_bytes([9; 32]).recovery().public());
    }
}
