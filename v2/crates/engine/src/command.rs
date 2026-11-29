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

/// Something worth a log line. Standard terms: epoch, active peer, attestation.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Event {
    /// A new epoch began.
    Epoch {
        /// The epoch.
        epoch: u64,
        /// Active peers (candidates) in it.
        active: usize,
    },
    /// A local verifier saw a prover's presence.
    Seen {
        /// The epoch.
        epoch: u64,
        /// The prover.
        prover: Identity,
    },
    /// A local verifier signed its witness of an epoch: one attestation covering
    /// every prover it saw.
    Witnessed {
        /// The epoch.
        epoch: u64,
        /// How many provers it covers.
        provers: usize,
    },
    /// A local identity began a new presence batch (its next tree is committed).
    Batch {
        /// The batch number.
        batch: u32,
    },
    /// A record was taken into storage.
    Stored {
        /// The record kind number.
        kind: u16,
    },
    /// A newcomer was enrolled by a local identity.
    Enrolled {
        /// The newcomer.
        identity: Identity,
    },
    /// This node's join request was answered.
    Joined {
        /// Accepted (true) or refused.
        accepted: bool,
    },
    /// An epoch was judged.
    Settled {
        /// The epoch.
        epoch: u64,
        /// Present verdicts.
        present: usize,
        /// Absent verdicts.
        absent: usize,
    },
    /// A connection was dropped for a protocol reason.
    Dropped {
        /// Why.
        reason: &'static str,
    },
}

impl fmt::Display for Event {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Epoch { epoch, active } => {
                write!(f, "epoch {epoch} began, {active} active peers")
            }
            Self::Seen { epoch, prover } => write!(f, "presence seen: {prover} in epoch {epoch}"),
            Self::Witnessed { epoch, provers } => {
                write!(f, "attestation signed for epoch {epoch}: {provers} provers")
            }
            Self::Batch { batch } => write!(f, "presence batch {batch} committed"),
            Self::Stored { kind } => write!(f, "record stored, kind {kind}"),
            Self::Enrolled { identity } => write!(f, "enrolled {identity:?}"),
            Self::Joined { accepted } => {
                write!(f, "join {}", if *accepted { "accepted" } else { "refused" })
            }
            Self::Settled { epoch, present, absent } => write!(f, "epoch {epoch} settled: {present} present, {absent} absent"),
            Self::Dropped { reason } => write!(f, "connection dropped: {reason}"),
        }
    }
}
