//! An identity this process holds the seed of.

use alloc::vec::Vec;
use n333_crypto::bridge::Roots;
use n333_crypto::{Backup, Digest, PublicKey, SecretKey, Seed, Suite};
use n333_presence::{Checkpoints, Tweak, Value, batch_seed_in, chain_seed_in, node_number};
use n333_wire::{Identity, Inception, Prefix};

/// A local identity: its seed and signing key in memory, everything else on disk.
/// After a recovery or a crossing (spec/stable.md 12) the seed and key are the
/// record's, in its suite, not the document's.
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
    /// The public half of `key`, which tweaks the presence chains.
    public: PublicKey,
    /// The suite the key signs in and the chains hash in.
    suite: Suite,
    /// The roots of the identity's bridges, when this process holds them.
    roots: Option<Roots>,
}

impl core::fmt::Debug for Local {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        write!(f, "Local({:?})", self.id)
    }
}

/// What a new document commits to besides its first key and chain.
#[derive(Clone, Copy, Debug)]
pub enum Pledge {
    /// Version 1: the commitment to a recovery key (the pinned genesis, and
    /// the vectors of the spec).
    V1(Digest),
    /// Version 2: the commitments to the recovery bridges.
    V2([Digest; 2]),
}

impl Local {
    /// Makes a new identity from the user's backup in epoch `epoch`, with
    /// presence batches of `height` (spec/stable.md 4.1 and 12): a document of
    /// version 2. The node's seed comes from the sealed backup, its bridges and
    /// its recovery bridges from the backup through every bridge family, so a
    /// break of one family reaches neither the backup nor the bridges.
    ///
    /// Makes presence chain 0 (tweaked with the key, so the key comes first) and
    /// varies the nonce until the identity's name starts with `333` (about 4,096
    /// tries). Returns the identity and the encoded checkpoints of chain 0 to
    /// store.
    #[must_use]
    /// The identity signs and runs its chains in `suite`: the suite the
    /// network runs on in `epoch` ([`crate::Switch::suite_at`]).
    pub fn create_from(backup: &Backup, epoch: u64, height: u8, suite: Suite) -> Option<(Self, Vec<u8>)> {
        let recovery = backup.recovery_roots().commitments();
        Self::make(backup.sealed().seed(0), Pledge::V2(recovery), epoch, height, 0, backup.bridge_roots(), suite)
    }

    /// Makes a new identity from a bare seed, without a backup (tests, labs and
    /// machines that make identities on their own): a document of version 2
    /// whose bridges and recovery bridges come from the seed taken as a backup,
    /// so the seed alone reopens, moves and retires everything: nothing
    /// protects it from a leak of its seed.
    #[must_use]
    pub fn create(seed: Seed, epoch: u64, height: u8) -> Option<(Self, Vec<u8>)> {
        Self::create_in(seed, epoch, height, Suite::One)
    }

    /// [`Self::create`] in `suite`: the suite the network runs on in `epoch`.
    #[must_use]
    pub fn create_in(seed: Seed, epoch: u64, height: u8, suite: Suite) -> Option<(Self, Vec<u8>)> {
        let own = Backup::from_bytes(*seed.as_bytes());
        Self::make(seed, Pledge::V2(own.recovery_roots().commitments()), epoch, height, 0, own.bridge_roots(), suite)
    }

    /// [`Self::create`] as builds before 0.12 made identities: a document of
    /// version 1 committing to generation 1 of the seed, without bridges in it
    /// (the genesis of a network pins its commitments, [`crate::Pin`]). The
    /// bridges and recovery bridges come from the seed as in [`Self::create`].
    #[must_use]
    pub fn create_v1(seed: Seed, epoch: u64, height: u8) -> Option<(Self, Vec<u8>)> {
        let next = SecretKey::derive(&seed, 1).public().commitment();
        let roots = Roots::from_secret(seed.as_bytes());
        Self::make(seed, Pledge::V1(next), epoch, height, 0, roots, Suite::One)
    }

    /// Makes node number `node` (1 or more) of the identity that signs with
    /// `seed` now and whose backup's recovery bridges `recovery` commits to
    /// (spec/stable.md 4.2): a document of its own, with the identity's key and
    /// commitments and a chain of its own, its number in the upper half of the
    /// nonce, and bridges of its own from `roots` (the caller's fresh secret).
    /// Every node is a believer of its own; the shared key says they are one
    /// identity's, and the shared commitments let the identity's backup move or
    /// retire them all.
    #[must_use]
    /// `suite` is the suite the identity signs in now: `seed` is its seed in
    /// that suite.
    pub fn create_node(seed: Seed, recovery: [Digest; 2], epoch: u64, height: u8, node: u32, roots: Roots, suite: Suite) -> Option<(Self, Vec<u8>)> {
        (node > 0).then(|| Self::make(seed, Pledge::V2(recovery), epoch, height, node, roots, suite)).flatten()
    }

    fn make(seed: Seed, pledge: Pledge, epoch: u64, height: u8, node: u32, roots: Roots, suite: Suite) -> Option<(Self, Vec<u8>)> {
        let key = SecretKey::derive_in(suite, &seed, 0);
        let public = key.public();
        let from = u64::from(node) << 32;
        let tweak = Tweak::in_suite(suite, &public, 0);
        let (anchor, marks) = Checkpoints::build(&batch_seed_in(suite, &chain_seed_in(suite, &seed, from), 0), &tweak, u32::from(height))?;
        let (next, recovery, bridges) = match pledge {
            Pledge::V1(next) => (next, None, None),
            Pledge::V2(r) => ([0; 32], Some(r), Some(roots.commitments())),
        };
        let mut inception = Inception { created: epoch, height, key: public, anchor, next, recovery, bridges, nonce: 0 };
        // The search stays within the node's number: a prefix turns up in about
        // 4,096 tries, far below 2^32.
        inception.nonce = inception.search(from, 1, u64::from(u32::MAX), |id| id.prefix() == Prefix::Faithful)?;
        Some((Self { id: inception.identity(), inception, seed, key, public, suite, roots: Some(roots) }, marks.to_bytes()))
    }

    /// The node number of this document (0 for an identity's first node).
    #[must_use]
    pub const fn node(&self) -> u32 {
        node_number(self.inception.nonce)
    }

    /// The identity of `inception` moved by a recovery made in `epoch` to
    /// `seed` in `suite`, holding the bridges of `roots`: the local half, the
    /// anchor of its chain of that epoch's batch (for the record) and that
    /// chain's checkpoints to store.
    #[must_use]
    pub fn recovered(seed: Seed, roots: Roots, inception: Inception, suite: Suite, epoch: u64) -> Option<(Self, Digest, Vec<u8>)> {
        let local = Self::open_in(seed, inception, suite, Some(roots));
        let batch = inception.leaf_at(epoch)?.batch;
        let (anchor, marks) = local.build_batch(batch)?;
        Some((local, anchor, marks.to_bytes()))
    }

    /// This identity moved to `suite` by its bridges, without its chain
    /// (spec/stable.md 12): the seed `Roots::cross_seed`, its key in the suite,
    /// and the next bridges. What a node holds again after a restart; `None`
    /// without the roots.
    #[must_use]
    pub fn crossed(&self, suite: Suite) -> Option<Self> {
        let roots = self.roots.as_ref()?;
        Some(Self::open_in(Seed::from_bytes(roots.cross_seed(suite)), self.inception, suite, Some(roots.next())))
    }

    /// [`Self::crossed`] with the chain of the batch `epoch` falls in: the new
    /// local half, that chain's anchor (for the crossing record) and its
    /// checkpoints to store.
    #[must_use]
    pub fn cross(&self, suite: Suite, epoch: u64) -> Option<(Self, Digest, Vec<u8>)> {
        let next = self.crossed(suite)?;
        let batch = next.inception.leaf_at(epoch)?.batch;
        let (anchor, marks) = next.build_batch(batch)?;
        Some((next, anchor, marks.to_bytes()))
    }

    /// Makes the chain of a later batch: its anchor, for the batch record, and its
    /// checkpoints (a second or so at the default height on a PC; it is done long
    /// before the batch begins).
    #[must_use]
    pub fn build_batch(&self, batch: u32) -> Option<(Value, Checkpoints)> {
        let chain = chain_seed_in(self.suite, &self.seed, self.inception.nonce);
        Checkpoints::build(&batch_seed_in(self.suite, &chain, batch), &Tweak::in_suite(self.suite, &self.public, batch), u32::from(self.inception.height))
    }

    /// Opens an identity from its seed and document; `None` if the seed's key is not
    /// the document's key. The bridges of a document [`Self::create`] made
    /// come back from the seed; any others are the caller's ([`Self::with_roots`]).
    #[must_use]
    /// A document made after a switch holds a key of the new suite: the
    /// suite whose key of the seed is the document's is the one it opens in.
    pub fn open(seed: Seed, inception: Inception) -> Option<Self> {
        let roots = Self::roots_of_seed(&seed, &inception);
        [Suite::One, Suite::Two].into_iter().find_map(|suite| {
            let key = SecretKey::derive_in(suite, &seed, 0);
            let public = key.public();
            (public == inception.key).then(|| Self { id: inception.identity(), inception, seed: seed.clone(), key, public, suite, roots: roots.clone() })
        })
    }

    /// This identity holding the roots of its bridges (kept beside its seed by
    /// the program that made them).
    #[must_use]
    pub fn with_roots(mut self, roots: Roots) -> Self {
        self.roots = Some(roots);
        self
    }

    /// The roots of a document's bridges when they come from `seed`
    /// ([`Self::create`]).
    fn roots_of_seed(seed: &Seed, inception: &Inception) -> Option<Roots> {
        let roots = Roots::from_secret(seed.as_bytes());
        (inception.bridges? == roots.commitments()).then_some(roots)
    }

    /// Opens an identity a recovery or crossing moved to `seed` in `suite`,
    /// holding `roots` (unchecked: the engine takes it only when its key is the
    /// identity's key now).
    #[must_use]
    pub fn open_in(seed: Seed, inception: Inception, suite: Suite, roots: Option<Roots>) -> Self {
        let key = SecretKey::derive_in(suite, &seed, 0);
        let public = key.public();
        Self { id: inception.identity(), inception, seed, key, public, suite, roots }
    }

    /// Opens an identity its owner retired: kept so that its node passes the
    /// retirement on; it signs and reveals nothing any more.
    #[must_use]
    pub fn open_retired(seed: Seed, inception: Inception) -> Self {
        let key = SecretKey::derive(&seed, 0);
        let public = key.public();
        Self { id: inception.identity(), inception, seed, key, public, suite: Suite::One, roots: None }
    }

    /// Opens an identity from its seed, its document and its signing key already
    /// derived (`SecretKey::to_bytes` on the computer that made it): a board cannot
    /// afford [`Self::open`]'s derivation. It holds no bridges either (making
    /// their keys takes seconds there): a board's crossing is made on the
    /// computer. `None` if the key is not the document's.
    #[must_use]
    pub fn with_key(seed: Seed, inception: Inception, key: SecretKey) -> Option<Self> {
        let public = key.public();
        if public != inception.key {
            return None;
        }
        Some(Self { id: inception.identity(), inception, seed, key, public, suite: Suite::One, roots: None })
    }

    /// The chain value `epoch` reveals, given the stored checkpoints of its batch.
    #[must_use]
    pub fn value(&self, epoch: u64, stored: &[u8]) -> Option<Value> {
        let at = self.inception.leaf_at(epoch)?;
        let marks = Checkpoints::from_bytes(stored).filter(|m| m.height() == u32::from(self.inception.height))?;
        marks.value(&Tweak::in_suite(self.suite, &self.public, at.batch), at.index)
    }

    /// The suite this identity signs in and hashes its chains in now.
    #[must_use]
    pub const fn suite(&self) -> Suite {
        self.suite
    }

    /// The roots of its bridges, when this process holds them.
    #[must_use]
    pub const fn roots(&self) -> Option<&Roots> {
        self.roots.as_ref()
    }

    /// The public key this identity signs with now (the document's, or its
    /// newest rotation's or crossing's).
    #[must_use]
    pub const fn public(&self) -> &PublicKey {
        &self.public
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
