//! What the runtime may change while the node runs, and what it counts for
//! `333-nano status` beyond the protocol's own numbers.

use crate::command::{ConnId, Event};
use crate::conn::Purpose;
use crate::engine::Engine;
use crate::journal::Journal;
use crate::platform::Platform;
use alloc::collections::BTreeSet;
use alloc::string::String;
use alloc::vec::Vec;
use n333_wire::Identity;

/// The most peers [`Took`] remembers in one epoch (a bound on memory; more than
/// this many takers is shown as this many).
const MAX_TAKERS: usize = 4096;

/// The peers that took a local identity's leaf from this node in one epoch: by a
/// push to them or by their pull answered here. It is what the user asks first
/// ("does anybody see me?"); no rule reads it.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct Took {
    epoch: u64,
    peers: BTreeSet<Identity>,
    /// How many took one in the epoch before `epoch`.
    before: usize,
    /// When the first of them took it (unix seconds).
    first: Option<u64>,
}

/// The connections of the current epoch by errand (logged as the epoch ends,
/// [`crate::Event::Connections`]): what a node's traffic is made of beside its
/// frames. No rule reads it.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct Opened {
    pub push: u32,
    pub reconcile: u32,
    pub ask: u32,
    pub find: u32,
    pub other: u32,
    pub inbound: u32,
}

impl Opened {
    /// Counts a connection opened for `p`.
    pub(crate) fn note(&mut self, p: &Purpose) {
        let n = match p {
            Purpose::Push(_) => &mut self.push,
            Purpose::Reconcile(_) => &mut self.reconcile,
            Purpose::Ask(_) => &mut self.ask,
            Purpose::Find { .. } => &mut self.find,
            Purpose::Inbound => &mut self.inbound,
            Purpose::Join | Purpose::First { .. } => &mut self.other,
        };
        *n = n.saturating_add(1);
    }

    /// The log line of epoch `epoch`.
    pub(crate) const fn event(&self, epoch: u64) -> Event {
        let Self { push, reconcile, ask, find, other, inbound } = *self;
        Event::Connections { epoch, push, reconcile, ask, find, other, inbound }
    }
}

impl<J: Journal, P: Platform> Engine<J, P> {
    /// Notes that the peer on `conn` was handed a local identity's leaf.
    pub(crate) fn took_leaf(&mut self, conn: ConnId) {
        let Some(peer) = self.conns.get(&conn).and_then(|c| c.peer.as_ref()).and_then(|h| h.identity) else {
            return;
        };
        if self.took.epoch != self.epoch {
            let (_, before) = self.took_counts();
            self.took = Took { epoch: self.epoch, peers: BTreeSet::new(), before, first: None };
        }
        self.took.first.get_or_insert(self.now);
        if self.took.peers.len() < MAX_TAKERS {
            self.took.peers.insert(peer);
        }
    }

    /// How many peers took a local identity's leaf in the current epoch so far,
    /// and in the epoch before (the whole count, while the current one fills).
    #[must_use]
    pub fn took_counts(&self) -> (usize, usize) {
        if self.took.epoch == self.epoch {
            (self.took.peers.len(), self.took.before)
        } else if self.took.epoch + 1 == self.epoch {
            (0, self.took.peers.len())
        } else {
            (0, 0)
        }
    }

    /// The epoch the node is in.
    #[must_use]
    pub const fn epoch(&self) -> u64 {
        self.epoch
    }

    /// The epochs of the last 333 a local identity is counted present in, oldest
    /// first: when this node prayed, for a node that kept no record of it yet.
    #[must_use]
    pub fn own_present(&self) -> Vec<u64> {
        let base = self.watch.base();
        let own = |e: u64| self.watch.iter().any(|w| self.local_index(&w.id).is_some() && w.present.get(base, e));
        (base.saturating_sub(n333_rules::ATTENDANCE_WINDOW - 1)..=base).filter(|e| own(*e)).collect()
    }

    /// Whether `id` took a local identity's leaf in the current epoch.
    pub(crate) fn has_taken(&self, id: &Identity) -> bool {
        self.took.epoch == self.epoch && self.took.peers.contains(id)
    }

    /// When the first peer took a local identity's leaf in the current epoch.
    pub(crate) fn took_at(&self) -> Option<u64> {
        self.took.first.filter(|_| self.took.epoch == self.epoch)
    }

    /// Changes the address others dial. A Tor transport learns its onion address
    /// only after the node started; until then the node signs no address record
    /// ([`crate::Config::address_later`]). The next tick signs one with it, unless
    /// a record of this epoch already states another address: one record an
    /// epoch, so the new address takes over at the next epoch.
    pub fn set_listen(&mut self, listen: Option<String>) {
        self.cfg.listen = listen;
    }

    /// The address the first local identity's record of this epoch states, if it
    /// is not the one this node states now.
    pub(crate) fn stated_before(&self) -> Option<Option<String>> {
        let id = self.locals.first()?.id;
        let (_, m) = self.watch.find(&id)?;
        let stated = self.own_addr.get(&id)?;
        (m.stated != n333_roll::NONE && u64::from(m.stated) >= self.epoch && *stated != self.stated_addr(0)).then(|| stated.clone())
    }

    /// The address others dial, as this node states it.
    #[must_use]
    pub fn listen(&self) -> Option<&str> {
        self.cfg.listen.as_deref()
    }
}
