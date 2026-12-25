//! The backup: the one secret a user keeps, and what comes out of it.
//!
//! A node holds the seed of its current rotation and nothing else. The backup
//! makes every rotation's seed and the recovery key, each by a hash in its own
//! domain, so a seed taken from a node gives neither the backup, nor another
//! rotation's seed, nor the recovery key. With the backup the user can move the
//! identity to a seed the thief does not have (a rotation) or end it for good (a
//! retirement); without it the node runs on as before and only those two are
//! out of reach (spec/stable.md 4.1).

use crate::bridge::Roots;
use crate::domain;
use crate::family::Family;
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

impl Backup {
    /// The backup a document of version 2 is made from: `H_SHA3("333.v2.backup.sealed",
    /// H_BLAKE2s("333.v2.backup.sealed", backup))`. Its seeds and recovery key
    /// come out of it by [`Self::seed`] and [`Self::recovery`] in SHA-2 as before.
    ///
    /// Why: under SHA-2 every public value (a key's `PK.seed`, an anchor) is a
    /// hash of the seed, and the seed a hash of the backup, so a break that
    /// inverts SHA-2 climbs from a public key to the backup. Sealed, it climbs to
    /// this value and stops: reaching the backup takes inverting SHA-3 and then
    /// BLAKE2s, so the bridges ([`Self::bridge_roots`], each made through the
    /// other family, `Family::guarded`) stay out of reach while either of the
    /// two holds.
    #[must_use]
    pub fn sealed(&self) -> Self {
        let inner = Family::Blake2s.hash_parts(domain::BACKUP_SEALED, &[&self.0]);
        Self(Family::Sha3.hash_parts(domain::BACKUP_SEALED, &[&inner]))
    }

    /// The roots of the node's bridges of a document of version 2
    /// ([`Roots::from_secret`]).
    #[must_use]
    pub fn bridge_roots(&self) -> Roots {
        Roots::from_secret(&self.0)
    }

    /// The roots of the recovery bridges a document of version 2 commits to
    /// ([`Roots::recovery`]): only the backup signs a recovery.
    #[must_use]
    pub fn recovery_roots(&self) -> Roots {
        Roots::recovery(&self.0)
    }

    /// The seed of key generation `k` (1 or more) a recovery moves an identity
    /// of version 2 to, in `suite`: `guarded_f("333.v2.recovery.seed", backup,
    /// k)` in the suite's family. Named by the generation, so the recovery to
    /// one generation is the same on every machine and in every epoch, and
    /// its bridges sign the same bytes however often it is made.
    #[must_use]
    pub fn recovery_seed(&self, k: u8, suite: crate::Suite) -> Seed {
        Seed::from_bytes(suite.family().guarded(domain::RECOVERY_SEED, &[&self.0, &[k]]))
    }

    /// The key that moves an identity of version 2 or 3 to a new name
    /// (spec/stable.md 12.9): generation 0 of the seed
    /// `guarded_SHA3("333.v2.rename.key", backup)` in suite 2, FROZEN. The
    /// recovery bridges sign it once, with leaf 0, and it signs every move
    /// after that: a leaf signs one message only, and a move's message (the
    /// new document) differs each time. In suite 2 whatever suite the identity
    /// runs on, so one leaf names it for good and a break of SHA-2 forges none.
    #[must_use]
    pub fn renamer(&self) -> SecretKey {
        let suite = crate::Suite::Two;
        SecretKey::derive_in(suite, &Seed::from_bytes(suite.family().guarded(domain::RENAME_KEY, &[&self.0])), 0)
    }

    /// The roots of the node's bridges after the recovery to generation `k`
    /// ([`Roots::of_generation`]).
    #[must_use]
    pub fn roots_after(&self, k: u8) -> Roots {
        Roots::of_generation(&self.0, k)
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

    #[test]
    fn the_sealed_backup_and_the_bridges_are_apart() {
        let b = Backup::from_bytes([9; 32]);
        let s = b.sealed();
        assert_ne!(s.as_bytes(), b.as_bytes());
        assert_ne!(s.seed(0).as_bytes(), b.seed(0).as_bytes());
        let roots = b.bridge_roots();
        assert_ne!(roots.0[0], roots.0[1]);
        assert_ne!(roots.0[0], *s.as_bytes());
        assert_ne!(s.bridge_roots().0[0], roots.0[0]);
    }
}
