//! An identity this process holds the seed of.

use alloc::vec::Vec;
use n333_crypto::bridge::Roots;
use n333_crypto::{Backup, Digest, Family, PublicKey, SecretKey, Seed, Suite, domain};
use n333_msg::{Head, Rotation};
use n333_presence::{Checkpoints, Tweak, Value, batch_seed_in, chain_seed_in, node_number};
use n333_wire::{Identity, Inception, Prefix};

/// A local identity: its seed and signing key in memory, everything else on disk.
/// After a rotation the seed and key are the rotation's, not the document's;
/// after a crossing (spec/stable.md 12) they are the crossing's, in its suite.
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

impl Local {
    /// Makes a new identity from the user's backup in epoch `epoch`, with
    /// presence batches of `height` (spec/stable.md 4.1 and 12): a document of
    /// version 2. Its SHA-2 half (the node's seed, the recovery key the document
    /// commits to, which no node holds) comes from the sealed backup, its
    /// bridges from the backup itself, so a break of SHA-2 reaches neither the
    /// backup nor the bridges.
    ///
    /// Makes presence chain 0 (tweaked with the key, so the key comes first) and
    /// varies the nonce until the identity's hash starts with `333` (about 4,096
    /// hashes). Returns the identity and the encoded checkpoints of chain 0 to
    /// store.
    #[must_use]
    pub fn create_from(backup: &Backup, epoch: u64, height: u8) -> Option<(Self, Vec<u8>)> {
        let sealed = backup.sealed();
        Self::make(sealed.seed(0), sealed.recovery().public().commitment(), epoch, height, 0, Some(backup.bridge_roots()))
    }

    /// [`Self::create_from`] as builds before 0.12 made identities: a document
    /// of version 1 whose SHA-2 half comes from the backup itself (the spec's
    /// vectors; such an identity gets its bridges in a bridge record).
    #[must_use]
    pub fn create_from_v1(backup: &Backup, epoch: u64, height: u8) -> Option<(Self, Vec<u8>)> {
        Self::make(backup.seed(0), backup.recovery().public().commitment(), epoch, height, 0, None)
    }

    /// Makes a new identity from a bare seed, without a backup (tests, labs and
    /// machines that make identities on their own): a document of version 2
    /// whose bridges come from the seed ([`Roots::from_secret`]), so the seed
    /// alone reopens everything. Its document commits to generation 1 of the
    /// seed itself, so whoever holds the seed can retire it or rotate it:
    /// nothing protects it from a leak of its seed.
    #[must_use]
    pub fn create(seed: Seed, epoch: u64, height: u8) -> Option<(Self, Vec<u8>)> {
        let next = SecretKey::derive(&seed, 1).public().commitment();
        let roots = Roots::from_secret(seed.as_bytes());
        Self::make(seed, next, epoch, height, 0, Some(roots))
    }

    /// [`Self::create`] as builds before 0.12 made identities: a document of
    /// version 1, without bridges (the spec's vectors, and the tests of an
    /// identity that gets its bridges in a bridge record).
    #[must_use]
    pub fn create_v1(seed: Seed, epoch: u64, height: u8) -> Option<(Self, Vec<u8>)> {
        let next = SecretKey::derive(&seed, 1).public().commitment();
        Self::make(seed, next, epoch, height, 0, None)
    }

    /// Makes node number `node` (1 or more) of the identity that signs with
    /// `seed` now and whose document commits to `next` (spec/stable.md 4.2): a
    /// document of its own, with the identity's key and commitment and a chain of
    /// its own, its number in the upper half of the nonce, and bridges of its own
    /// from `roots` (the caller's fresh secret; `None` makes a document of
    /// version 1). Every node is a believer of its own; the shared key says they
    /// are one identity's, and the shared commitment lets the identity's backup
    /// rotate or retire them all.
    #[must_use]
    pub fn create_node(seed: Seed, next: Digest, epoch: u64, height: u8, node: u32, roots: Option<Roots>) -> Option<(Self, Vec<u8>)> {
        (node > 0).then(|| Self::make(seed, next, epoch, height, node, roots)).flatten()
    }

    fn make(seed: Seed, next: Digest, epoch: u64, height: u8, node: u32, roots: Option<Roots>) -> Option<(Self, Vec<u8>)> {
        let key = SecretKey::derive(&seed, 0);
        let public = key.public();
        let from = u64::from(node) << 32;
        let one = Suite::One;
        let (anchor, marks) = Checkpoints::build(&batch_seed_in(one, &chain_seed_in(one, &seed, from), 0), &Tweak::new(&public, 0), u32::from(height))?;
        let bridges = roots.as_ref().map(Roots::commitments);
        let mut inception = Inception { created: epoch, height, key: public, anchor, next, bridges, nonce: 0 };
        // The search stays within the node's number: a prefix turns up in about
        // 4,096 tries, far below 2^32.
        inception.nonce = inception.search(from, 1, u64::from(u32::MAX), |id| id.prefix() == Prefix::Faithful)?;
        Some((Self { id: inception.identity(), inception, seed, key, public, suite: one, roots }, marks.to_bytes()))
    }

    /// The node number of this document (0 for an identity's first node).
    #[must_use]
    pub const fn node(&self) -> u32 {
        node_number(self.inception.nonce)
    }

    /// The identity of `inception` moved to `seed` by a rotation made in
    /// `epoch`: the local half, the anchor of its chain of that epoch's batch
    /// (for the rotation record) and that chain's checkpoints to store.
    #[must_use]
    pub fn turned(seed: Seed, inception: Inception, epoch: u64) -> Option<(Self, Digest, Vec<u8>)> {
        let key = SecretKey::derive(&seed, 0);
        let public = key.public();
        let one = Suite::One;
        let batch = inception.leaf_at(epoch)?.batch;
        let chain = chain_seed_in(one, &seed, inception.nonce);
        let (anchor, marks) = Checkpoints::build(&batch_seed_in(one, &chain, batch), &Tweak::new(&public, batch), u32::from(inception.height))?;
        Some((Self { id: inception.identity(), inception, seed, key, public, suite: one, roots: None }, anchor, marks.to_bytes()))
    }

    /// This identity moved to `suite` by its bridge of `family`, without its
    /// chain (spec/stable.md 12): the seed `H_f("333.v2.cross.seed", root,
    /// suite)`, its key in the suite, and the next bridges. What a node holds
    /// again after a restart; `None` without the root of `family`.
    #[must_use]
    pub fn crossed(&self, family: Family, suite: Suite) -> Option<Self> {
        let roots = self.roots.as_ref()?;
        let seed = Seed::from_bytes(family.hash_parts(domain::CROSS_SEED, &[roots.of(family)?, &suite.number().to_be_bytes()]));
        let key = SecretKey::derive_in(suite, &seed, 0);
        let public = key.public();
        Some(Self { id: self.id, inception: self.inception, seed, key, public, suite, roots: roots.next(family) })
    }

    /// [`Self::crossed`] with the chain of the batch `epoch` falls in: the new
    /// local half, that chain's anchor (for the crossing record) and its
    /// checkpoints to store.
    #[must_use]
    pub fn cross(&self, family: Family, suite: Suite, epoch: u64) -> Option<(Self, Digest, Vec<u8>)> {
        let next = self.crossed(family, suite)?;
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
    pub fn open(seed: Seed, inception: Inception) -> Option<Self> {
        let key = SecretKey::derive(&seed, 0);
        let roots = Self::roots_of_seed(&seed, &inception);
        Some(Self { roots, ..Self::with_key(seed, inception, key)? })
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

    /// Opens an identity from the seed its newest rotation moved it to, its
    /// document and that rotation; `None` if the rotation is of another identity
    /// or moves it to another key (a retirement moves it to none).
    #[must_use]
    pub fn open_turned(seed: Seed, inception: Inception, rotation: &Rotation) -> Option<Self> {
        let key = SecretKey::derive(&seed, 0);
        let public = key.public();
        let ours = rotation.identity() == Some(inception.identity()) && rotation.to.as_ref().and_then(Head::public) == Some(public);
        ours.then(|| Self { id: inception.identity(), inception, seed, key, public, suite: Suite::One, roots: None })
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
