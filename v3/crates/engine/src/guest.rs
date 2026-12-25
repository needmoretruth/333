//! Names this node prays for without holding a key of theirs: their user keeps
//! the keys on a computer without a network, and brought this one a kit of
//! prayers made ahead (spec/offline.md, `n333_offline::kit`).
//!
//! Nothing of it is new to other nodes. A guest's address record and chain
//! values are taken here as they are from anybody, checked the same, and go out
//! with this node's own; what a guest cannot do is sign, so its key, its name
//! and its end stay with whoever holds the backup. A kit made before its name
//! changed its key or moved is refused at once: its values reach no anchor of
//! the new chain.

use crate::accept::Outcome;
use crate::check::Payer;
use crate::command::ConnId;
use crate::crossing::crossed_key;
use crate::engine::Engine;
use crate::journal::Journal;
use crate::local::Local;
use crate::platform::Platform;
use alloc::vec::Vec;
use n333_msg::{Address, Crossing, Item, open_canonical};
use n333_presence::Value;
use n333_roll::NONE;
use n333_wire::{Identity, Inception, Kind};

/// What this node holds of a name it prays for.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Guest {
    /// The epoch of the newest prayer brought.
    pub epoch: u64,
    /// Its chain value of the epoch after, which keys its tag (spec/stable.md 11.3).
    next: Option<Value>,
    /// The epoch its kit came to this node: its records go along with its prayers
    /// for that one and the next, however old they are.
    since: u64,
}

/// One epoch's prayer of a kit.
#[derive(Clone, Copy, Debug)]
pub struct Prayer<'a> {
    /// The name.
    pub id: Identity,
    /// The epoch of now.
    pub epoch: u64,
    /// The chain value of that epoch.
    pub value: Value,
    /// The one of the epoch after, while the kit has it.
    pub next: Option<Value>,
    /// The newest address record of an epoch not after this one.
    pub address: &'a [u8],
    /// Whether the kit came to this node now.
    pub fresh: bool,
}

/// Why a prayer of a kit was not taken.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Unprayed {
    /// Not now: another epoch, or this node knows its network not yet.
    Later,
    /// The name was ended for good.
    Retired,
    /// The name goes by another now.
    Moved,
    /// Not of the key the name has now: the kit was made before a change of it
    /// (or this node has not heard of the change the kit was made after).
    Key,
    /// Its records are no prayer of this network.
    Bad,
}

impl Unprayed {
    /// Its word in the local API.
    #[must_use]
    pub const fn word(self) -> &'static str {
        match self {
            Self::Later => "later",
            Self::Retired => "retired",
            Self::Moved => "moved",
            Self::Key => "key",
            Self::Bad => "bad",
        }
    }
}

impl<J: Journal, P: Platform> Engine<J, P> {
    /// Takes one epoch's prayer of a kit and sends it with this node's own.
    ///
    /// # Errors
    /// Why it was not taken; the name is prayed for no longer then, but for
    /// [`Unprayed::Later`].
    pub fn pray(&mut self, p: &Prayer<'_>) -> Result<(), Unprayed> {
        if p.epoch != self.epoch || self.began.is_none() || self.genesis.is_none() || !self.has_file {
            return Err(Unprayed::Later);
        }
        let first = self.guests.get(&p.id).is_none_or(|g| g.epoch != p.epoch);
        let since = self.guests.get(&p.id).map_or(p.epoch, |g| if p.fresh { p.epoch } else { g.since });
        if p.fresh {
            // It may have come under a new name: everybody is told of the move again.
            self.told.clear();
        }
        // Kept past K from here on, as this node's own are.
        self.guests.insert(p.id, Guest { epoch: p.epoch, next: p.next, since });
        if let Err(why) = self.guest_leaf(p) {
            if why != Unprayed::Later {
                self.let_go(&p.id);
            }
            return Err(why);
        }
        self.own_tags();
        if first {
            // Its holders are others than this node's own, and a push that went
            // out before goes again with it.
            self.plan_pushes();
        }
        Ok(())
    }

    fn guest_leaf(&mut self, p: &Prayer<'_>) -> Result<(), Unprayed> {
        let stated = self.watch.find(&p.id).map_or(NONE, |(_, m)| m.stated);
        let record = open_canonical::<Address>(p.address).map_err(|_| Unprayed::Bad)?;
        if record.body.document().is_none_or(|d| d.identity() != p.id) {
            return Err(Unprayed::Bad);
        }
        let told = self.why_not(&p.id);
        if let Some(why @ (Unprayed::Retired | Unprayed::Moved)) = told {
            return Err(why);
        }
        if (stated == NONE || u64::from(stated) < record.body.epoch)
            && let Outcome::Refused(_) = self.take_or_hold(Item { kind: Kind::Address.number(), bytes: p.address.to_vec() })
        {
            return Err(told.unwrap_or(Unprayed::Bad));
        }
        self.retry_pending();
        match self.check_value(Payer::Peer(p.id), &p.id, p.epoch, &p.value) {
            Ok(()) => {
                self.keep(&p.id, p.epoch, p.value);
                Ok(())
            }
            Err(Outcome::Pending) => Err(Unprayed::Later),
            Err(_) => Err(Unprayed::Key),
        }
    }

    /// What of `id`'s life since its document makes a kit of it no use.
    fn why_not(&self, id: &Identity) -> Option<Unprayed> {
        if self.is_retired(id) {
            Some(Unprayed::Retired)
        } else if self.name_now(id).is_some() {
            Some(Unprayed::Moved)
        } else {
            self.turns.contains_key(id).then_some(Unprayed::Key)
        }
    }

    /// Prays for `id` no longer.
    pub fn let_go(&mut self, id: &Identity) {
        if self.guests.remove(id).is_some() && self.local_index(id).is_none() {
            self.tags.forget_own(id);
        }
    }

    /// The names this node prays for without their keys, and the epoch of the
    /// newest prayer of each.
    pub fn guests(&self) -> impl Iterator<Item = (Identity, u64)> + '_ {
        self.guests.iter().map(|(id, g)| (*id, g.epoch))
    }

    /// The guests that have a prayer of the epoch of now and are not among this
    /// node's own names.
    pub(crate) fn praying_guests(&self) -> Vec<Identity> {
        self.guests.iter().filter(|(id, g)| g.epoch == self.epoch && self.local_index(id).is_none()).map(|(id, _)| *id).collect()
    }

    /// The guests whose tag this node says, and the value that keys it.
    pub(crate) fn guest_keys(&self) -> Vec<(Identity, Option<Value>)> {
        self.guests.iter().filter(|(_, g)| g.epoch == self.epoch).map(|(id, g)| (*id, g.next)).collect()
    }

    /// Whether the kit of `id` came to this node in this epoch or the one before.
    pub(crate) fn new_here(&self, id: &Identity) -> bool {
        self.guests.get(id).is_some_and(|g| g.since + 1 >= self.epoch)
    }

    /// The records of a guest that go out with its prayers while its kit is new
    /// here: what moved it to its key and name of now, and its address record.
    /// Others may have heard of none of it yet.
    pub(crate) fn guest_records(&self, id: &Identity, conn: ConnId) -> Option<Vec<Item>> {
        self.new_here(id).then_some(())?;
        let mut out = Vec::new();
        if self.takes_bridges(conn) {
            out.extend(self.held_crossing(id, self.takes_renames(conn)));
            out.extend(self.turns.get(id).and_then(|t| self.turn_item(t)));
        }
        let (_, e) = self.watch.find(id)?;
        if e.address_at != NONE {
            let bytes = self.journal.read(crate::journal::Log::Address, e.address_at)?;
            out.push(Item { kind: Kind::Address.number(), bytes });
        }
        Some(out)
    }

    /// The document of `id`: one of this node's own names, or one it watches.
    #[must_use]
    pub fn document(&self, id: &Identity) -> Option<Inception> {
        self.locals.iter().find(|l| l.id == *id).map(|l| l.inception).or_else(|| self.inception_of(id))
    }

    /// The records that made `id` what it is now, as far as this node holds them:
    /// its crossings, oldest first, each after the recovery of the name it left,
    /// and its own newest recovery. Whoever starts from its first document follows
    /// it to its key of now with them.
    #[must_use]
    pub fn life(&self, id: &Identity) -> Vec<Item> {
        let turn = |id: &Identity| self.turns.get(id).and_then(|t| self.turn_item(t));
        let mut out = Vec::new();
        for (new, c) in self.made_by(id).into_iter().rev() {
            out.extend(turn(&c.old));
            out.extend(self.held_crossing(&new, true));
        }
        out.extend(turn(id));
        out
    }

    /// Watches the names of `documents` without a prayer of theirs: a computer that
    /// never meets the network moves its names all the same (a move is of a name that
    /// is watched).
    pub fn watch_documents(&mut self, documents: &[Inception]) {
        for inc in documents {
            if self.watch.find(&inc.identity()).is_some() || self.is_retired(&inc.identity()) {
                continue;
            }
            let key = n333_msg::item_id(Kind::Address.number(), &inc.to_bytes());
            let _ = self.learn(inc, key, self.epoch);
        }
    }

    /// Takes a record the backup made on a computer without a network: a change of
    /// a key, a move to another name, an end. When it moves one of this node's own
    /// names whose key it no longer holds, the node goes on under the new name and
    /// signs nothing for it. Whether the record is held now.
    pub fn take_carried(&mut self, kind: u16, bytes: Vec<u8>) -> bool {
        let next = (kind == Kind::Crossing.number())
            .then(|| open_canonical::<Crossing>(&bytes).ok())
            .flatten()
            .and_then(|o| Some((o.body.document()?.identity(), o.body.next()?)));
        let taken = matches!(self.take_or_hold(Item { kind, bytes }), Outcome::Stored | Outcome::Known | Outcome::Pending);
        self.retry_pending();
        if let Some((old, doc)) = next.filter(|(old, doc)| taken && self.crossed_to(old, &doc.identity()))
            && let Some(i) = self.local_index(&old)
            && let Some(l) = self.locals.get(i)
        {
            let next = l.follow(doc);
            self.journal.put(&crossed_key(&old), &doc.to_bytes());
            self.rename_local(i, next);
        }
        taken
    }
}

impl Local {
    /// This identity under `next`, whoever made the document: with its key when
    /// what this process holds makes it ([`Self::reopen`]), else silent, for its
    /// key is somewhere else.
    pub(crate) fn follow(&self, next: Inception) -> Self {
        self.reopen(next).unwrap_or_else(|| Self::open_in(self.seed.clone(), next, next.suite().unwrap_or(self.suite), None))
    }
}
