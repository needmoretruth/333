//! An identity this process holds the seed of.

use alloc::vec::Vec;
use core::cell::OnceCell;
use n333_crypto::bridge::Roots;
use n333_crypto::{Backup, Digest, PublicKey, SecretKey, Seed, Suite};
use n333_presence::{Checkpoints, Tweak, Value, batch_seed_in, chain_seed_in, node_number};
use n333_wire::{After, Identity, Inception, MARK_STEP, Prefix};

pub use crate::unnamed::Unnamed;

/// A local identity: its seed and signing key in memory, everything else on disk.
/// After a recovery (spec/stable.md 12.5) the seed and key are the record's,
/// not the document's; a crossing makes a new document (12.4).
///
/// The checkpoints of each presence chain (8 KB at the default height) are not
/// kept: they are read from storage for the moment a value is revealed.
pub struct Local {
    /// The identity.
    pub id: Identity,
    /// Its identity document.
    pub inception: Inception,
    pub(crate) seed: Seed,
    pub(crate) key: SecretKey,
    /// The public half of `key`, which tweaks the presence chains.
    pub(crate) public: PublicKey,
    /// The suite the key signs in and the chains hash in.
    pub(crate) suite: Suite,
    /// The roots of the identity's bridges, when this process holds them.
    pub(crate) roots: Option<Roots>,
    /// The commitments to those bridges, once asked for
    /// ([`Self::bridge_commitments`]).
    pub(crate) bridges: OnceCell<Option<[Digest; 2]>>,
}

impl core::fmt::Debug for Local {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        write!(f, "Local({:?})", self.id)
    }
}

/// The suite a new document's key is of, and what version 3 adds.
#[derive(Clone, Copy, Debug)]
struct Made {
    suite: Suite,
    after: Option<After>,
}

impl Made {
    /// A document made new in `suite`: version 3 when the suite is not the
    /// first, which documents of version 2 run on.
    const fn new(suite: Suite) -> Self {
        let after = match suite {
            Suite::One => None,
            Suite::Two => Some(After { suite: suite.number(), generation: 0, ancestor: [0; 32] }),
        };
        Self { suite, after }
    }
}

/// What an upgraded document's node number differs from its old one's by
/// ([`Local::upgraded`]): the seed and the key stay, so the same number would
/// make the same chain, whose first values the old name revealed already, and
/// anybody could pray for the new name with them.
const UPGRADED: u32 = 1 << 31;

/// What a new document commits to besides its first key and chain.
#[derive(Clone, Copy, Debug)]
pub enum Pledge {
    /// Version 1: the commitment to a recovery key (documents made before
    /// 0.12, the main network's genesis among them, and the spec's vectors).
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
        Self::make(backup.sealed().seed(0), Pledge::V2(recovery), epoch, height, 0, backup.bridge_roots(), Made::new(suite))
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
        Self::make(seed, Pledge::V2(own.recovery_roots().commitments()), epoch, height, 0, own.bridge_roots(), Made::new(suite))
    }

    /// [`Self::create`] as builds before 0.12 made identities: a document of
    /// version 1 committing to generation 1 of the seed, without bridges in it.
    /// It moves to a document with bridges before a switch
    /// ([`Self::upgraded`]).
    #[must_use]
    pub fn create_v1(seed: Seed, epoch: u64, height: u8) -> Option<(Self, Vec<u8>)> {
        let next = SecretKey::derive(&seed, 1).public().commitment();
        let roots = Roots::from_secret(seed.as_bytes());
        Self::make(seed, Pledge::V1(next), epoch, height, 0, roots, Made::new(Suite::One))
    }

    /// [`Self::create_v1`] as builds before 0.12 made an identity with a
    /// backup: the seed is the backup's first one (`Backup::seed(0)`) and
    /// `next` commits to the backup's recovery key (spec/stable.md 4.1), so
    /// the backup moves it ([`Self::moved`]). Tests and labs.
    #[must_use]
    pub fn create_v1_from(backup: &Backup, epoch: u64, height: u8) -> Option<(Self, Vec<u8>)> {
        let seed = backup.seed(0);
        let roots = Roots::from_secret(seed.as_bytes());
        Self::make(seed, Pledge::V1(backup.recovery().public().commitment()), epoch, height, 0, roots, Made::new(Suite::One))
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
        (node > 0).then(|| Self::make(seed, Pledge::V2(recovery), epoch, height, node, roots, Made::new(suite))).flatten()
    }

    fn make(seed: Seed, pledge: Pledge, epoch: u64, height: u8, node: u32, roots: Roots, made: Made) -> Option<(Self, Vec<u8>)> {
        Self::unnamed(seed, pledge, epoch, height, node, roots, made).named(None)
    }

    fn unnamed(seed: Seed, pledge: Pledge, epoch: u64, height: u8, node: u32, roots: Roots, made: Made) -> Unnamed {
        let Made { suite, after } = made;
        let key = SecretKey::derive_in(suite, &seed, 0);
        let public = key.public();
        let (next, recovery, bridges) = match pledge {
            Pledge::V1(next) => (next, None, None),
            Pledge::V2(r) => ([0; 32], Some(r), Some(roots.commitments())),
        };
        let base = Inception { created: epoch, height, key: public, anchor: [0; 32], next, recovery, bridges, after, nonce: u64::from(node) << 32 };
        Unnamed { seed, key, suite, roots, base }
    }

    /// [`Self::create_from`] before its nonce is chosen: what a search for a
    /// name with more threes hashes (spec/stable.md 4.4).
    #[must_use]
    pub fn unnamed_from(backup: &Backup, epoch: u64, height: u8, suite: Suite) -> Unnamed {
        let recovery = backup.recovery_roots().commitments();
        Self::unnamed(backup.sealed().seed(0), Pledge::V2(recovery), epoch, height, 0, backup.bridge_roots(), Made::new(suite))
    }

    /// [`Self::create_node`] before its nonce is chosen.
    #[must_use]
    pub fn unnamed_node(seed: Seed, recovery: [Digest; 2], epoch: u64, height: u8, node: u32, roots: Roots, suite: Suite) -> Option<Unnamed> {
        (node > 0).then(|| Self::unnamed(seed, Pledge::V2(recovery), epoch, height, node, roots, Made::new(suite)))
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

    /// The new document a crossing in `epoch` to `suite` makes of this
    /// identity at key generation `generation` (spec/stable.md 12.4): the seed
    /// `Roots::cross_seed`, its key in the suite, the next bridges, the same
    /// recovery commitments, this name as the ancestor, and its first chain;
    /// its nonce `nonce` when that makes a name the network takes (one a
    /// search found ahead, [`Self::unnamed_cross`]), else the first from this
    /// node's number that does. Returns the new local half and that chain's
    /// checkpoints to store. Deterministic for a given nonce, so every machine
    /// of the identity makes the same one; `None` without the roots.
    #[must_use]
    pub fn cross(&self, suite: Suite, epoch: u64, generation: u8, nonce: Option<u64>) -> Option<(Self, Vec<u8>)> {
        self.unnamed_cross(suite, epoch, generation)?.named(nonce)
    }

    /// [`Self::cross`] before its nonce is chosen.
    #[must_use]
    pub fn unnamed_cross(&self, suite: Suite, epoch: u64, generation: u8) -> Option<Unnamed> {
        let roots = self.roots.as_ref()?;
        let recovery = self.inception.recovery?;
        let seed = Seed::from_bytes(roots.cross_seed(suite));
        let made = Made { suite, after: Some(After { suite: suite.number(), generation, ancestor: self.id.0 }) };
        Some(Self::unnamed(seed, Pledge::V2(recovery), epoch, self.inception.height, self.node(), roots.next(), made))
    }

    /// A document of version 1 made again with bridges in `epoch`, in the
    /// suite it runs on, its name as the ancestor: the same seed and key, the
    /// bridges it holds (else those [`Self::create`] takes from the seed), and
    /// the recovery bridges of its seed, which stands for its backup (a
    /// document of version 1 committed to a key of the seed). Its nonce as in
    /// [`Self::cross`], from a node number of its own ([`UPGRADED`]).
    #[must_use]
    pub fn upgraded(&self, epoch: u64, nonce: Option<u64>) -> Option<(Self, Vec<u8>)> {
        self.unnamed_upgrade(epoch).named(nonce)
    }

    /// [`Self::upgraded`] before its nonce is chosen.
    #[must_use]
    pub fn unnamed_upgrade(&self, epoch: u64) -> Unnamed {
        let own = Backup::from_bytes(*self.seed.as_bytes());
        let roots = self.roots.clone().unwrap_or_else(|| own.bridge_roots());
        let made = Made { suite: self.suite, after: Some(After { suite: self.suite.number(), generation: 0, ancestor: self.id.0 }) };
        Self::unnamed(self.seed.clone(), Pledge::V2(own.recovery_roots().commitments()), epoch, self.inception.height, self.node() ^ UPGRADED, roots, made)
    }

    /// The document of this identity's next name (spec/stable.md 12.9) made in
    /// `epoch`, before its nonce is chosen: version 3 in the suite it runs on,
    /// its key now (of generation `generation`), its bridges and recovery
    /// commitments, its name as the ancestor. `None` without the bridges'
    /// roots, for a document of version 1 and for a node number the old
    /// document's chain has: the same key, seed and number make the same
    /// chain, whose first values the old name revealed already, so anybody
    /// could pray for the new one with them.
    #[must_use]
    pub fn unnamed_rename(&self, epoch: u64, generation: u8, node: u32) -> Option<Unnamed> {
        let (roots, recovery) = (self.roots.clone()?, self.inception.recovery?);
        if node == self.node() {
            return None;
        }
        let made = Made { suite: self.suite, after: Some(After { suite: self.suite.number(), generation, ancestor: self.id.0 }) };
        Some(Self::unnamed(self.seed.clone(), Pledge::V2(recovery), epoch, self.inception.height, node, roots, made))
    }

    /// The document a move by the backup makes of `old`, a document of
    /// version 1, in `epoch` (spec/stable.md 12.4): version 3 in `suite`, key
    /// generation 1 with the seed of that generation and the bridges after it
    /// (`Backup::recovery_seed`, `Backup::roots_after`), the commitments to the
    /// backup's recovery bridges, `old`'s name as the ancestor, its node
    /// number and chain height. A copy of `old`'s folder holds none of it.
    /// Its nonce is `nonce` when that makes a name the network takes (as in
    /// [`Self::cross`]), else the first that keeps `old`'s mark up to step 2
    /// (spec/stable.md 4.4): a document of version 1 holds a higher step only
    /// by chance (one in about 16 million), and step 2 takes seconds on one
    /// thread. Returns the new local half and its first chain's checkpoints.
    #[must_use]
    pub fn moved(backup: &Backup, old: &Inception, suite: Suite, epoch: u64, nonce: Option<u64>) -> Option<(Self, Vec<u8>)> {
        let unnamed = Self::unnamed_moved(backup, old, suite, epoch);
        let keep = old.identity().mark().min(2) * MARK_STEP;
        // Six threes turn up in about 16 million tries, far below a number's 2^32.
        let nonce = match nonce.is_none() && keep > MARK_STEP {
            true => unnamed
                .document(unnamed.node())?
                .search(u64::from(unnamed.node()) << 32, 1, u64::from(u32::MAX), |id| id.prefix() == Prefix::Faithful && id.threes() >= keep),
            false => nonce,
        };
        unnamed.named(nonce)
    }

    /// The document [`Self::moved`] makes, before its nonce is chosen.
    #[must_use]
    pub fn unnamed_moved(backup: &Backup, old: &Inception, suite: Suite, epoch: u64) -> Unnamed {
        let made = Made { suite, after: Some(After { suite: suite.number(), generation: 1, ancestor: old.identity().0 }) };
        let recovery = Pledge::V2(backup.recovery_roots().commitments());
        Self::unnamed(backup.recovery_seed(1, suite), recovery, epoch, old.height, node_number(old.nonce), backup.roots_after(1), made)
    }

    /// This identity under `next`, the document its crossing made
    /// ([`Self::cross`], [`Self::upgraded`]), without making its chain again:
    /// what a node holds again after a restart. `None` when neither way makes
    /// the document's key.
    #[must_use]
    pub fn reopen(&self, next: Inception) -> Option<Self> {
        let suite = next.suite()?;
        let crossed = self.roots.as_ref().map(|r| Self::open_in(Seed::from_bytes(r.cross_seed(suite)), next, suite, Some(r.next())));
        crossed.filter(|l| l.public == next.key).or_else(|| {
            let held = self.roots.clone().filter(|_| self.bridge_commitments() == next.bridges);
            Self::open(self.seed.clone(), next).map(|l| if l.roots.is_none() { Self { roots: held, bridges: OnceCell::new(), ..l } } else { l })
        })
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
    /// The document names the suite it opens in.
    pub fn open(seed: Seed, inception: Inception) -> Option<Self> {
        let roots = Self::roots_of_seed(&seed, &inception);
        let suite = inception.suite()?;
        let key = SecretKey::derive_in(suite, &seed, 0);
        let public = key.public();
        (public == inception.key).then(|| Self { id: inception.identity(), inception, seed, key, public, suite, roots, bridges: OnceCell::new() })
    }

    /// This identity holding the roots of its bridges (kept beside its seed by
    /// the program that made them).
    #[must_use]
    pub fn with_roots(mut self, roots: Roots) -> Self {
        (self.roots, self.bridges) = (Some(roots), OnceCell::new());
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
        Self { id: inception.identity(), inception, seed, key, public, suite, roots, bridges: OnceCell::new() }
    }

    /// Opens an identity its owner retired: kept so that its node passes the
    /// retirement on; it signs and reveals nothing any more.
    #[must_use]
    pub fn open_retired(seed: Seed, inception: Inception) -> Self {
        let suite = inception.suite().unwrap_or(Suite::One);
        let key = SecretKey::derive_in(suite, &seed, 0);
        let public = key.public();
        Self { id: inception.identity(), inception, seed, key, public, suite, roots: None, bridges: OnceCell::new() }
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
        Some(Self { id: inception.identity(), inception, seed, key, public, suite: inception.suite()?, roots: None, bridges: OnceCell::new() })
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

    /// The commitments to the bridges it holds ([`Roots::commitments`]), what
    /// a document names its bridges by: two key generations the first time
    /// (a tenth of a second or more), kept after. The engine asks when it
    /// takes the identity, and a crossing made ahead on its own thread, so
    /// the node's loop never makes them.
    #[must_use]
    pub fn bridge_commitments(&self) -> Option<[Digest; 2]> {
        *self.bridges.get_or_init(|| self.roots.as_ref().map(Roots::commitments))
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

    /// The storage key of one batch's checkpoints. A node that finds nothing
    /// under it makes them again from the seed (`Engine::remake_chain`).
    #[must_use]
    pub fn chain_key(id: &Identity, batch: u32) -> alloc::string::String {
        alloc::format!("chain-{id}-{batch}")
    }
}
