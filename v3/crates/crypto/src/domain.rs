//! Every domain-separation string of the protocol, in one place.
//!
//! FROZEN. These strings are inside every hash and every signature of 333 v3.
//! Changing one changes every identity, every presence chain and every record ever
//! made, so they can never change after release. A hash input starts with the
//! domain's length (one byte) and then the domain, so no domain can be mistaken for
//! the start of another.
//!
//! Why each exists is said beside it; the shape is always `333.v2.<what>`. The v2 is
//! the name the protocol had when these were frozen, so it stays.

/// One step down a presence chain. The identity's key, the batch and the position
/// are hashed with it, so a value is useless on any other chain or at any other
/// place of its own.
pub const CHAIN: &[u8] = b"333.v2.chain";
/// An identity: the hash of its identity document (version 1 in SHA-256; version
/// 2 half in SHA-3, half in BLAKE2s, spec/stable.md 4).
pub const IDENTITY: &[u8] = b"333.v2.ident";
/// The commitment to the next key bundle (pre-rotation): the hash of the public
/// keys the identity will rotate to.
pub const NEXT_KEYS: &[u8] = b"333.v2.next";
/// Deriving the SLH-DSA key of one key generation from the identity seed.
pub const KEY_SLH: &[u8] = b"333.v2.key.slh";
/// The node's seed of one rotation, from the backup the user keeps: one way, so a
/// node that leaks its seed leaks neither the backup nor the recovery key.
pub const BACKUP_SEED: &[u8] = b"333.v2.backup.seed";
/// The seed of the recovery key, from the backup: apart from every node seed, so
/// no seed a node ever holds signs a rotation.
pub const BACKUP_RECOVER: &[u8] = b"333.v2.backup.recover";
/// The backup a document of version 2 is made from, sealed through SHA-3 and
/// BLAKE2s so that inverting SHA-2 does not reach the backup.
pub const BACKUP_SEALED: &[u8] = b"333.v2.backup.sealed";
/// The root of an identity's bridge in one family, from the backup.
pub const BRIDGE_ROOT: &[u8] = b"333.v2.bridge.root";
/// The seed of a bridge's one-time key, from its root.
pub const BRIDGE_KEY: &[u8] = b"333.v2.bridge.key";
/// The commitment to a bridge's public key, in the bridge's family.
pub const BRIDGE: &[u8] = b"333.v2.bridge";
/// The roots of the next bridges, from the root of the bridge that crossed.
pub const CROSS_BRIDGE: &[u8] = b"333.v2.cross.bridge";
/// The seed of the suite an identity crossed into, from the root of the bridge
/// that crossed.
pub const CROSS_SEED: &[u8] = b"333.v2.cross.seed";
/// The root of an identity's recovery bridge in one family, from the backup:
/// apart from the node's bridges, so nothing a node holds signs a recovery.
pub const RECOVERY_ROOT: &[u8] = b"333.v2.recovery.root";
/// The seed of the key generation a recovery moves an identity to, from the
/// sealed backup, in the family of the suite it moves to.
pub const RECOVERY_SEED: &[u8] = b"333.v2.recovery.seed";
/// The roots of the node's bridges after a recovery, from the backup.
pub const RECOVERY_BRIDGE: &[u8] = b"333.v2.recovery.bridge";
/// A recovery record: what the recovery bridges of every family sign.
pub const REC_RECOVER: &[u8] = b"333.v2.rec.recover";
/// The key proof in a recovery record: the new key signs the whole record.
pub const REC_RECOVER_KEY: &[u8] = b"333.v2.rec.recover.key";
/// A crossing's claim (its epoch and where it moves the identity), signed by
/// every bridge the identity holds.
pub const REC_CROSS: &[u8] = b"333.v2.rec.cross";
/// The key proof in a crossing record: the new key signs the whole record,
/// binding the document and the anchor the claim leaves out.
pub const REC_CROSS_KEY: &[u8] = b"333.v2.rec.cross.key";
/// A move of a document of version 1 by the key its `next` commits to (its
/// backup's recovery key): that key signs the crossing's claim in place of
/// the bridges the document lacks (spec/stable.md 12.4).
pub const REC_CROSS_RECOVERY: &[u8] = b"333.v2.rec.cross.recovery";
/// The seed of the key that moves an identity to a new name, from the backup:
/// apart from every key a node holds (spec/stable.md 12.9).
pub const RENAME_KEY: &[u8] = b"333.v2.rename.key";
/// What the recovery bridges sign once with leaf 0: the key that moves the
/// identity to new names.
pub const REC_RENAME_KEY: &[u8] = b"333.v2.rec.rename.key";
/// A move to a new name: the crossing record's body, signed by that key.
pub const REC_RENAME: &[u8] = b"333.v2.rec.rename";
/// A signed rotation record: the recovery key moves an identity to a new key and
/// presence chain, or retires it.
pub const REC_ROTATE: &[u8] = b"333.v2.rec.rotate";
/// The short id of an element in set reconciliation.
pub const ITEM: &[u8] = b"333.v2.item";
/// The checksum and the index sequence of an element in set reconciliation.
pub const RIBLT: &[u8] = b"333.v2.riblt";
/// The message representative every signature is made over.
pub const SIGNATURE: &[u8] = b"333.v2.sig";
/// A signed batch record: the anchor of an identity's next presence chain, so an
/// identity proves presence forever, one batch after another.
pub const REC_BATCH: &[u8] = b"333.v2.rec.batch";
/// The seed of one presence-chain batch, derived from the identity seed.
pub const BATCH_SEED: &[u8] = b"333.v2.batch";
/// The chain seed of a further node of an identity: each node has a chain of its
/// own, made from the identity's seed and the node's number.
pub const NODE_CHAIN: &[u8] = b"333.v2.node.chain";
/// A signature on a file of any kind, outside the network (spec/offline.md): its
/// claim names the file by size and hashes. No record is signed under it, so a
/// person who signs a file somebody hands them never signs a move, an end or a
/// prayer.
pub const SIGNED_FILE: &[u8] = b"333.v2.signed.file";
/// A signed address record: an identity on a network, and where it can be reached.
/// Signed records are made over their domain followed by the genesis identity
/// (`n333_msg::bound`), so a record of one network never checks on another.
pub const REC_ADDR: &[u8] = b"333.v2.rec.addr";
/// A signed where record: an identity's new address while its address record
/// otherwise stands, apart from the address record's domain so neither can pass
/// for the other.
pub const REC_WHERE: &[u8] = b"333.v2.rec.where";
/// The hash of the one file, `333.txt`.
pub const FILE: &[u8] = b"333.v2.file";
/// A routing identifier in the 333 DHT: the hash of the node's masked IP address
/// and a number 0 to 7 (BEP 42's idea), so a node cannot choose where it stands in
/// the DHT by choosing identities, only by holding addresses.
pub const ROUTE: &[u8] = b"333.v2.route";
/// The BitTorrent mainline info-hash 333 nodes of one network meet under: the
/// first 20 bytes of this domain's hash of the genesis identity.
pub const MAINLINE: &[u8] = b"333.v2.mainline";
/// The Noise prologue of the transport handshake (`n333-seal`): both sides mix it
/// into the handshake first, so a transcript of any other protocol or version never
/// completes as a 333 v3 handshake.
pub const SEAL: &[u8] = b"333.v2.seal";
/// What a finished transport handshake leaves both sides for the next connection
/// between them (`n333-seal` resumption): the HKDF input that turns the
/// handshake's last chaining key into a ticket, apart from its transport keys.
pub const SEAL_RESUME: &[u8] = b"333.v2.seal.resume";
/// A signed list of the program files a module source offers (`spec/modules.md`):
/// a source key signs it, so no mirror the files pass through can change a byte.
/// No network record is ever signed under it, so a manifest signature can never be
/// replayed as a record or the other way round.
pub const MANIFEST: &[u8] = b"333.v2.manifest";
/// The seed of a release key set's SLH-DSA-SHAKE key, made from the release
/// seed with SHA-3 alone (`n333_modkit::keyset`): the key relies on no other
/// family.
pub const RELEASE_SHAKE: &[u8] = b"333.v2.release.shake";
/// The seed of a release key set's LMS key on BLAKE2s, made from the release
/// seed with BLAKE2s alone.
pub const RELEASE_LMS: &[u8] = b"333.v2.release.lms";
/// One step of an archive's record chain (spec/archive.md): the head of the epoch
/// before, the epoch, the hash of that epoch's column and the estimate, so the
/// newest head commits to every column the archive sealed before it.
pub const ARCHIVE_HEAD: &[u8] = b"333.v2.archive.head";
/// The hash of one epoch's column in an archive: which archived identities were
/// counted present in it.
pub const ARCHIVE_COLUMN: &[u8] = b"333.v2.archive.column";
/// An archive's signature on a head of its record chain. Signed over the domain
/// followed by the genesis identity, like records, and never over a record, so an
/// archive signature can never pass for a record or the other way round.
pub const ARCHIVE_SIGN_HEAD: &[u8] = b"333.v2.archive.sig.head";
/// An archive's signature on a snapshot's manifest (bound to the genesis too):
/// apart from the heads' so that neither can be replayed as the other.
pub const ARCHIVE_SIGN_SNAPSHOT: &[u8] = b"333.v2.archive.sig.snap";
/// An asker's proof that it holds the identity its Hello named, so a serving
/// node can give it the share of identities it has long counted present
/// (spec/archive.md). Bound to the genesis, over the serving node's identity
/// and the epoch, so it is worth nothing at another node or a day later.
pub const SERVE_PROVE: &[u8] = b"333.v2.serve.prove";
/// The check of a node's tag of one epoch (spec/stable.md 11): keyed by the
/// identity's chain value of the next epoch, which only the identity knows until
/// it reveals it, so nobody else can make a tag that checks (TESLA's idea).
pub const TAG: &[u8] = b"333.v2.tag";
/// The digest of one version of a built-in list of tags (`spec/lists/`): over
/// each id and code up to that version, so every implementation can tell it
/// reads the same places and words, and a list that grew still matches its
/// older digests.
pub const LIST: &[u8] = b"333.v2.list";
/// What a canary key is made from (spec/stable.md 12.4, [`crate::canary`]): a
/// fixed text anyone hashes again, so nobody chose the key and nobody holds its
/// secret.
pub const CANARY_KEY: &[u8] = b"333.v2.canary.key";
/// A message signed under a canary key: its own domain, so no signature made
/// for anything else of 333 can be offered as one.
pub const CANARY: &[u8] = b"333.v2.canary";
/// The id of a message item: a card, keys, a letter or a post (spec/messages.md 3).
pub const MSG_ID: &[u8] = b"333.v2.msg.id";
/// Where on the ring a name's letters belong (spec/messages.md 3.3).
pub const MSG_PLACE: &[u8] = b"333.v2.msg.place";
/// A message card, signed by the identity's key.
pub const MSG_CARD: &[u8] = b"333.v2.msg.card";
/// A day's keys for locking letters, signed by the card.
pub const MSG_KEYS: &[u8] = b"333.v2.msg.keys";
/// A post, signed by the card.
pub const MSG_POST: &[u8] = b"333.v2.msg.post";
/// The prologue under which a letter is locked.
pub const MSG_LETTER: &[u8] = b"333.v2.msg.letter";
