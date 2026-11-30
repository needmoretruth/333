//! What the nodes that dialled this one can make it send (spec/stable.md 7,
//! "Answers"): shares per network address and for the node, each epoch.
//!
//! A connection costs its opener a TCP handshake and a Hello; what it asks for can
//! cost the node far more: one Find brings an address record and two batch
//! records (about 90 KB), one reconciliation that claims to hold nothing brings
//! every record the node holds (30 KB each). An identity costs nothing to make
//! and a dialler's identity is only what its Hello says, so the shares go by the
//! network address a connection came from (the runtime's number for it) and by
//! the node as a whole, never by identity. Connections this node opened answer
//! as before: it chose those peers. Answers beyond the share are left out or cut
//! short (the asker asks elsewhere), never queued, so nothing waits on them.

use crate::command::ConnId;
use crate::conn::Purpose;
use crate::engine::Engine;
use crate::journal::Journal;
use crate::platform::Platform;
use alloc::collections::BTreeMap;
use n333_wire::Frame;

/// Bytes the nodes that dial in from one network address may make this node
/// send in an epoch (program default): every record of a small device's watch
/// (300 identities of about 30 KB) with room for their leaves, what one newcomer
/// from one address takes. A newcomer that watches more takes the rest from
/// the other nodes it reconciles with, each under its own share.
pub const ANSWER_SOURCE: u64 = 10 << 20;

/// Bytes all nodes that dial in may make this node send in an epoch (program
/// default): four addresses' shares, so a flood from one address leaves three
/// quarters for everybody else; on the main network's epoch at most about 2 KB a
/// second.
pub const ANSWER_NODE: u64 = 4 * ANSWER_SOURCE;

/// Network addresses counted one by one in an epoch; any further ones share one
/// count (a flood from many addresses is held by the node's share alone).
const MAX_SOURCES: usize = 1024;

/// The count the addresses beyond [`MAX_SOURCES`] share: an even number, which
/// the runtime never gives an address (spec/archive.md).
const OTHERS: u64 = 2;

/// What dialled-in nodes took this epoch.
#[derive(Clone, Debug, Default)]
pub(crate) struct Answers {
    epoch: u64,
    node: u64,
    sources: BTreeMap<u64, u64>,
    /// Answers left out or cut short this epoch.
    pub refused: u64,
}

impl Answers {
    fn roll(&mut self, epoch: u64) {
        if self.epoch != epoch {
            *self = Self { epoch, ..Self::default() };
        }
    }

    fn key(&self, source: u64) -> u64 {
        if self.sources.len() < MAX_SOURCES || self.sources.contains_key(&source) { source } else { OTHERS }
    }

    fn room(&self, source: u64) -> u64 {
        let used = self.sources.get(&self.key(source)).copied().unwrap_or(0);
        ANSWER_SOURCE.saturating_sub(used).min(ANSWER_NODE.saturating_sub(self.node))
    }

    fn charge(&mut self, source: u64, bytes: u64) {
        let key = self.key(source);
        let used = self.sources.entry(key).or_insert(0);
        *used = used.saturating_add(bytes);
        self.node = self.node.saturating_add(bytes);
    }
}

impl<J: Journal, P: Platform> Engine<J, P> {
    /// Bytes this node may still send in answers on `conn`: no limit on a
    /// connection it opened, what is left of the shares on one that came in.
    pub(crate) fn answer_room(&mut self, conn: ConnId) -> u64 {
        let Some(c) = self.conns.get(&conn) else {
            return 0;
        };
        if c.purpose != Purpose::Inbound {
            return u64::MAX;
        }
        let source = c.source;
        self.answers.roll(self.epoch);
        self.answers.room(source)
    }

    /// Counts `bytes` of answers sent on `conn` against the shares, if it came in.
    pub(crate) fn charge_answer(&mut self, conn: ConnId, bytes: u64) {
        if let Some(c) = self.conns.get(&conn).filter(|c| c.purpose == Purpose::Inbound) {
            let source = c.source;
            self.answers.roll(self.epoch);
            self.answers.charge(source, bytes);
        }
    }

    /// Notes an answer left out or cut short for want of share.
    pub(crate) fn refuse_answer(&mut self) {
        self.answers.refused = self.answers.refused.saturating_add(1);
    }

    /// Sends `frame` on `conn` as an answer if the shares leave room for it, and
    /// counts it; returns whether it went.
    pub(crate) fn answer(&mut self, conn: ConnId, frame: &Frame) -> bool {
        let n = u64::try_from(frame.to_bytes().len()).unwrap_or(u64::MAX);
        if n > self.answer_room(conn) {
            self.refuse_answer();
            return false;
        }
        self.charge_answer(conn, n);
        self.send(conn, frame);
        true
    }
}

#[cfg(test)]
mod tests {
    use super::{ANSWER_SOURCE, Answers, MAX_SOURCES};

    #[test]
    fn four_addresses_fill_the_node_and_many_share_one_count() {
        let mut a = Answers::default();
        a.roll(7);
        for s in [3, 5, 7, 9] {
            assert_eq!(a.room(s), ANSWER_SOURCE);
            a.charge(s, ANSWER_SOURCE);
            assert_eq!(a.room(s), 0);
        }
        assert_eq!(a.room(11), 0, "the node's share is used");
        a.roll(8);
        assert_eq!(a.room(3), ANSWER_SOURCE, "a new epoch");
        for s in 0..MAX_SOURCES as u64 {
            a.charge(2 * s + 101, 1);
        }
        a.charge(1_000_001, ANSWER_SOURCE);
        assert_eq!(a.room(1_000_003), 0, "addresses beyond the table share one count");
        assert_eq!(a.room(101), ANSWER_SOURCE - 1, "the ones counted keep theirs");
    }
}
