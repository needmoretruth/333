//! Leaves: this node's own, pushed; the ones it lacks, pulled with only the
//! siblings it needs; and every leaf that arrives, counted by this node's own clock
//! (rule C1) and kept so others can pull it here.

use crate::accept::Outcome;
use crate::command::ConnId;
use crate::engine::Engine;
use crate::journal::{Journal, Log};
use crate::platform::Platform;
use alloc::vec::Vec;
use n333_crypto::Digest;
use n333_msg::{Answer, Leaf, Leaves, Pull, Want};
use n333_presence::{Proof, lower_needed, resume};
use n333_roll::{Entry, NONE};
use n333_rules::received_in_time;
use n333_wire::{Frame, Identity, Inception, Kind, MAX_FRAME, decode, encode};

/// The most identities one pull asks for (K of a PC fits).
const MAX_WANT: usize = 4096;

impl<J: Journal, P: Platform> Engine<J, P> {
    /// Checks that `leaf` and `path` prove `id`'s leaf of `epoch` under the root of
    /// its batch. `Err(Pending)` while the identity or the batch root is unknown.
    pub(crate) fn check_leaf(&self, id: &Identity, epoch: u64, leaf: Digest, path: &[Digest]) -> Result<(), Outcome> {
        let inc = self.inception_of(id).ok_or(Outcome::Pending)?;
        self.check_leaf_of(&inc, id, epoch, leaf, path)
    }

    /// [`Self::check_leaf`] with the identity's document already read.
    fn check_leaf_of(&self, inc: &Inception, id: &Identity, epoch: u64, leaf: Digest, path: &[Digest]) -> Result<(), Outcome> {
        let at = inc.leaf_at(epoch).ok_or(Outcome::Refused("epoch before the identity"))?;
        let root = if at.batch == 0 { inc.root } else { self.batches.get(&(*id, at.batch)).ok_or(Outcome::Pending)?.0 };
        let proof = Proof { index: at.index, leaf, path: path.to_vec() };
        if proof.proves(&root, u32::from(inc.height), at.index) { Ok(()) } else { Err(Outcome::Refused("presence proof does not prove")) }
    }

    /// Stores a checked leaf (once) and counts it if it came in time. Returns
    /// whether it made its identity present.
    fn keep(&mut self, id: &Identity, epoch: u64, leaf: Digest, path: Vec<Digest>) -> bool {
        let Some((_, e)) = self.watch.find(id) else {
            return false;
        };
        if e.slot(epoch).is_none() {
            let bytes = encode(&Leaf { identity: *id, epoch, leaf, path });
            if let Some(at) = self.journal.append(Log::Leaves(epoch), &bytes)
                && let Some(e) = self.watch.find_mut(id)
            {
                e.store(epoch, at);
            }
        }
        self.watch.count(id, epoch, self.epoch)
    }

    /// Whether this node already stored (so checked and counted) `id`'s leaf of
    /// `epoch`: another copy is not checked again.
    pub(crate) fn holds_leaf(&self, id: &Identity, epoch: u64) -> bool {
        self.watch.find(id).is_some_and(|(_, e)| e.slot(epoch).is_some())
    }

    /// The stored leaf of `e` for `epoch`.
    fn stored(&self, e: &Entry, epoch: u64) -> Option<Leaf> {
        let slot = e.slot(epoch)?;
        decode(&self.journal.read(Log::Leaves(epoch), slot.at)?).ok()
    }

    /// The local identities' leaves of the current epoch: stored and counted (a node
    /// running an identity counts it).
    pub(crate) fn own_leaves(&mut self) {
        let epoch = self.epoch;
        for local in 0..self.locals.len() {
            let (Some(id), Some(p)) = (self.locals.get(local).map(|l| l.id), self.prove_local(local, epoch)) else {
                continue;
            };
            self.keep(&id, epoch, p.leaf, p.path);
        }
    }

    /// Pushes the local identities' leaves of the current epoch whole, each read
    /// when the wire takes it (a node may run many identities).
    pub(crate) fn push_own(&mut self, conn: ConnId) {
        let ids: Vec<Identity> = self.locals.iter().map(|l| l.id).collect();
        self.queue_own(conn, ids);
    }

    /// The frames that push local identity `id`: its address record if it was
    /// signed this epoch or the last (the node pushed to samples the new key and
    /// may not have it yet; one read per re-sign), then its leaf of the epoch.
    pub(crate) fn own_frames(&self, id: &Identity) -> Vec<Vec<u8>> {
        let epoch = self.epoch;
        let Some((_, e)) = self.watch.find(id) else {
            return Vec::new();
        };
        let mut out = Vec::new();
        let fresh = (e.stated != NONE && u64::from(e.stated) + 1 >= epoch).then_some(e.address_at);
        if let Some(bytes) = fresh.and_then(|at| self.journal.read(Log::Address, at)) {
            let items = n333_msg::Items { items: alloc::vec![n333_msg::Item { kind: Kind::Address.number(), bytes }] };
            out.push(Frame::of(Kind::Items.number(), &items).to_bytes());
        }
        if let Some(l) = self.stored(e, epoch) {
            out.push(Frame::of(Kind::Leaf.number(), &l).to_bytes());
        }
        out
    }

    /// A pushed leaf: counted if it proves and came in time.
    pub(crate) fn on_leaf(&mut self, l: Leaf) -> bool {
        if received_in_time(l.epoch, self.epoch) && !self.holds_leaf(&l.identity, l.epoch) && self.check_leaf(&l.identity, l.epoch, l.leaf, &l.path).is_ok() {
            self.keep(&l.identity, l.epoch, l.leaf, l.path);
        }
        true
    }

    /// How many lower siblings of `e`'s leaf of `epoch` this node needs, given the
    /// path it holds (whether it holds one is in memory: the leaf is read only
    /// when the answer comes, `rebuild`).
    fn lower_wanted(&self, e: &Entry, epoch: u64) -> Option<u8> {
        let inc = self.inception_of(&e.id)?;
        let to = inc.leaf_at(epoch)?;
        let held = (e.last.at != NONE).then(|| u64::from(e.last.epoch)).and_then(|p| inc.leaf_at(p));
        let n = match held {
            Some(from) if from.batch == to.batch && from.index < to.index => lower_needed(from.index, to.index, u32::from(inc.height)),
            _ => u32::from(inc.height),
        };
        u8::try_from(n).ok()
    }

    /// The watched identities whose leaf of `epoch` this node lacks, of those
    /// `asks` takes.
    fn wants(&self, epoch: u64, asks: impl Fn(&Identity, u64) -> bool) -> Vec<Want> {
        let missing: Vec<&Entry> = self
            .watch
            .iter()
            .filter(|e| u64::from(e.since).saturating_sub(1) <= epoch && !e.present.get(self.watch.base(), epoch) && self.local_index(&e.id).is_none())
            .filter(|e| asks(&e.id, e.key))
            .take(MAX_WANT)
            .collect();
        missing.into_iter().filter_map(|e| Some(Want { identity: e.id, lower: self.lower_wanted(e, epoch)? })).collect()
    }

    /// Asks the peer on `conn` for the leaves of the open epochs this node lacks
    /// that it asks this peer for (`asks_peer`).
    pub(crate) fn send_pulls(&mut self, conn: ConnId) {
        let peer = self.conns.get(&conn).and_then(|c| Some((c.peer.as_ref().and_then(|h| h.identity).or_else(|| c.purpose.expected())?, c.addr)));
        let mut epochs = alloc::vec![self.epoch];
        if let Some(prev) = self.epoch.checked_sub(1) {
            epochs.push(prev);
        }
        for epoch in epochs {
            let want = self.wants(epoch, self.asks_peer(peer));
            if want.is_empty() {
                continue;
            }
            let ids = want.iter().map(|w| (w.identity, self.watch.find(&w.identity).map_or(NONE, |(_, e)| e.last.epoch))).collect();
            self.send(conn, &Frame::of(Kind::Pull.number(), &Pull { epoch, want }));
            if let Some(c) = self.conns.get_mut(&conn) {
                c.asked.push((epoch, ids));
            }
        }
    }

    /// Answers a pull with the leaves this node holds, each with the siblings asked
    /// for, in frames of at most half the frame limit.
    pub(crate) fn on_pull(&mut self, conn: ConnId, p: &Pull) -> bool {
        if p.want.len() > MAX_WANT {
            return false;
        }
        let mut answers = Vec::new();
        let mut size = 0usize;
        for (at, w) in (0u32..).zip(&p.want) {
            let Some(l) = self.watch.find(&w.identity).and_then(|(_, e)| self.stored(e, p.epoch)) else {
                continue;
            };
            if p.epoch == self.epoch && self.local_index(&w.identity).is_some() {
                self.took_leaf(conn);
            }
            let lower: Vec<Digest> = l.path.iter().take(usize::from(w.lower)).copied().collect();
            size += 40 + 32 * lower.len();
            answers.push(Answer { at, leaf: l.leaf, lower });
            if size > MAX_FRAME / 2 {
                self.send(conn, &Frame::of(Kind::Leaves.number(), &Leaves { epoch: p.epoch, answers: core::mem::take(&mut answers) }));
                size = 0;
            }
        }
        if !answers.is_empty() {
            self.send(conn, &Frame::of(Kind::Leaves.number(), &Leaves { epoch: p.epoch, answers }));
        }
        true
    }

    /// Leaves answering this node's pull: each rebuilt from the path it holds,
    /// checked to the root and counted if in time.
    pub(crate) fn on_leaves(&mut self, conn: ConnId, l: Leaves) -> bool {
        let Some(ids) = self.conns.get(&conn).and_then(|c| c.asked.iter().find(|(e, _)| *e == l.epoch)).map(|(_, ids)| ids.clone()) else {
            return false;
        };
        if !received_in_time(l.epoch, self.epoch) {
            return true;
        }
        for a in l.answers {
            let Some((id, base)) = usize::try_from(a.at).ok().and_then(|i| ids.get(i)).copied() else {
                return false;
            };
            let Some(inc) = (!self.holds_leaf(&id, l.epoch)).then(|| self.inception_of(&id)).flatten() else {
                continue;
            };
            if let Some(path) = self.rebuild(&inc, &id, l.epoch, a.leaf, &a.lower, base)
                && self.check_leaf_of(&inc, &id, l.epoch, a.leaf, &path).is_ok()
            {
                self.keep(&id, l.epoch, a.leaf, path);
            }
        }
        true
    }

    /// The whole path of `id`'s leaf of `epoch` from the `lower` siblings sent and
    /// the path of epoch `base` this node held when it asked.
    fn rebuild(&self, inc: &Inception, id: &Identity, epoch: u64, leaf: Digest, lower: &[Digest], base: u32) -> Option<Vec<Digest>> {
        if lower.len() == usize::from(inc.height) {
            return Some(lower.to_vec());
        }
        let (_, e) = self.watch.find(id)?;
        let last = u64::from(base);
        let old = self.stored(e, last)?;
        let (from, to) = (inc.leaf_at(last)?, inc.leaf_at(epoch)?);
        if from.batch != to.batch {
            return None;
        }
        let held = Proof { index: from.index, leaf: old.leaf, path: old.path };
        resume(&held, to.index, leaf, lower).map(|p| p.path)
    }
}
