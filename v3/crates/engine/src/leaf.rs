//! Leaves: this node's own, pushed; the ones it lacks, pulled; and every leaf that
//! arrives, checked against the value held (or the anchor), counted by this
//! node's own clock (rule C1) and kept so others can pull it here.
//!
//! A leaf is one chain value. Of each watched identity this node holds only the
//! newest value it checked: the next one is one hash from it, and a pull of an
//! epoch it counted is answered by hashing it down.

use crate::check::FREE_STEPS;
use crate::command::ConnId;
use crate::conn::Asked;
use crate::engine::Engine;
use crate::journal::{Journal, Log};
use crate::platform::Platform;
use alloc::collections::BTreeSet;
use alloc::vec::Vec;
use core::net::SocketAddr;
use n333_msg::{Answer, Leaf, Leaves, Pull, Told};
use n333_presence::{Tweak, Value, position};
use n333_roll::{Entry, NONE};
use n333_rules::{epoch_start, received_in_time};
use n333_wire::{Frame, Identity, Kind, MAX_FRAME, encode};

/// The most identities one pull asks for (K of a PC fits).
const MAX_WANT: usize = 4096;

/// The most identities one reference of a pull is answered for. Two that share
/// a reference turn up about once in 10^18 pairs, or for 2^60 hashes of work.
const MAX_NAMED: usize = 4;

/// Seconds a pull stays in flight at most: until its answer comes back (or this
/// long, for a peer that never answers), an identity asked of a peer is not
/// asked of the same peer on another connection, so the connections two
/// nodes open in quick succession (push, reconcile, ask, the peer's own) do not
/// each pull the same leaves before the first answer is back. In the
/// 1,000-identity lab every leaf was pulled three or four times an epoch before
/// this. Other peers are asked as before: a peer that takes pulls and never
/// answers holds back nothing it was not asked.
const PULL_WAIT: u64 = 5;

/// Seconds into an epoch before a node pulls leaves of it, at most a sixteenth
/// of the epoch (when asking for missing leaves begins, `gather`; a longer wait
/// spent those first questions on connections that could not pull yet, and
/// newcomers were counted later in the lab): until then the nodes' clocks may not all have turned and the
/// leaves are still being pushed, so a pull finds nothing or what a push
/// brings anyway. A leaf counts in its epoch or the next, so the wait never
/// changes a count. A node that did not run at the epoch's start (it started,
/// or came back, during it) pulls at once.
const PULL_GRACE: u64 = 4;

/// The most bytes one answer of a Leaves frame takes (a varint place and a
/// 32-byte value), and its head (the length prefix, kind, epoch, count, with
/// room to spare): what a pull's answer is sized by.
const ANSWER_BYTES: u64 = 40;
const LEAVES_HEAD: u64 = 32;

impl<J: Journal, P: Platform> Engine<J, P> {
    /// Stores a checked value (once an epoch), holds it if it is the newest, and
    /// counts it if it came in time. Returns whether it made its identity present.
    pub(crate) fn keep(&mut self, id: &Identity, epoch: u64, value: Value) -> bool {
        if self.watch.find(id).is_none() {
            return false;
        }
        if !self.holds_leaf(id, epoch) {
            let bytes = encode(&Leaf { identity: *id, epoch, value });
            self.journal.append(Log::Leaves(epoch), &bytes);
        }
        if let Some(e) = self.watch.find_mut(id) {
            e.hold(epoch, value);
        }
        self.check_tags(id, epoch, &value);
        self.watch.count(id, epoch, self.epoch)
    }

    /// Whether this node already counted `id` present in `epoch`: another copy
    /// of that leaf is not checked again.
    pub(crate) fn holds_leaf(&self, id: &Identity, epoch: u64) -> bool {
        self.watch.find(id).is_some_and(|(_, e)| e.present.get(self.watch.base(), epoch))
    }

    /// `e`'s value of `epoch`, if this node counted it then and holds a value of
    /// that epoch or a little later in the same batch (hashed down to it).
    fn value_of(&self, e: &Entry, epoch: u64) -> Option<Value> {
        let (held_epoch, held) = e.held()?;
        if held_epoch == epoch {
            return Some(held);
        }
        if held_epoch < epoch || !e.present.get(self.watch.base(), epoch) {
            return None;
        }
        let inc = self.inception_of(&e.id)?;
        let (from, to) = (inc.leaf_at(held_epoch)?, inc.leaf_at(epoch)?);
        let steps = from.index.checked_sub(to.index)?;
        let (key, .., suite) = self.chain_start(&e.id, &inc, epoch).ok()?;
        (from.batch == to.batch && steps <= FREE_STEPS).then(|| Tweak::in_suite(suite, &key, to.batch).walk(held, position(from.index), position(to.index)))
    }

    /// Local identity `local`'s chain value of `epoch`, from the stored
    /// checkpoints of its batch.
    pub(crate) fn own_value(&self, local: usize, epoch: u64) -> Option<Value> {
        let l = self.locals.get(local)?;
        let at = l.inception.leaf_at(epoch)?;
        let stored = self.journal.get(&crate::local::Local::chain_key(&l.id, at.batch))?;
        l.value(epoch, &stored)
    }

    /// The local identities' leaves of the current epoch: stored and counted (a node
    /// running an identity counts it). One whose checkpoints are lost or broken is
    /// revealed once they are made again ([`Self::remake_chain`]).
    pub(crate) fn own_leaves(&mut self) {
        let epoch = self.epoch;
        let live: Vec<usize> = (0..self.locals.len()).filter(|l| self.live(*l)).collect();
        for local in live {
            let (Some(id), Some(at)) = (self.locals.get(local).map(|l| l.id), self.locals.get(local).and_then(|l| l.inception.leaf_at(epoch))) else {
                continue;
            };
            match self.own_value(local, epoch).filter(|v| self.is_own(local, epoch, v)) {
                Some(value) => drop(self.keep(&id, epoch, value)),
                None => self.remake_chain(local, at.batch),
            }
        }
        self.own_tags();
    }

    /// Reveals the leaf of the current epoch of local identity `id`, whose chain
    /// was made again.
    pub(crate) fn reveal(&mut self, id: &Identity) {
        let epoch = self.epoch;
        if let Some(value) = self.local_index(id).filter(|l| self.live(*l)).and_then(|l| self.own_value(l, epoch)) {
            self.keep(id, epoch, value);
        }
    }

    /// Whether `value`, read from storage, is local identity `local`'s of
    /// `epoch`: checked as another node will check it, so that a broken file is
    /// seen here and not in every other node's refusal.
    fn is_own(&self, local: usize, epoch: u64, value: &Value) -> bool {
        let Some(l) = self.locals.get(local) else { return false };
        let Some((_, e)) = self.watch.find(&l.id) else { return true };
        let Some(at) = l.inception.leaf_at(epoch) else { return false };
        let held = e.held().and_then(|(he, hv)| Some((l.inception.leaf_at(he)?, hv))).filter(|(h, _)| h.batch == at.batch);
        let Some((base, from)) = held.map(|(h, v)| (v, position(h.index))).or_else(|| Some((self.own_anchor(local, at.batch)?, 0))) else {
            return true;
        };
        let (tweak, p) = (Tweak::in_suite(l.suite(), l.public(), at.batch), position(at.index));
        if p >= from { tweak.walk(*value, p, from) == base } else { tweak.walk(base, from, p) == *value }
    }

    /// The anchor the network holds for batch `batch` of local identity `local`.
    pub(crate) fn own_anchor(&self, local: usize, batch: u32) -> Option<Value> {
        let l = self.locals.get(local)?;
        let (_, first, anchor, _) = self.chain_start(&l.id, &l.inception, self.epoch).ok()?;
        if batch == first { Some(anchor) } else { self.batches.get(&(l.id, batch)).map(|b| b.0) }
    }

    /// Pushes the local identities' leaves of the current epoch, each made when
    /// the wire takes it (a node may run many identities).
    pub(crate) fn push_own(&mut self, conn: ConnId) {
        let mut ids: Vec<Identity> = self.locals.iter().map(|l| l.id).collect();
        ids.extend(self.praying_guests());
        self.queue_own(conn, ids);
    }

    /// The frames that push local identity `id`: its rotation or retirement, its
    /// address record and its where record if they were made this epoch or the last (the node
    /// pushed to samples the new key and may not have it yet; one read per
    /// re-sign), then its leaf of the epoch and its tag (to a peer on `conn` that
    /// takes tags).
    pub(crate) fn own_frames(&self, conn: ConnId, id: &Identity) -> Vec<Vec<u8>> {
        let epoch = self.epoch;
        let mut out = Vec::new();
        let items = |item| Frame::of(Kind::Items.number(), &n333_msg::Items { items: alloc::vec![item] }).to_bytes();
        let bridges = self.takes_bridges(conn);
        let carried = self.guest_records(id, conn);
        let new_here = carried.is_some();
        out.extend(carried.into_iter().flatten().map(items));
        if let Some(rotation) = self.fresh_rotation(id, self.takes_renames(conn)).filter(|_| bridges && !new_here) {
            out.push(items(rotation));
        }
        let Some((_, e)) = self.watch.find(id) else {
            return out;
        };
        let fresh = (!new_here && e.stated != NONE && u64::from(e.stated) + 1 >= epoch).then_some(e.address_at);
        if let Some(bytes) = fresh.and_then(|at| self.journal.read(Log::Address, at)) {
            out.push(items(n333_msg::Item { kind: Kind::Address.number(), bytes }));
        }
        if let Some(item) = self.where_item(id, epoch.saturating_sub(1)) {
            out.push(items(item));
        }
        if let Some(value) = self.value_of(e, epoch) {
            out.push(Frame::of(Kind::Leaf.number(), &Leaf { identity: *id, epoch, value }).to_bytes());
            out.extend(self.own_tag_frame(conn, id));
        }
        out
    }

    /// A pushed leaf: counted if it checks and came in time (the window is looked
    /// at first, so a stale leaf costs no hashing).
    pub(crate) fn on_leaf(&mut self, conn: ConnId, l: Leaf) -> bool {
        if received_in_time(l.epoch, self.epoch) && !self.holds_leaf(&l.identity, l.epoch) {
            let payer = self.payer(conn);
            if self.check_value(payer, &l.identity, l.epoch, &l.value).is_ok() {
                self.keep(&l.identity, l.epoch, l.value);
            }
        }
        true
    }

    /// The watched identities whose leaf of `epoch` this node lacks, of those
    /// `asks` takes.
    fn wants(&self, epoch: u64, peer: Option<Identity>, asks: impl Fn(&Identity, u64) -> bool) -> Vec<Identity> {
        let in_flight: BTreeSet<Identity> = self
            .conns
            .values()
            .filter(|c| peer.is_some() && c.peer_identity() == peer)
            .flat_map(|c| c.asked.iter().filter(|a| a.epoch == epoch && !a.answered && self.now < a.at.saturating_add(PULL_WAIT)))
            .flat_map(|a| a.ids.iter().copied())
            .collect();
        self.watch
            .iter()
            .filter(|e| u64::from(e.since).saturating_sub(1) <= epoch && !e.present.get(self.watch.base(), epoch) && self.local_index(&e.id).is_none())
            .filter(|e| !in_flight.contains(&e.id) && asks(&e.id, e.key))
            .take(MAX_WANT)
            .map(|e| e.id)
            .collect()
    }

    /// Asks the peer on `conn` for the leaves of the open epochs this node lacks
    /// that it asks this peer for (`asks_peer`).
    pub(crate) fn send_pulls(&mut self, conn: ConnId) {
        let peer = self.conns.get(&conn).and_then(|c| Some((c.peer_identity()?, c.addr)));
        let due = self.pulls_from();
        let mut epochs = Vec::new();
        if self.now >= due {
            epochs.push(self.epoch);
        } else if let Some(c) = self.conns.get_mut(&conn) {
            c.pull_due = due;
        }
        if let Some(prev) = self.epoch.checked_sub(1) {
            epochs.push(prev);
        }
        self.pull_epochs(conn, peer, &epochs);
    }

    /// Pulls on `conn` the leaves of `epochs` this node lacks and asks `peer` for.
    fn pull_epochs(&mut self, conn: ConnId, peer: Option<(Identity, Option<SocketAddr>)>, epochs: &[u64]) {
        for &epoch in epochs {
            let want = self.wants(epoch, peer.map(|(id, _)| id), self.asks_peer(peer));
            if want.is_empty() {
                continue;
            }
            let refs = want.iter().map(Identity::reference).collect();
            // On a connection that came in, a pull counts against the shares too.
            if !self.answer(conn, &Frame::of(Kind::Pull.number(), &Pull { epoch, want: refs })) {
                continue;
            }
            if let Some(c) = self.conns.get_mut(&conn) {
                // Answers to pulls of closed epochs count for nothing: a long
                // connection keeps only the pulls of the open ones.
                c.asked.retain(|a| a.epoch.saturating_add(1) >= epoch);
                c.asked.push(Asked { epoch, ids: want, at: self.now, answered: false });
            }
        }
    }

    /// When this node pulls leaves of the current epoch from ([`PULL_GRACE`]).
    fn pulls_from(&self) -> u64 {
        if self.ran_from > self.epoch {
            return 0;
        }
        let net = u64::from(self.cfg.net);
        epoch_start(self.epoch, self.cfg.net).saturating_add(PULL_GRACE.min(net / 16))
    }

    /// Sends the pulls of the current epoch held back at its start, on the
    /// connections still open.
    pub(crate) fn due_pulls(&mut self) {
        let now = self.now;
        let due: Vec<ConnId> = self.conns.iter().filter(|(_, c)| c.pull_due != 0 && c.pull_due <= now).map(|(id, _)| *id).collect();
        for conn in due {
            let peer = self.conns.get_mut(&conn).and_then(|c| {
                c.pull_due = 0;
                Some((c.peer_identity()?, c.addr))
            });
            self.pull_epochs(conn, peer, &[self.epoch]);
        }
    }

    /// Answers a pull with the leaves this node holds, in frames of at most half
    /// the frame limit. A reference that names more than one identity here gets
    /// an answer for each (at most [`MAX_NAMED`]): the asker keeps the one that
    /// checks against the identity it meant.
    pub(crate) fn on_pull(&mut self, conn: ConnId, p: &Pull) -> bool {
        if p.want.len() > MAX_WANT {
            return false;
        }
        // Within the shares of a connection that came in: an answer is at most
        // ANSWER_BYTES, so the shares hold that many (the rest the asker asks
        // elsewhere, after the empty frame at the end).
        let room = self.answer_room(conn);
        let most = usize::try_from(room.saturating_sub(LEAVES_HEAD) / ANSWER_BYTES).unwrap_or(usize::MAX);
        let (mut answers, mut found, mut sent) = (Vec::new(), Vec::new(), 0usize);
        // The tags of what it names, for a peer that takes them (spec/stable.md 11).
        let (tags, mut told) = (self.tags_to(conn), Vec::new());
        for (at, reference) in (0u32..).zip(&p.want) {
            if sent + answers.len() >= most {
                self.refuse_answer();
                break;
            }
            found.clear();
            // A node that does not relay answers for its own identities alone.
            let named = self.watch.named_by(reference).filter(|e| self.cfg.relay || self.local_index(&e.id).is_some());
            found.extend(named.take(MAX_NAMED).filter_map(|e| Some((e.id, self.value_of(e, p.epoch)?))));
            for &(id, value) in &found {
                if p.epoch == self.epoch && self.local_index(&id).is_some() {
                    self.took_leaf(conn);
                }
                answers.push(Answer { at, value });
                if tags {
                    told.extend(self.tags_of(&id, p.epoch).into_iter().map(|said| Told { at, said }));
                }
            }
            if answers.len() * 40 > MAX_FRAME / 2 {
                sent += answers.len();
                self.send_leaves(conn, &Leaves { epoch: p.epoch, answers: core::mem::take(&mut answers) });
            }
        }
        // The tags go before the last frame, so the asker has them when it is done.
        self.send_tags(conn, p.epoch, told);
        // Always one frame at the end, empty when this node holds none: the asker
        // then knows the pull is done and may ask again elsewhere at once.
        self.send_leaves(conn, &Leaves { epoch: p.epoch, answers });
        true
    }

    /// Sends a Leaves frame and counts it against the shares (`crate::answer`);
    /// `on_pull` sized it to fit.
    fn send_leaves(&mut self, conn: ConnId, l: &Leaves) {
        let f = Frame::of(Kind::Leaves.number(), l);
        self.charge_answer(conn, u64::try_from(f.to_bytes().len()).unwrap_or(u64::MAX));
        self.send(conn, &f);
    }

    /// Leaves answering this node's pull: each checked against the identity this
    /// node named at its place, and counted if in time (of several answers at one
    /// place, the one that checks). A Leaves frame does not say which pull of its
    /// epoch on the connection it answers, so each answer is tried at its place
    /// in each of them (one, nearly always).
    pub(crate) fn on_leaves(&mut self, conn: ConnId, l: Leaves) -> bool {
        let Some(c) = self.conns.get_mut(&conn) else {
            return false;
        };
        if let Some(a) = c.asked.iter_mut().find(|a| a.epoch == l.epoch && !a.answered) {
            a.answered = true;
        }
        let lists: Vec<Vec<Identity>> = c.asked.iter().filter(|a| a.epoch == l.epoch).map(|a| a.ids.clone()).collect();
        if lists.is_empty() {
            return false;
        }
        if !received_in_time(l.epoch, self.epoch) {
            self.errand_done(conn);
            return true;
        }
        let payer = self.payer(conn);
        for a in l.answers {
            let at = usize::try_from(a.at).unwrap_or(usize::MAX);
            let named: Vec<Identity> = lists.iter().filter_map(|ids| ids.get(at).copied()).collect();
            if named.is_empty() {
                return false;
            }
            for id in named {
                if !self.holds_leaf(&id, l.epoch) && self.check_value(payer, &id, l.epoch, &a.value).is_ok() {
                    self.keep(&id, l.epoch, a.value);
                    break;
                }
            }
        }
        self.errand_done(conn);
        true
    }
}
