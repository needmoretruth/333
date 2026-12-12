//! How an identity moves: the newest recovery, retirement or crossing of each
//! identity a node holds, and what changes when it takes one (spec/stable.md
//! 12).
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

/// The newest recovery, retirement or crossing this node took of one identity.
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
    /// [`Kind::Recovery`] or [`Kind::Crossing`].
    pub kind: Kind,
    /// The key generation: a recovery's, or for a crossing that of the
    /// identity it moved.
    pub generation: u8,
    /// The bridges the identity holds from now on: they sign its next
    /// crossing.
    pub bridges: [Digest; 2],
}

impl Turn {
    /// The kind and log of the record it was made of.
    pub(crate) fn record(&self) -> (Kind, Log) {
        if self.kind == Kind::Crossing { (Kind::Crossing, Log::Crossing) } else { (Kind::Recovery, Log::Rotation) }
    }

    /// Its rank among the records of its identity: a retirement above all,
    /// then the later generation, then within one generation the crossing of
    /// the later switch. The epoch a recovery was made in does not count (its
    /// bridges do not sign it), so of two records of one rank the first taken
    /// stays.
    pub(crate) fn rank(&self) -> (bool, u8, u64) {
        let crossed = if self.kind == Kind::Crossing { self.epoch } else { 0 };
        (self.head.is_none(), self.generation, crossed)
    }
}

impl<J: Journal, P: Platform> Engine<J, P> {
    /// The key `id`'s records are signed with now and the suite it signs in:
    /// its newest turn's, or its document's in the suite the network ran on
    /// when the document was made; `None` once it is retired. The suite comes
    /// with the key because whoever breaks one scheme's hash forges its
    /// signatures under any key bytes: a record signed in another scheme than
    /// its key's says nothing (spec/stable.md 12.3).
    pub(crate) fn signing_key(&self, id: &Identity, inc: &Inception) -> Option<(PublicKey, Suite)> {
        self.turns.get(id).map_or(Some((inc.key, self.suite_at(inc.created))), |t| t.head.map(|h| (h.0, t.suite)))
    }

    /// The chain `id`'s leaf of `epoch` is checked on: the key that tweaks it,
    /// and the first batch with its anchor (later batches come in batch
    /// records). Refused for a retired identity and before its turn.
    /// The suite comes too: from the switch on, a chain of any other suite is
    /// refused (spec/stable.md 12).
    pub(crate) fn chain_start(&self, id: &Identity, inc: &Inception, epoch: u64) -> Result<(PublicKey, u32, Digest, Suite), Outcome> {
        let (key, batch, anchor, suite) = match self.turns.get(id) {
            None => (inc.key, 0, inc.anchor, self.suite_at(inc.created)),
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
        let Some(at) = self.journal.append(turn.record().1, bytes) else {
            return Outcome::Refused("storage");
        };
        self.turn_to(id, Turn { at, ..turn });
        Outcome::Stored
    }

    /// The generation of `id`'s key now (0: its document's).
    #[must_use]
    pub fn generation(&self, id: &Identity) -> u8 {
        self.turns.get(id).map_or(0, |t| t.generation)
    }

    /// Moves `id` to `t`: from now on only the new key and chain count, and a
    /// retired identity leaves the table.
    pub(crate) fn turn_to(&mut self, id: Identity, mut t: Turn) {
        t.key = self.watch.find(&id).map_or_else(|| self.turns.get(&id).map_or(0, |h| h.key), |(_, m)| m.key);
        self.hold_turn(id, t);
        self.batches.retain(|(i, _), _| *i != id);
        if t.kind == Kind::Crossing {
            self.log(Event::Crossed { identity: id, suite: t.suite.number() });
        } else {
            self.log(Event::Rotated { identity: id, retired: t.head.is_none() });
        }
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
    /// not `watched` yet, a waiting recovery's or crossing's key may sign it
    /// instead: the record then comes back, to be taken once the address made
    /// it watched.
    pub(crate) fn check_address(&mut self, id: &Identity, inc: &Inception, signed: &Signed, watched: bool) -> Result<Vec<Item>, Outcome> {
        let Some((signer, suite)) = self.signing_key(id, inc) else {
            return Err(Outcome::Refused("retired"));
        };
        match self.signed_by(&signer, suite, domain::REC_ADDR, signed) {
            None => Err(Outcome::Pending),
            Some(true) => Ok(Vec::new()),
            Some(false) => match (!watched).then(|| self.pending_rotation(id, inc, signed)).flatten() {
                Some(chain) => Ok(chain),
                None => Err(Outcome::Refused("address signature")),
            },
        }
    }

    /// For an identity this node does not watch yet whose address record does
    /// not check against its document: the waiting records that move it to
    /// the key that signed `address`, oldest first (a recovery, the crossings
    /// after it, or crossings from the document's bridges). The records wait
    /// for the address (which carries the sample key) and the address for the
    /// records (which carry the key).
    pub(crate) fn pending_rotation(&mut self, id: &Identity, inc: &Inception, address: &Signed) -> Option<Vec<Item>> {
        let crossings = self.pending_crossings(id);
        let born = self.suite_at(inc.created);
        let mut starts: Vec<(Option<Item>, [Digest; 2], (PublicKey, Suite))> =
            self.pledges(inc).map(|p| (None, p.bridges, (inc.key, born))).into_iter().collect();
        starts.extend(self.pending_recoveries(id).into_iter().map(|(item, b, k)| (Some(item), b, k)));
        for (first, mut bridges, mut key) in starts {
            let mut chain: Vec<Item> = first.into_iter().collect();
            // One crossing a switch: no chain is longer than the crossings waiting.
            for _ in 0..=crossings.len() {
                if !chain.is_empty() && self.signed_by(&key.0, key.1, domain::REC_ADDR, address) == Some(true) {
                    return Some(chain);
                }
                let left: Vec<_> = crossings.iter().filter(|(i, ..)| !chain.contains(i)).cloned().collect();
                let Some((item, next, k)) = self.crossing_after(&bridges, &left) else {
                    break;
                };
                chain.push(item);
                (bridges, key) = (next, k);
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

    /// The rotation record of `id` to send with its address while it is fresh
    /// (made this epoch or the last): the nodes it goes to need it to check the
    /// address and leaves that follow.
    pub(crate) fn fresh_rotation(&self, id: &Identity) -> Option<Item> {
        let t = self.turns.get(id).filter(|t| t.epoch + 1 >= self.epoch)?;
        self.turn_item(t)
    }

    /// Holds `t` as `id`'s newest turn, and the records it stands on.
    pub(crate) fn hold_turn(&mut self, id: Identity, t: Turn) {
        let chain = self.chains.entry(id).or_default();
        if t.kind != Kind::Crossing {
            chain.clear();
        }
        chain.push((t.kind, t.at, t.item));
        self.turns.insert(id, t);
    }

    /// The records `id`'s newest turn stands on, oldest first, as they are
    /// passed on.
    pub(crate) fn turn_items(&self, id: &Identity) -> Vec<Item> {
        let log = |k: Kind| if k == Kind::Crossing { Log::Crossing } else { Log::Rotation };
        let chain = self.chains.get(id).map_or(&[][..], Vec::as_slice);
        chain.iter().filter_map(|(k, at, _)| Some(Item { kind: k.number(), bytes: self.journal.read(log(*k), *at)? })).collect()
    }

    /// The record `t` was made of, as it is passed on.
    pub(crate) fn turn_item(&self, t: &Turn) -> Option<Item> {
        let (kind, log) = t.record();
        Some(Item { kind: kind.number(), bytes: self.journal.read(log, t.at)? })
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
