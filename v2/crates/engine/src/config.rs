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
        }
    }
}
