//! How an identity moves to a new key: the newest recovery or retirement of
//! each identity a node holds, and what changes when it takes one
//! (spec/stable.md 12.5). A crossing makes a new name instead (`crate::cross`).
//!
//! A node keeps the newest record of each identity ([`Turn::rank`]) in memory
//! as a [`Turn`], on disk as the exact bytes. From the moment it takes one it
//! checks the identity's records and leaves against the new key and chain only,
//! so a thief who copied the old seed signs and reveals nothing it takes; what
//! it counted before stays counted. A retired identity leaves the watch table
//! and stays retired: its later records are refused.

use crate::accept::Outcome;
use crate::command::Event;
use crate::engine::Engine;
use crate::journal::{Journal, Log};
use crate::platform::Platform;
use alloc::vec::Vec;
use n333_crypto::{Digest, PublicKey, Suite, domain};
use n333_msg::{Address, Item, open_signed};
use n333_roll::NONE;
use n333_wire::{Identity, Inception, Kind, Signed};

/// The newest recovery or retirement this node took of one identity.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Turn {
    /// The epoch it was made in: leaves of earlier epochs are refused.
    pub epoch: u64,
    /// The new key, the batch whose anchor the record carries, and that anchor;
    /// `None`: retired.
    pub head: Option<(PublicKey, u32, Digest)>,
    /// Where the record is stored, and its item id.
    pub at: u32,
    pub item: u64,
    /// The identity's sample key when it was taken: where reconciliation offers
    /// a retirement once the identity left the watch table.
    pub key: u64,
    /// The suite the new key signs in and the chain hashes in.
    pub suite: Suite,
    /// The key generation the recovery moved to.
    pub generation: u8,
    /// The bridges the identity holds from now on: they sign its next
    /// crossing.
    pub bridges: [Digest; 2],
}

impl Turn {
    /// Its rank among the records of its identity: a retirement above all,
    /// then the later generation. The epoch a recovery was made in does not
    /// count (its bridges do not sign it), so of two records of one rank the
    /// first taken stays.
    pub(crate) const fn rank(&self) -> (bool, u8) {
        (self.head.is_none(), self.generation)
    }
}

impl<J: Journal, P: Platform> Engine<J, P> {
    /// The key `id`'s records are signed with now and the suite it signs in:
    /// its newest turn's, or its document's in the suite the document names;
    /// `None` once it is retired. The suite comes
    /// with the key because whoever breaks one scheme's hash forges its
    /// signatures under any key bytes: a record signed in another scheme than
    /// its key's says nothing (spec/stable.md 12.3).
    pub(crate) fn signing_key(&self, id: &Identity, inc: &Inception) -> Option<(PublicKey, Suite)> {
        self.turns.get(id).map_or(inc.suite().map(|s| (inc.key, s)), |t| t.head.map(|h| (h.0, t.suite)))
    }

    /// The chain `id`'s leaf of `epoch` is checked on: the key that tweaks it,
    /// and the first batch with its anchor (later batches come in batch
    /// records). Refused for a retired identity and before its turn.
    /// The suite comes too: from the switch on, a chain of any other suite is
    /// refused (spec/stable.md 12).
    pub(crate) fn chain_start(&self, id: &Identity, inc: &Inception, epoch: u64) -> Result<(PublicKey, u32, Digest, Suite), Outcome> {
        let (key, batch, anchor, suite) = match self.turns.get(id) {
            None => (inc.key, 0, inc.anchor, inc.suite().ok_or(Outcome::Refused("a suite this build does not know"))?),
            Some(Turn { head: None, .. }) => return Err(Outcome::Refused("retired")),
            Some(t) if epoch < t.epoch => return Err(Outcome::Refused("before the rotation")),
            Some(Turn { head: Some((k, b, a)), suite, .. }) => (*k, *b, *a, *suite),
        };
        if self.cfg.switch.is_some_and(|s| epoch >= s.epoch && suite != s.suite) {
            return Err(Outcome::Refused("a chain of a retired suite"));
        }
        Ok((key, batch, anchor, suite))
    }

    /// Whether local identity `local` signs and reveals for its identity: its
    /// key is the identity's key now. A node that still runs the seed a
    /// recovery moved away from (or a retired identity) stays quiet.
    pub(crate) fn live(&self, local: usize) -> bool {
        self.locals.get(local).is_some_and(|l| match self.turns.get(&l.id) {
            None => *l.public() == l.inception.key,
            Some(t) => t.head.is_some_and(|h| h.0 == *l.public()),
        })
    }

    /// Takes a checked turn of `id` stored at `at`, unless it does not
    /// outrank the one held.
    pub(crate) fn take_turn(&mut self, id: Identity, turn: Turn, bytes: &[u8]) -> Outcome {
        if self.turns.get(&id).is_some_and(|t| turn.rank() <= t.rank()) {
            return Outcome::Known;
        }
        let Some(at) = self.journal.append(Log::Rotation, bytes) else {
            return Outcome::Refused("storage");
        };
        self.turn_to(id, Turn { at, ..turn });
        Outcome::Stored
    }

    /// The generation of `id`'s key now: its newest recovery's, else its
    /// document's (0 but for a document a crossing made after a recovery).
    #[must_use]
    pub fn generation(&self, id: &Identity) -> u8 {
        self.turns.get(id).map_or_else(|| self.inception_of(id).map_or(0, |d| d.generation()), |t| t.generation)
    }

    /// Moves `id` to `t`: from now on only the new key and chain count, and a
    /// retired identity leaves the table.
    pub(crate) fn turn_to(&mut self, id: Identity, mut t: Turn) {
        t.key = self.watch.find(&id).map_or_else(|| self.turns.get(&id).map_or(0, |h| h.key), |(_, m)| m.key);
        self.hold_turn(id, t);
        self.batches.retain(|(i, _), _| *i != id);
        self.log(Event::Rotated { identity: id, retired: t.head.is_none() });
        let Some((key, ..)) = t.head else {
            if let Some(e) = self.watch.remove(&id) {
                self.forget_entry(&e);
            }
            return;
        };
        let keeps = self.address_signed_by(&id, &key, t.suite);
        if let Some(m) = self.watch.find_mut(&id) {
            // The value held is of the old chain; the node signs with the new key.
            m.value_epoch = NONE;
            m.owner = crate::nodes::owner_of(&key);
            if !keeps {
                m.stated = NONE;
            }
        }
        if !keeps {
            self.reachable.remove(&id);
            self.keys.remove(&id);
            self.own_addr.remove(&id);
            self.own_key.remove(&id);
        }
        self.refresh_kin();
    }

    /// Whether the address record held of `id` is signed by `key`.
    fn address_signed_by(&mut self, id: &Identity, key: &PublicKey, suite: Suite) -> bool {
        let Some(bytes) = self.watch.find(id).filter(|(_, m)| m.stated != NONE).and_then(|(_, m)| self.journal.read(Log::Address, m.address_at)) else {
            return false;
        };
        open_signed::<Address>(&bytes).is_ok_and(|o| self.signed_by(key, suite, domain::REC_ADDR, &o.signed) == Some(true))
    }

    /// Checks an address record's signature against `id`'s key now. For one
    /// not `watched` yet, a waiting recovery's key may sign it
    /// instead: the record then comes back, to be taken once the address made
    /// it watched.
    pub(crate) fn check_address(&mut self, id: &Identity, inc: &Inception, signed: &Signed, watched: bool) -> Result<Vec<Item>, Outcome> {
        let Some((signer, suite)) = self.signing_key(id, inc) else {
            return Err(Outcome::Refused("retired"));
        };
        match self.signed_by(&signer, suite, domain::REC_ADDR, signed) {
            None => Err(Outcome::Pending),
            Some(true) => Ok(Vec::new()),
            Some(false) => match (!watched).then(|| self.pending_rotation(id, signed)).flatten() {
                Some(chain) => Ok(chain),
                None => Err(Outcome::Refused("address signature")),
            },
        }
    }

    /// For an identity this node does not watch yet whose address record does
    /// not check against its document: the waiting recovery that moves it to
    /// the key that signed `address`. The recovery waits for the address
    /// (which carries the sample key) and the address for the recovery (which
    /// carries the key).
    pub(crate) fn pending_rotation(&mut self, id: &Identity, address: &Signed) -> Option<Vec<Item>> {
        for (item, _, (key, suite)) in self.pending_recoveries(id) {
            if self.signed_by(&key, suite, domain::REC_ADDR, address) == Some(true) {
                return Some(alloc::vec![item]);
            }
        }
        None
    }

    /// Whether a stored record of `id` signed under `dom` still holds after its
    /// turn (none: it does).
    pub(crate) fn still_signed(&mut self, id: &Identity, dom: &[u8], signed: &Signed) -> bool {
        match self.turns.get(id).map(|t| (t.head, t.suite)) {
            None => true,
            Some((None, _)) => false,
            Some((Some((key, ..)), suite)) => self.signed_by(&key, suite, dom, signed) == Some(true),
        }
    }

    /// After loading: a retired identity leaves the table (with its sample key
    /// kept), a rotated one that is not watched is forgotten, and a rotated
    /// one's held value is let go (it may be of the old chain).
    pub(crate) fn settle_rotations(&mut self) {
        let ids: Vec<(Identity, Option<PublicKey>)> = self.turns.iter().map(|(id, t)| (*id, t.head.map(|(k, ..)| k))).collect();
        for (id, head) in ids {
            let retired = head.is_none();
            let key = self.watch.find(&id).map(|(_, m)| m.key);
            match (retired, key) {
                (true, Some(key)) => {
                    // A retired identity's entry comes back from its stored
                    // document alone, with no address and so no key: the key
                    // its newest address gave stays.
                    if let Some(t) = self.turns.get_mut(&id).filter(|_| key != 0) {
                        t.key = key;
                    }
                    if let Some(e) = self.watch.remove(&id) {
                        self.forget_entry(&e);
                    }
                }
                (false, None) => {
                    self.turns.remove(&id);
                }
                (false, Some(_)) => {
                    if let (Some(m), Some(k)) = (self.watch.find_mut(&id), head) {
                        m.value_epoch = NONE;
                        m.owner = crate::nodes::owner_of(&k);
                    }
                }
                (true, None) => {}
            }
        }
    }

    /// The recovery or crossing record of `id` to send with its address while
    /// it is fresh (made this epoch or the last): the nodes it goes to need it
    /// to check the address and leaves that follow, or to move the old name
    /// (`renames`: they take a move to a new name).
    pub(crate) fn fresh_rotation(&self, id: &Identity, renames: bool) -> Option<Item> {
        let t = self.turns.get(id).filter(|t| t.epoch + 1 >= self.epoch);
        t.and_then(|t| self.turn_item(t)).or_else(|| self.fresh_crossing(id, renames))
    }

    /// Holds `t` as `id`'s newest turn.
    pub(crate) fn hold_turn(&mut self, id: Identity, t: Turn) {
        self.turns.insert(id, t);
    }

    /// The records that move `id` as they are passed on: its newest recovery
    /// and the crossing that made it while fresh.
    pub(crate) fn turn_items(&self, id: &Identity, renames: bool) -> Vec<Item> {
        let turn = self.turns.get(id).and_then(|t| self.turn_item(t));
        turn.into_iter().chain(self.fresh_crossing(id, renames)).collect()
    }

    /// The record `t` was made of, as it is passed on.
    pub(crate) fn turn_item(&self, t: &Turn) -> Option<Item> {
        Some(Item { kind: Kind::Recovery.number(), bytes: self.journal.read(Log::Rotation, t.at)? })
    }

    /// How many identities this node knows to be retired.
    pub(crate) fn retired(&self) -> usize {
        self.turns.values().filter(|t| t.head.is_none()).count()
    }

    /// The epoch of `id`'s rotation, if it has one and is not retired.
    pub(crate) fn rotated(&self, id: &Identity) -> Option<u64> {
        self.turns.get(id).filter(|t| t.head.is_some()).map(|t| t.epoch)
    }
}
