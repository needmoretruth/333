//! How a node is set up: the user's choices and the program's defaults.

use crate::accept::PENDING_BYTES;
use crate::outbox::FRAME_BYTES;
use alloc::string::String;
use alloc::vec::Vec;
use n333_rules::BASE_RULE;
use n333_wire::Identity;

/// How many identities a PC watches unless its user says otherwise (design 2.4).
pub const WATCH_PC: usize = 3_000;

/// How many identities a small device (ESP32, browser worker) watches by default.
pub const WATCH_SMALL: usize = 300;

/// The windows 333 Standard keeps of what it observed (D-116): 70 years of the
/// main network, at most about 90 MB on disk at K = 3,000 (90 bytes per
/// identity per window), within the room its user gives it (B155).
pub const HISTORY_STANDARD: u32 = 333;

/// How a node is set up. The user's choices and the program's defaults live here;
/// the protocol's rules do not.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Config {
    /// Epoch length in seconds; also the network's name in every Hello.
    pub net: u32,
    /// The address others dial (`host:port`), or `None` behind a router: then this
    /// node pushes its leaves and pulls what it lacks over its own connections.
    pub listen: Option<String>,
    /// Identities the user picked: always watched, pushed to first and reconciled
    /// with first (program default: none).
    pub pinned: Vec<Identity>,
    /// Batch height for identities this node makes (program default 20).
    pub height: u8,
    /// K, the most identities this node watches (program default [`WATCH_PC`]).
    pub watch: usize,
    /// How many neighbours this node keeps: the nodes it pushes its leaves to,
    /// reconciles with and asks first, pinned ones included (program default 8;
    /// the user's choice).
    pub neighbours: usize,
    /// DHT holders that also get each local identity's leaves: the dialable nodes
    /// whose routing ids are nearest the identity, where pullers look (program
    /// default 8).
    pub holders: usize,
    /// The genesis identity this program is for, or `None` for a test network that
    /// takes the genesis of its first contact (or makes its own).
    pub genesis: Option<Identity>,
    /// Start the seen periods from those of the contact an invitation named
    /// (program default on, D-99; without an invitation there is nothing to take).
    pub inherit_age: bool,
    /// The rule number this node's software writes into its records (program
    /// default [`BASE_RULE`]). Its records of other rules are refused.
    pub rule: u16,
    /// The node learns the address it states only after it started (a Tor
    /// transport's onion address): while `listen` is `None` it signs no address
    /// record, so the first one it signs names the address it is reached at.
    pub address_later: bool,
    /// The static key this node shows when it answers a sealed connection
    /// (n333-seal), stated in its records next to its address; `None` when it does
    /// not seal (the user turned sealing off).
    pub key: Option<[u8; 32]>,
    /// Whether this node dials nodes that do not seal (program default on). Off is
    /// the user's "sealed only": such a node's address is never dialled, and its
    /// leaves still arrive through the nodes that do seal. Its records say so,
    /// and nodes that do not seal do not dial it either.
    pub plain: bool,
    /// Whether this node reaches onion addresses: it dials through a Tor
    /// transport (program default off). Without one an onion address cannot be
    /// opened, and the node keeps it as no address at all.
    pub onion: bool,
    /// Serve what this node observed to archives that ask, under per-epoch caps
    /// (program default on; spec/archive.md).
    pub serve: bool,
    /// Windows of 333 epochs of what this node observed that it keeps on disk
    /// after they leave its attendance window, and serves to archives (program
    /// default 0: the nano keeps only the window it counts by; 333 Standard
    /// keeps [`HISTORY_STANDARD`]; spec/archive.md).
    pub history: u32,
    /// Record bytes per Items frame this node sends (program default
    /// [`FRAME_BYTES`]; a longer record goes alone). Two such frames are in memory
    /// per connection while they are written, so a board with 200 KB of heap
    /// sends one 30 KB record per frame.
    pub frame_bytes: usize,
    /// Bytes of records that arrived before their signer's and wait for it
    /// (program default [`PENDING_BYTES`]; a board keeps two).
    pub pending_bytes: usize,
    /// The tag this node's identities say (spec/stable.md 11): the user's
    /// affiliation and message (program default: none, and then nothing is sent).
    pub tag: n333_msg::Tag,
    /// Whether this node keeps, checks and passes on the tags of the identities
    /// it watches, and lists capability 8 (program default on; a board without
    /// the memory for them turns it off and is sent none).
    pub tags: bool,
    /// Whether this node pushes its own leaves (and fresh records) each epoch
    /// to its neighbours and its identities' holders (program default on,
    /// spec/stable.md 8 "Duties"). Off, its leaves reach others only when they
    /// pull them from it, on connections either side opened.
    pub push: bool,
    /// Whether this node answers pulls with the leaves and tags it received of
    /// identities other than its own (program default on). Off, a pull gets
    /// only its own identities' leaves.
    pub relay: bool,
    /// Whether this node answers DHT lookups (Find) for identities other than
    /// its own (program default on). Off, such a Find gets an empty Found, so
    /// the asker moves on at once; a Find for its own identity is still answered.
    pub lookups: bool,
    /// The day the network leaves a suite (spec/stable.md 12): `None` (the
    /// default) while every suite holds. Set by the release that names the
    /// switch, the same on every node.
    pub switch: Option<Switch>,
    /// The genesis's document of version 1 and what it commits to, carried
    /// by the program (spec/stable.md 12.5): the one document of version 1 a
    /// node takes, checked byte for byte rather than by its SHA-256 name. Set,
    /// it names the genesis too. `None` on a network whose genesis has a
    /// document of version 2, which names its own.
    pub pin: Option<Pin>,
}

/// A document of version 1 the program carries with the commitments a
/// document of version 2 would hold.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Pin {
    /// The document, as the genesis made it.
    pub document: n333_wire::Inception,
    /// The commitments to its node's bridges, in the order of
    /// `n333_crypto::BRIDGE_FAMILIES`.
    pub bridges: [n333_crypto::Digest; 2],
    /// The commitments to its recovery bridges, made from its backup.
    pub recovery: [n333_crypto::Digest; 2],
}

impl Pin {
    /// The document's bytes, then the node bridges' and the recovery bridges'
    /// commitments: how a lab's settings carry a pin (a released program
    /// carries it as a constant).
    #[must_use]
    pub fn to_bytes(&self) -> Vec<u8> {
        [self.document.to_bytes().as_ref(), self.bridges.as_flattened(), self.recovery.as_flattened()].concat()
    }

    /// Reads [`Pin::to_bytes`]; `None` unless it holds a document of version 1
    /// and four commitments.
    #[must_use]
    pub fn from_bytes(bytes: &[u8]) -> Option<Self> {
        let (doc, rest) = bytes.split_at_checked(bytes.len().checked_sub(4 * 32)?)?;
        let document = n333_wire::Inception::from_bytes(doc).filter(|d| d.version() == 1)?;
        let digest = |i: usize| -> Option<n333_crypto::Digest> { rest.get(i * 32..(i + 1) * 32)?.try_into().ok() };
        Some(Self { document, bridges: [digest(0)?, digest(1)?], recovery: [digest(2)?, digest(3)?] })
    }
}

/// From epoch `epoch` on, only `suite` counts: records signed in another
/// scheme and leaves of chains in another family are refused, and an identity
/// moves over by a crossing its bridge signs, once.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Switch {
    /// The first epoch of the new suite.
    pub epoch: u64,
    /// The suite every identity moves to.
    pub suite: n333_crypto::Suite,
}

impl Switch {
    /// The suite the network runs on in `epoch` under `switch`: suite 1
    /// before it (or without one), its suite from its epoch on. An identity
    /// made in `epoch` is made in this suite.
    #[must_use]
    pub fn suite_at(switch: Option<Self>, epoch: u64) -> n333_crypto::Suite {
        switch.filter(|s| epoch >= s.epoch).map_or(n333_crypto::Suite::One, |s| s.suite)
    }
}

impl Config {
    /// The program defaults for a network of `net`-second epochs.
    #[must_use]
    pub const fn new(net: u32, listen: Option<String>, height: u8) -> Self {
        let (watch, rule) = (WATCH_PC, BASE_RULE);
        let pinned = Vec::new();
        Self {
            net,
            listen,
            pinned,
            height,
            watch,
            neighbours: 8,
            holders: 8,
            genesis: None,
            inherit_age: true,
            rule,
            address_later: false,
            key: None,
            plain: true,
            onion: false,
            serve: true,
            history: 0,
            frame_bytes: FRAME_BYTES,
            pending_bytes: PENDING_BYTES,
            tag: n333_msg::Tag::NONE,
            tags: true,
            push: true,
            relay: true,
            lookups: true,
            switch: None,
            pin: None,
        }
    }
}
