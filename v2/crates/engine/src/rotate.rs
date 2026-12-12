//! Rotations and retirements: an identity's recovery key moving it to a new key
//! and presence chain, or ending it for good (spec/stable.md 7.5).
//!
//! A node keeps the newest record of each identity (`n333_msg::rotation_rank`;
//! a crossing, spec/stable.md 12, is kept the same way, `crate::cross`):
//! in memory as a [`Turn`], on disk as the exact bytes. From the moment it takes
//! a rotation it checks the identity's records and leaves against the new key and
//! chain only, so a thief who copied the old seed signs and reveals nothing it
//! takes; what it counted before stays counted. A retired identity leaves the
//! watch table and stays retired: its later records are refused.

use crate::accept::Outcome;
use crate::command::Event;
use crate::engine::Engine;
use crate::journal::{Journal, Log};
use crate::local::Local;
use crate::platform::Platform;
use alloc::vec::Vec;
use n333_crypto::{Digest, PublicKey, SecretKey, Seed, Suite, domain, sign};
use n333_msg::{Address, Head, Item, Rotation, bound, item_id, open_canonical, open_signed, rotation_rank, seal};
use n333_roll::NONE;
use n333_wire::{Identity, Inception, Kind, Prefix, Signed, encode};

/// The newest rotation or retirement this node took of one identity.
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
    /// A crossing: the bridges it names for the next one. `None`: a rotation
    /// or retirement.
    pub next: Option<[Digest; 2]>,
}

impl Turn {
    /// The kind and log of the record it was made of.
    pub(crate) const fn record(&self) -> (Kind, Log) {
        if self.next.is_some() { (Kind::Crossing, Log::Crossing) } else { (Kind::Rotation, Log::Rotation) }
    }

    /// Its rank among the records of its identity ([`rotation_rank`]).
    pub(crate) const fn rank(&self) -> (bool, u64, u64) {
        (self.head.is_none(), self.epoch, self.item)
    }
}

/// A rotation record and, for a rotation, the identity's new local half and the
/// checkpoints of its first chain to store under [`Local::chain_key`].
pub type Made = (Vec<u8>, Option<(Local, Vec<u8>)>);

/// Makes the record `333-nano rotate` (`to`: the new seed) or `retire` (`to`:
/// `None`) sends: signed by `recovery` for the network of `genesis` in `epoch`.
/// `None` when `recovery` is not the key the document commits to.
///
/// Signed deterministically (FIPS 205's deterministic variant takes PK.seed as
/// its randomness), so the same backup in the same epoch makes the same record
/// on any machine: running the command twice never makes two records.
#[must_use]
pub fn rotation_record(recovery: &SecretKey, inception: &Inception, epoch: u64, genesis: &Identity, rule: u16, to: Option<Seed>) -> Option<Made> {
    let public = recovery.public();
    if public.commitment() != inception.next {
        return None;
    }
    let (head, local) = match to {
        Some(seed) => {
            let (local, anchor, marks) = Local::turned(seed, *inception, epoch)?;
            (Some(Head { key: local.public().0.to_vec(), anchor }), Some((local, marks)))
        }
        None => (None, None),
    };
    let body = Rotation { rule, inception: inception.to_bytes().to_vec(), epoch, recovery: public.0.to_vec(), to: head };
    let randomness = *public.0.first_chunk::<32>()?;
    let dom = bound(domain::REC_ROTATE, genesis);
    let mut failed = false;
    let signed = seal(&body, |b| match sign(recovery, &dom, b, randomness) {
        Ok(s) => (recovery.scheme().number(), s.0.into_vec()),
        Err(_) => {
            failed = true;
            (0, Vec::new())
        }
    });
    (!failed).then(|| (encode(&signed), local))
}

/// The [`Turn`] a checked record makes, stored at `at` with item id `item`.
fn turn_of(r: &Rotation, inc: &Inception, at: u32, item: u64) -> Option<Turn> {
    let head = match &r.to {
        Some(h) => Some((h.public()?, inc.leaf_at(r.epoch)?.batch, h.anchor)),
        None => None,
    };
    Some(Turn { epoch: r.epoch, head, at, item, key: 0, suite: Suite::One, next: None })
}

impl<J: Journal, P: Platform> Engine<J, P> {
    /// The key `id`'s records are signed with now: its newest rotation's, or its
    /// document's; `None` once it is retired.
    pub(crate) fn signing_key(&self, id: &Identity, inc: &Inception) -> Option<PublicKey> {
        self.turns.get(id).map_or(Some(inc.key), |t| t.head.map(|h| h.0))
    }

    /// The chain `id`'s leaf of `epoch` is checked on: the key that tweaks it,
    /// and the first batch with its anchor (later batches come in batch
    /// records). Refused for a retired identity and before its rotation.
    /// The suite comes too: from the switch on, a chain of any other suite is
    /// refused (spec/stable.md 12).
    pub(crate) fn chain_start(&self, id: &Identity, inc: &Inception, epoch: u64) -> Result<(PublicKey, u32, Digest, Suite), Outcome> {
        let (key, batch, anchor, suite) = match self.turns.get(id) {
            None => (inc.key, 0, inc.anchor, Suite::One),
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
    /// rotation moved away from (or a retired identity) stays quiet.
    pub(crate) fn live(&self, local: usize) -> bool {
        self.locals.get(local).is_some_and(|l| match self.turns.get(&l.id) {
            None => *l.public() == l.inception.key,
            Some(t) => t.head.is_some_and(|h| h.0 == *l.public()),
        })
    }

    /// Takes a rotation or retirement.
    pub(crate) fn take_rotation(&mut self, bytes: &[u8]) -> Outcome {
        let Ok(o) = open_canonical::<Rotation>(bytes) else {
            return Outcome::Refused("malformed rotation");
        };
        let Some((inc, recovery)) = o.body.signer() else {
            return Outcome::Refused("rotation fails its checks");
        };
        let id = inc.identity();
        if !self.rule_known(o.body.rule) || o.body.epoch > self.epoch + 1 || id.prefix() != Prefix::Faithful || inc.created < self.floor() {
            return Outcome::Refused("rotation fails its checks");
        }
        if self.cfg.switch.is_some_and(|s| o.body.epoch >= s.epoch) {
            // The recovery key signs in the suite being left: from the switch
            // on only a crossing moves an identity.
            return Outcome::Refused("rotation after the switch");
        }
        if let Err(o) = self.same_document(&id, &inc) {
            return o;
        }
        let item = item_id(Kind::Rotation.number(), bytes);
        if let Some(t) = self.turns.get(&id) {
            if rotation_rank(&o.body, item) <= t.rank() {
                return Outcome::Known;
            }
        } else if self.watch.find(&id).is_none() {
            // Its address (which carries the sample key) comes first.
            return Outcome::Pending;
        }
        match self.signed_by(&recovery, domain::REC_ROTATE, &o.signed) {
            None => return Outcome::Pending,
            Some(false) => return Outcome::Refused("rotation signature"),
            Some(true) => {}
        }
        let Some(turn) = turn_of(&o.body, &inc, 0, item) else {
            return Outcome::Refused("rotation fails its checks");
        };
        let Some(at) = self.journal.append(Log::Rotation, bytes) else {
            return Outcome::Refused("storage");
        };
        self.turn_to(id, Turn { at, ..turn });
        Outcome::Stored
    }

    /// Moves `id` to `t`: from now on only the new key and chain count, and a
    /// retired identity leaves the table.
    pub(crate) fn turn_to(&mut self, id: Identity, mut t: Turn) {
        t.key = self.watch.find(&id).map_or_else(|| self.turns.get(&id).map_or(0, |h| h.key), |(_, m)| m.key);
        self.turns.insert(id, t);
        self.batches.retain(|(i, _), _| *i != id);
        // A bridge record was signed by the key left behind: a crossing
        // carries the next bridges, a rotation's new key states its own.
        self.bridged.remove(&id);
        if t.next.is_some() {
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
        let keeps = self.address_signed_by(&id, &key);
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
    fn address_signed_by(&mut self, id: &Identity, key: &PublicKey) -> bool {
        let Some(bytes) = self.watch.find(id).filter(|(_, m)| m.stated != NONE).and_then(|(_, m)| self.journal.read(Log::Address, m.address_at)) else {
            return false;
        };
        open_signed::<Address>(&bytes).is_ok_and(|o| self.signed_by(key, domain::REC_ADDR, &o.signed) == Some(true))
    }

    /// Checks an address record's signature against `id`'s key now. For one
    /// not `watched` yet, a waiting rotation's key may sign it instead: the
    /// rotation then comes back, to be taken once the address made it watched.
    pub(crate) fn check_address(&mut self, id: &Identity, inc: &Inception, signed: &Signed, watched: bool) -> Result<Option<Item>, Outcome> {
        let Some(signer) = self.signing_key(id, inc) else {
            return Err(Outcome::Refused("retired"));
        };
        match self.signed_by(&signer, domain::REC_ADDR, signed) {
            None => Err(Outcome::Pending),
            Some(true) => Ok(None),
            Some(false) => match (!watched).then(|| self.pending_rotation(id, signed)).flatten() {
                Some(rotation) => Ok(Some(rotation)),
                None => Err(Outcome::Refused("address signature")),
            },
        }
    }

    /// For an identity this node does not watch yet whose address record does
    /// not check against its document: a waiting rotation of it whose new key
    /// signed `address`. Its rotation waits for the address (which carries the
    /// sample key) and the address for the rotation (which carries the key).
    pub(crate) fn pending_rotation(&mut self, id: &Identity, address: &Signed) -> Option<Item> {
        if let Some(crossing) = self.pending_crossing(id, address) {
            return Some(crossing);
        }
        let of_id = |i: &&Item| i.kind == Kind::Rotation.number() && open_signed::<Rotation>(&i.bytes).ok().and_then(|o| o.body.identity()) == Some(*id);
        let waiting: Vec<Item> = self.pending.iter().filter(of_id).cloned().collect();
        waiting.into_iter().find(|item| {
            let Ok(o) = open_signed::<Rotation>(&item.bytes) else {
                return false;
            };
            let (Some((_, recovery)), Some(key)) = (o.body.signer(), o.body.to.as_ref().and_then(Head::public)) else {
                return false;
            };
            self.signed_by(&recovery, domain::REC_ROTATE, &o.signed) == Some(true) && self.signed_by(&key, domain::REC_ADDR, address) == Some(true)
        })
    }

    /// The newest rotation record kept of each identity (each was checked when
    /// it was taken, so not again).
    pub(crate) fn load_rotations(&mut self) {
        for at in self.journal.positions(Log::Rotation) {
            let Some(b) = self.journal.read(Log::Rotation, at) else {
                continue;
            };
            let Some((o, inc)) = open_signed::<Rotation>(&b).ok().and_then(|o| Some((o.body.clone(), o.body.document()?))) else {
                continue;
            };
            let (id, item) = (inc.identity(), item_id(Kind::Rotation.number(), &b));
            let Some(t) = turn_of(&o, &inc, at, item) else {
                continue;
            };
            if self.turns.get(&id).is_none_or(|held| t.rank() > held.rank()) {
                self.turns.insert(id, t);
            }
        }
    }

    /// Whether a stored record of `id` signed under `dom` still holds after its
    /// rotation (none: it does).
    pub(crate) fn still_signed(&mut self, id: &Identity, dom: &[u8], signed: &Signed) -> bool {
        match self.turns.get(id).map(|t| t.head) {
            None => true,
            Some(None) => false,
            Some(Some((key, ..))) => self.signed_by(&key, dom, signed) == Some(true),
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
