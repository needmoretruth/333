//! The rotation record: what an identity's recovery key says after a leak.
//!
//! The identity document commits to a recovery key that no node holds (it comes
//! from the user's backup). A rotation record reveals that key and, signed by it,
//! moves the identity to a new signing key and a new presence chain; a retirement
//! (a rotation to nothing) ends the identity for good. Each record is checked
//! against the document it carries alone, so a node keeps only the newest one of
//! an identity (spec/stable.md 7.5).

use alloc::vec::Vec;
use n333_crypto::{Digest, PUBLIC_KEY_LEN, PublicKey};
use n333_wire::{Identity, Inception};
use serde::{Deserialize, Serialize};

/// Where a rotation moves an identity: its new signing key and the first
/// presence chain under it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Head {
    /// The new signing key (64 bytes): it signs the identity's address and batch
    /// records from now on, and tweaks its presence chains.
    pub key: Vec<u8>,
    /// The anchor (position 0) of the chain, under the new key, of the batch
    /// the rotation's epoch falls in. Later batches come in batch records signed
    /// by the new key.
    pub anchor: Digest,
}

/// A rotation or a retirement, signed by the recovery key under
/// `bound("333.v2.rec.rotate", genesis)`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Rotation {
    /// The rule number this record was made under: the version of the method,
    /// so a later standard can replace it.
    pub rule: u16,
    /// The identity document (146 or 210 bytes): the record checks on its own.
    pub inception: Vec<u8>,
    /// The epoch the rotation was made in. Leaves of earlier epochs are not
    /// taken under it, and of two rotations the later one wins.
    pub epoch: u64,
    /// The recovery key (64 bytes), which the document commits to.
    pub recovery: Vec<u8>,
    /// The new key and chain, or `None`: the identity is retired, for good.
    pub to: Option<Head>,
}

fn key_of(bytes: &[u8]) -> Option<PublicKey> {
    <[u8; PUBLIC_KEY_LEN]>::try_from(bytes).ok().map(PublicKey)
}

impl Head {
    /// The new signing key, if it is 64 bytes.
    #[must_use]
    pub fn public(&self) -> Option<PublicKey> {
        key_of(&self.key)
    }
}

impl Rotation {
    /// The identity document, if it reads.
    #[must_use]
    pub fn document(&self) -> Option<Inception> {
        Inception::from_bytes(&self.inception)
    }

    /// The identity the record is about.
    #[must_use]
    pub fn identity(&self) -> Option<Identity> {
        self.document().map(|d| d.identity())
    }

    /// The document and the key the record must be signed by, when it is well
    /// formed: made no earlier than the identity, a 64-byte new key if any, and
    /// a recovery key that hashes to the document's commitment. The signature
    /// is the caller's to check.
    #[must_use]
    pub fn signer(&self) -> Option<(Inception, PublicKey)> {
        let doc = self.document()?;
        let recovery = key_of(&self.recovery)?;
        let head_ok = self.to.as_ref().is_none_or(|h| h.public().is_some());
        (self.epoch >= doc.created && head_ok && recovery.commitment() == doc.next).then_some((doc, recovery))
    }
}

/// The rank of a checked record with item id `item` among the records of its
/// identity; the highest wins: a retirement over any rotation, then the later
/// epoch, then the greater item id. A total order, so every node ends at the
/// same record whatever order the records came in. The honest owner never makes
/// two different records of one epoch (they come out of the backup the same way
/// each time); only someone who holds the backup too can, and the owner's answer
/// to that is a retirement.
#[must_use]
pub fn rotation_rank(r: &Rotation, item: u64) -> (bool, u64, u64) {
    (r.to.is_none(), r.epoch, item)
}

#[cfg(test)]
mod tests {
    use super::*;
    use n333_crypto::{SecretKey, Seed};

    fn doc(next: Digest) -> Inception {
        let mut b = [7u8; n333_wire::INCEPTION_LEN];
        b[0] = 1;
        b[1..9].copy_from_slice(&100u64.to_be_bytes());
        b[9] = 10;
        let mut d = Inception::from_bytes(&b).unwrap();
        d.next = next;
        d
    }

    #[test]
    fn only_the_committed_recovery_key_signs() {
        let r = SecretKey::derive(&Seed::from_bytes([1; 32]), 0).public();
        let other = SecretKey::derive(&Seed::from_bytes([2; 32]), 0).public();
        let d = doc(r.commitment());
        let mut rot = Rotation { rule: 1, inception: d.to_bytes().to_vec(), epoch: 100, recovery: r.0.to_vec(), to: None };
        assert_eq!(rot.signer(), Some((d, r)));
        rot.epoch = 99;
        assert!(rot.signer().is_none(), "before the identity was made");
        rot.epoch = 100;
        rot.recovery = other.0.to_vec();
        assert!(rot.signer().is_none(), "a key the document does not commit to");
        rot.recovery = r.0.to_vec();
        rot.to = Some(Head { key: alloc::vec![1; 63], anchor: [0; 32] });
        assert!(rot.signer().is_none(), "a new key of the wrong length");
    }

    #[test]
    fn a_retirement_wins_then_the_later_epoch_then_the_item_id() {
        let head = Some(Head { key: alloc::vec![1; 64], anchor: [0; 32] });
        let at = |epoch, to: &Option<Head>| Rotation { rule: 1, inception: Vec::new(), epoch, recovery: Vec::new(), to: to.clone() };
        let (early, late, retire) = (at(5, &head), at(6, &head), at(5, &None));
        assert!(rotation_rank(&late, 1) > rotation_rank(&early, 9));
        assert!(rotation_rank(&retire, 1) > rotation_rank(&late, 9));
        assert!(rotation_rank(&early, 2) > rotation_rank(&early, 1));
    }
}
