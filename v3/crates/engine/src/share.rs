//! The shares of serving (spec/archive.md): how many bytes each asker, each
//! network address and the node as a whole may take in an epoch.
//!
//! An identity costs nothing to make, so a fresh one is charged to its network
//! address as well, and all fresh identities together get at most half the
//! node's share. Presence history is not free: an identity this node has itself
//! counted present for [`ESTABLISHED`] epochs of its window, and that proved it
//! holds it (`Prove`), is charged only to itself and to the node. So a flood of
//! fresh identities, even through an onion service where every asker comes from
//! one loopback address, never takes the share an established archive needs.
//! Each answer costs at least [`MIN_CHARGE`], so the counters stay small: at most
//! `SERVE_NODE / MIN_CHARGE` askers can be counted in an epoch.

use alloc::collections::BTreeMap;
use alloc::vec::Vec;
use n333_msg::{Address, REFUSED_NODE, REFUSED_PEER, REFUSED_SOURCE};
use n333_rules::BASE_RULE;
use n333_wire::Identity;

/// Bytes one asking identity may take in an epoch (program default): a whole
/// watch table of 3,000 identities with their documents is about 700 KB.
pub const SERVE_PEER: u64 = 1 << 20;
/// Bytes all fresh askers from one network address may take in an epoch
/// (program default): two identities' shares, so one machine cannot pass for many.
pub const SERVE_SOURCE: u64 = 2 << 20;
/// Bytes the node serves in all in an epoch (program default): at most about
/// 420 bytes a second on the main network's epoch (spec/archive.md).
pub const SERVE_NODE: u64 = 8 << 20;
/// Bytes all fresh askers together may take in an epoch: half the node's, so
/// the other half is always there for established ones.
pub const FRESH_NODE: u64 = SERVE_NODE / 2;
/// The least an answer costs its asker, however small: bounds the counters.
pub const MIN_CHARGE: u64 = 16 << 10;
/// Epochs of its window this node must have counted an identity present in
/// before it serves it as established (program default): a week of the main
/// network's epochs, which no fresh identity can have.
pub const ESTABLISHED: u32 = 24;
/// Proofs checked in all in an epoch: a check costs a signature verification,
/// and each bad proof costs its sender a whole signature to send, so a flood
/// that wants to use them up pays about 120 MB an epoch. Not per address: one
/// address may be an onion service that every honest asker comes through too.
pub const PROOF_CHECKS: u32 = 4096;

/// The counters of serving and the rare facts it needs that the watch table
/// does not hold.
#[derive(Clone, Debug, Default)]
pub(crate) struct Serving {
    pub epoch: u64,
    pub node: u64,
    /// What fresh identities took of `node` this epoch.
    fresh: u64,
    /// Proofs checked this epoch.
    checks: u32,
    pub refused: u64,
    pub before: (u64, u64),
    peers: BTreeMap<Identity, u64>,
    sources: BTreeMap<u64, u64>,
    /// Local identities whose newest address record offers something, with
    /// the capabilities it offers.
    offering: BTreeMap<Identity, Vec<u16>>,
    /// Watched identities whose newest address record names a rule other than
    /// the base rule (none until a second rule exists).
    pub rules: BTreeMap<Identity, u16>,
    /// The epochs the snapshot beside this node covers, when there is one.
    pub snapshot: Option<u32>,
    /// Whether the module beside this node carries letters (spec/messages.md).
    pub carries: bool,
    /// The oldest window this node keeps past its attendance window
    /// (`crate::keep`), when it keeps one.
    pub kept_from: Option<u64>,
    /// Identities that proved themselves, with the epoch their proof names
    /// (only established ones are checked, so at most the watch table's size).
    pub proven: BTreeMap<Identity, u64>,
}

impl Serving {
    /// Notes the newest address record of a watched identity.
    pub(crate) fn note(&mut self, id: Identity, a: &Address, local: bool) {
        if a.rule == BASE_RULE {
            self.rules.remove(&id);
        } else {
            self.rules.insert(id, a.rule);
        }
        if local && !a.offers.is_empty() {
            self.offering.insert(id, a.offers.iter().map(|o| o.cap).collect());
        } else {
            self.offering.remove(&id);
        }
    }

    /// Drops what was kept of an identity that left the table.
    pub(crate) fn forget(&mut self, id: &Identity) {
        self.rules.remove(id);
        self.offering.remove(id);
    }

    /// Whether local identity `id`'s newest address record offers exactly
    /// `caps`. The numbers it states need no new record as they grow: an asker
    /// adds the epochs since the record's own (`Engine::servers`).
    pub(crate) fn offered_right(&self, id: &Identity, caps: &[u16]) -> bool {
        self.offering.get(id).map_or(&[][..], Vec::as_slice) == caps
    }

    /// Starts the counters of `epoch` if they are of an earlier one.
    pub(crate) fn roll(&mut self, epoch: u64) {
        if self.epoch != epoch {
            self.before = if self.epoch + 1 == epoch { (self.node, self.refused) } else { (0, 0) };
            (self.epoch, self.node, self.fresh, self.refused, self.checks) = (epoch, 0, 0, 0, 0);
            self.peers.clear();
            self.sources.clear();
            // A proof is good for the epoch it names and the one after.
            self.proven.retain(|_, e| *e + 1 >= epoch);
        }
    }

    /// Whether `peer` from `source` may have another answer now; `established`
    /// when it proved itself and this node long counted it present.
    pub(crate) fn admit(&self, peer: &Identity, source: u64, established: bool) -> Result<(), u8> {
        let room = |used: u64, cap: u64| used + MIN_CHARGE <= cap;
        if !room(self.node, SERVE_NODE) {
            return Err(REFUSED_NODE);
        }
        if !room(self.peers.get(peer).copied().unwrap_or(0), SERVE_PEER) {
            return Err(REFUSED_PEER);
        }
        let fresh_room = room(self.sources.get(&source).copied().unwrap_or(0), SERVE_SOURCE) && room(self.fresh, FRESH_NODE);
        if !(established || fresh_room) {
            return Err(REFUSED_SOURCE);
        }
        Ok(())
    }

    /// Counts an answer of `bytes` (at least [`MIN_CHARGE`]).
    pub(crate) fn charge(&mut self, peer: Identity, source: u64, established: bool, bytes: u64) {
        let c = bytes.max(MIN_CHARGE);
        self.node += c;
        *self.peers.entry(peer).or_insert(0) += c;
        if !established {
            self.fresh += c;
            *self.sources.entry(source).or_insert(0) += c;
        }
    }

    /// Counts a proof that was tried and did not check, to the address too, so
    /// claiming established identities without their keys costs a fresh flood
    /// its own share.
    pub(crate) fn charge_failed_proof(&mut self, source: u64) {
        *self.sources.entry(source).or_insert(0) += MIN_CHARGE;
        self.refused += 1;
    }

    /// Whether another proof may be checked this epoch; counts it if so.
    pub(crate) fn check(&mut self) -> bool {
        self.checks += 1;
        self.checks <= PROOF_CHECKS
    }
}
