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

/// Bytes a newcomer takes for each identity it fills its watch with, measured on
/// the wire (n333-lab answers, 2026-12-05): a node joining one that held 3,000
/// identities received 92,565,781 bytes until it watched all 3,000, 30,855 an
/// identity (the address record, 30,110 bytes and mostly its signature, with the
/// leaf and framing; batch records come once in 2^20 epochs). Rounded up to
/// 31 KiB.
pub const JOIN_BYTES: u64 = 31 << 10;

/// Bytes the nodes that dial in from one network address may make this node
/// send in an epoch (program default): one whole copy of what this node holds,
/// [`JOIN_BYTES`] for each identity it watches, which is everything a newcomer
/// can take from it. Watching 3,000 (a PC): 95,232,000 bytes, so a newcomer
/// behind a router, which only dials, fills its watch from one node in one
/// epoch, as the lab's did in 21 s (the old 10 MiB took it 9 epochs, 50 hours
/// on the main network). Watching 300 (a board): 9,523,200 bytes, its whole
/// watch.
#[must_use]
pub const fn answer_source(watch: usize) -> u64 {
    JOIN_BYTES.saturating_mul(watch as u64)
}

/// Bytes all nodes that dial in may make this node send in an epoch (program
/// default): four addresses' shares, so a flood from one address leaves three
/// quarters for everybody else and four newcomers join in the same epoch. On the
/// main network's epoch of 333 minutes, at most about 19 KB a second at 3,000
/// and 1.9 KB at 300, and only while newcomers join: a node already full took
/// 1.4 MB an epoch in the lab.
#[must_use]
pub const fn answer_node(watch: usize) -> u64 {
    answer_source(watch).saturating_mul(4)
}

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

    fn room(&self, source: u64, watch: usize) -> u64 {
        let used = self.sources.get(&self.key(source)).copied().unwrap_or(0);
        answer_source(watch).saturating_sub(used).min(answer_node(watch).saturating_sub(self.node))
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
        self.answers.room(source, self.cfg.watch)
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
    use super::{Answers, MAX_SOURCES, answer_source};

    #[test]
    fn four_addresses_fill_the_node_and_many_share_one_count() {
        for watch in [300, 3_000] {
            let share = answer_source(watch);
            let mut a = Answers::default();
            a.roll(7);
            for s in [3, 5, 7, 9] {
                assert_eq!(a.room(s, watch), share);
                a.charge(s, share);
                assert_eq!(a.room(s, watch), 0);
            }
            assert_eq!(a.room(11, watch), 0, "the node's share is used");
            a.roll(8);
            assert_eq!(a.room(3, watch), share, "a new epoch");
            for s in 0..MAX_SOURCES as u64 {
                a.charge(2 * s + 101, 1);
            }
            a.charge(1_000_001, share);
            assert_eq!(a.room(1_000_003, watch), 0, "addresses beyond the table share one count");
            assert_eq!(a.room(101, watch), share - 1, "the ones counted keep theirs");
        }
    }

    #[test]
    fn one_address_can_take_a_whole_watch_of_the_measured_size() {
        // n333-lab answers, 2026-12-05: what newcomers received until full.
        assert!(answer_source(3_000) >= 92_565_781);
        assert!(answer_source(300) >= 300 * 30_855);
    }
}
