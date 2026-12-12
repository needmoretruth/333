//! Restoring an identity from its backup alone (spec/stable.md 4.3): which
//! documents the network holds that the backup committed to, so a node whose
//! folder was lost runs its name again.
//!
//! Every document of an identity, from its first node to the names its
//! crossings made, carries a commitment only the backup makes: the
//! commitments to its recovery bridges (documents of version 2 and 3), or to
//! its recovery key (version 1). A node that holds no identity yet watches the
//! network like any newcomer and picks out the documents that carry one of
//! them; nothing else about the identity (its name, when it was made, how many
//! nodes it has, which generation its key is at) has to be remembered.

use crate::engine::Engine;
use crate::journal::Journal;
use crate::platform::Platform;
use alloc::string::String;
use alloc::vec::Vec;
use n333_crypto::{Backup, Digest};
use n333_wire::{Identity, Inception, hex};

/// What a backup's documents commit to: public values (every document of the
/// identity carries one), so asking a node for them tells it nothing secret.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Sought {
    /// The commitments to the backup's recovery bridges: the documents an
    /// identity made from 0.12 on (spec/stable.md 12.5).
    pub bridges: [Digest; 2],
    /// The commitments to the recovery bridges of the backup's first seed:
    /// the further nodes, and the moved documents, of an identity whose first
    /// document is of version 1 (its seed stands for the backup there,
    /// spec/stable.md 12.4).
    pub seed_bridges: [Digest; 2],
    /// The commitment to the backup's recovery key: a first document of
    /// version 1 (spec/stable.md 4.1).
    pub key: Digest,
}

/// Which secret of the backup moves a document the backup committed to.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Owner {
    /// The backup's own recovery bridges sign its recovery.
    Backup,
    /// The recovery bridges of the backup's first seed sign it.
    FirstSeed,
    /// A document of version 1: nothing moves it but its own seed's key; it
    /// runs again on the backup's first seed.
    VersionOne,
}

impl Sought {
    /// What `backup`'s documents commit to.
    #[must_use]
    pub fn of(backup: &Backup) -> Self {
        let first = Backup::from_bytes(*backup.seed(0).as_bytes());
        Self {
            bridges: backup.recovery_roots().commitments(),
            seed_bridges: first.recovery_roots().commitments(),
            key: backup.recovery().public().commitment(),
        }
    }

    /// Whether `inc` is a document of the backup's identity, and which of its
    /// secrets moves it.
    #[must_use]
    pub fn owner(&self, inc: &Inception) -> Option<Owner> {
        match inc.recovery {
            Some(r) if r == self.bridges => Some(Owner::Backup),
            Some(r) if r == self.seed_bridges => Some(Owner::FirstSeed),
            Some(_) => None,
            None => (inc.next == self.key).then_some(Owner::VersionOne),
        }
    }

    /// The text the local API's `seek` request carries: five hex digests.
    #[must_use]
    pub fn to_text(&self) -> String {
        let all = [self.bridges[0], self.bridges[1], self.seed_bridges[0], self.seed_bridges[1], self.key];
        all.iter().map(|d| hex::encode(d)).collect::<Vec<_>>().join(" ")
    }

    /// Reads [`Self::to_text`].
    #[must_use]
    pub fn parse(text: &str) -> Option<Self> {
        let digests: Vec<Digest> =
            text.split_whitespace().map(|w| hex::decode(w).and_then(|b| <Digest>::try_from(b.as_slice()).ok())).collect::<Option<_>>()?;
        let [a, b, c, d, key] = <[Digest; 5]>::try_from(digests).ok()?;
        Some(Self { bridges: [a, b], seed_bridges: [c, d], key })
    }
}

impl<J: Journal, P: Platform> Engine<J, P> {
    /// The newest document of each node of the identity `sought` names that
    /// this node watches, with the generation its key is at: a name a
    /// crossing left behind is left out once the name it crossed to is here.
    #[must_use]
    pub fn sought(&self, sought: &Sought) -> Vec<(Inception, u8)> {
        let docs: Vec<Inception> = self.watch.iter().filter_map(|e| self.inception_of(&e.id)).filter(|d| sought.owner(d).is_some()).collect();
        let crossed: Vec<Identity> = docs.iter().filter_map(Inception::ancestor).collect();
        docs.into_iter().filter(|d| !crossed.contains(&d.identity())).map(|d| (d, self.generation(&d.identity()))).collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_sought_values_read_back_and_tell_the_backups_documents_apart() {
        let b = Backup::from_bytes([4; 32]);
        let s = Sought::of(&b);
        assert_eq!(Sought::parse(&s.to_text()), Some(s));
        assert_eq!(Sought::parse("00 11"), None);
        let (made, _) = crate::Local::create_from(&b, 3, 4, n333_crypto::Suite::One).unwrap();
        assert_eq!(s.owner(&made.inception), Some(Owner::Backup));
        let first = b.seed(0);
        let (v1, _) = crate::Local::create_v1(first.clone(), 3, 4).unwrap();
        // A first document of version 1 committed to generation 1 of its seed
        // when made without a backup; one made with a backup commits to the
        // backup's recovery key.
        assert_eq!(s.owner(&v1.inception), None);
        let with_backup = Inception { next: b.recovery().public().commitment(), ..v1.inception };
        assert_eq!(s.owner(&with_backup), Some(Owner::VersionOne));
        let (node, _) =
            crate::Local::create_node(first, s.seed_bridges, 3, 4, 9, n333_crypto::bridge::Roots::from_random([1; 32], [2; 32]), n333_crypto::Suite::One)
                .unwrap();
        assert_eq!(s.owner(&node.inception), Some(Owner::FirstSeed));
        let (other, _) = crate::Local::create_from(&Backup::from_bytes([5; 32]), 3, 4, n333_crypto::Suite::One).unwrap();
        assert_eq!(s.owner(&other.inception), None);
    }
}
