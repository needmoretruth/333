//! What the engine asks the runtime to do, and what it reports.

use alloc::string::String;
use alloc::vec::Vec;
use core::fmt;
use n333_wire::Identity;

/// A connection, numbered by the engine (outgoing) or the runtime (incoming, from
/// [`crate::Engine::accept`]).
pub type ConnId = u64;

/// One thing for the runtime to do.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Command {
    /// Open a TCP connection to `addr` and report it with `connected` or `closed`.
    Connect {
        /// The engine's number for it.
        conn: ConnId,
        /// `host:port`.
        addr: String,
        /// How to seal it.
        seal: Seal,
        /// `addr` is the door of this identity, not its own address: ask the node
        /// there to introduce this one, and dial the identity where it says
        /// (spec/entry.md section 11). Never through Tor: the runtime fails it.
        door: Option<Identity>,
    },
    /// Write bytes (whole frames) after `delay_ms` milliseconds.
    Send {
        /// The connection.
        conn: ConnId,
        /// The frames.
        bytes: Vec<u8>,
        /// Milliseconds to wait first (the refusal of a heretic waits 333).
        delay_ms: u32,
    },
    /// Close the connection after what was sent.
    Close {
        /// The connection.
        conn: ConnId,
    },
    /// Write a line to the log.
    Log(Event),
}

/// How the runtime seals a connection it opens (n333-seal, spec/stable.md 5.1).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Seal {
    /// The dialled identity's record names this static key: seal, and end the
    /// connection if the node answers with any other key or does not seal.
    Key([u8; 32]),
    /// The dialled identity's record names no key: its node does not seal. A node
    /// in "sealed only" mode never gets this (it keeps no such address).
    Plain,
    /// Nothing says (an invitation, an entry source, a DHT answer): seal and take
    /// the key the node shows, which the engine checks against the record of the
    /// identity that answers once it holds it ([`crate::Engine::shown`]); the
    /// runtime's mode decides whether a node that does not seal is dialled again
    /// in plain.
    Unknown,
}

/// Something worth a log line. Standard terms: epoch, active peer.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Event {
    /// A new epoch began.
    Epoch {
        /// The epoch.
        epoch: u64,
        /// Active peers: identities this node counted present in the epoch before.
        active: usize,
    },
    /// The receive window of an epoch closed: its counts are final here.
    Closed {
        /// The epoch.
        epoch: u64,
        /// Identities counted present.
        present: usize,
        /// Identities watched and not received.
        absent: usize,
    },
    /// A local identity began a new presence batch (its next tree is committed).
    Batch {
        /// The batch number.
        batch: u32,
    },
    /// The checkpoints of a local identity's chain were gone, and the chain was
    /// made again from its seed.
    Chain {
        /// The batch number.
        batch: u32,
        /// Whether it is the chain the network knows; else nothing is revealed.
        made: bool,
    },
    /// A record was taken into storage.
    Stored {
        /// The record kind number.
        kind: u16,
    },
    /// The contact an invitation named answered.
    Joined {
        /// On the network now (true), or the contact did not fit.
        accepted: bool,
    },
    /// An identity was proven to have signed two contradicting records.
    Equivocation {
        /// The identity.
        identity: Identity,
    },
    /// An identity's recovery key moved it to a new key, or retired it.
    Rotated {
        /// The identity.
        identity: Identity,
        /// Retired for good, not moved.
        retired: bool,
    },
    /// An identity crossed to a new suite under a new name (spec/stable.md
    /// 12.4): this node moved what it held of the old name to the new one.
    Crossed {
        /// The name it left.
        identity: Identity,
        /// Its new name.
        to: Identity,
        /// The suite number it runs on now.
        suite: u16,
    },
    /// A hash family was proven fallen (spec/stable.md 12.4): by a collision,
    /// or by a signature under a canary key.
    Fallen {
        /// The family's number.
        family: u8,
        /// Whether by a signature under a canary key.
        forged: bool,
        /// The epoch the proof named as it came.
        raised: u64,
        /// The epoch this node keeps it with (the present, for a proof named
        /// in an epoch it cannot have been raised in).
        epoch: u64,
        /// The switch this node goes by now.
        switch: Option<crate::Switch>,
    },
    /// A second document came under the name of one this node holds: kept
    /// out, as only a break of the name's hash makes one.
    Impostor {
        /// The name.
        identity: Identity,
    },
    /// A connection was dropped for a protocol reason.
    Dropped {
        /// Why.
        reason: &'static str,
    },
    /// A first contact an entry source offered answered as a node of this network.
    FirstContact {
        /// The source.
        source: crate::entry::Source,
    },
    /// A DHT lookup ended.
    Looked {
        /// A walk for first contacts (else a lookup of an identity's record).
        walk: bool,
        /// How many nodes answered.
        answered: usize,
    },
    /// The connections of the epoch that ended, for measurement: each one costs
    /// its TCP and seal handshakes and its Hellos whatever it carried.
    Connections {
        /// The epoch.
        epoch: u64,
        /// Opened by this node to push its leaves.
        push: u32,
        /// Opened to reconcile records (and pull).
        reconcile: u32,
        /// Opened to ask for missing leaves.
        ask: u32,
        /// Opened for DHT lookups.
        find: u32,
        /// Opened for the rest: joins, first contacts.
        other: u32,
        /// Opened to this node.
        inbound: u32,
    },
}

impl fmt::Display for Event {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Epoch { epoch, active } => write!(f, "epoch {epoch} began, {active} active peers"),
            Self::Closed { epoch, present, absent } => write!(f, "epoch {epoch} closed: {present} present, {absent} absent"),
            Self::Batch { batch } => write!(f, "presence batch {batch} committed"),
            Self::Chain { batch, made: true } => write!(f, "presence chain {batch} made again from the seed"),
            Self::Chain { batch, made: false } => write!(f, "presence chain {batch} is gone and the seed does not make it: no leaf goes out"),
            Self::Stored { kind } => write!(f, "record stored, kind {kind}"),
            Self::Joined { accepted } => write!(f, "join {}", if *accepted { "done" } else { "failed" }),
            Self::Equivocation { identity } => write!(f, "{identity:?} signed two contradicting records"),
            Self::Rotated { identity, retired } => write!(f, "{identity:?} {}", if *retired { "retired" } else { "rotated to a new key" }),
            Self::Crossed { identity, to, suite } => write!(f, "{} crossed to suite {suite} as {}", identity.text(), to.text()),
            Self::Fallen { family, forged, raised, epoch, switch } => {
                write!(f, "hash family {family} {} (proof of epoch {epoch}", if *forged { "signs under its canary key" } else { "collides" })?;
                if raised != epoch {
                    write!(f, ", named {raised}")?;
                }
                match switch {
                    Some(s) => write!(f, "): the network moves to suite {} at epoch {}", s.suite.number(), s.epoch),
                    None => write!(f, "): no suite left to move to"),
                }
            }
            Self::Impostor { identity } => write!(f, "a second document under the name {identity:?} was refused"),
            Self::Dropped { reason } => write!(f, "connection dropped: {reason}"),
            Self::FirstContact { source } => write!(f, "first contact through {source:?}"),
            Self::Looked { walk, answered } => write!(f, "DHT {} ended, {answered} nodes answered", if *walk { "walk" } else { "lookup" }),
            Self::Connections { epoch, push, reconcile, ask, find, other, inbound } => {
                write!(f, "connections of epoch {epoch}: push {push} reconcile {reconcile} ask {ask} find {find} other {other} inbound {inbound}")
            }
        }
    }
}
