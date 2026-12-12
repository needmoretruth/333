//! Bridges and crossings: how an identity leaves a hash family without
//! changing its name (spec/stable.md 12).
//!
//! An identity holds a one-time bridge (an LMS key, RFC 8554) in each family
//! of `n333_crypto::BRIDGE_FAMILIES`. A document of version 2 names them; an
//! identity of version 1 (or one that rotated) names them in a bridge record
//! signed by its current key, which a node keeps with the epoch it first took
//! it. On the switch day ([`crate::Switch`]) each identity signs one crossing
//! with a bridge whose family still holds: from then on it signs in the new
//! suite, its chain hashes in the new family, and the crossing names its next
//! bridges, so the move repeats. Only bridges a node held before the switch
//! carry a crossing: after it the family left may be broken, and a bridge
//! record signed in it proves nothing.

use crate::accept::Outcome;
use crate::command::ConnId;
use crate::engine::Engine;
use crate::journal::{Journal, Log};
use crate::local::Local;
use crate::platform::Platform;
use crate::rotate::Turn;
use alloc::vec::Vec;
use n333_crypto::bridge::{commitment, family_of, scheme_of, verify};
use n333_crypto::{BRIDGE_FAMILIES, Digest, Family, Suite, domain};
use n333_msg::{Bridges, Crossing, Item, Next, bound, in_order, item_id, listed, open_canonical, open_signed, seal};
use n333_wire::{CAP_BRIDGE, Identity, Inception, Kind, Prefix, Signed, encode, signed_scheme};

/// The epochs each identity's bridge record was first taken in, as
/// `identity (32) || epoch (8)`.
const SEEN_KEY: &str = "bridges-seen";
/// The epoch this node's storage was first opened in.
const BORN_KEY: &str = "born";

/// The bridge record held of one identity.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Held {
    /// Where it is stored, and its item id.
    pub at: u32,
    pub item: u64,
    /// The epoch it was made in (of two, the later wins).
    pub epoch: u64,
    /// The epoch this node first took it in: only one before the switch
    /// counts.
    pub seen: u64,
    /// The commitments, in the order of `BRIDGE_FAMILIES`.
    pub bridges: [Digest; 2],
}

/// The storage key of the crossings a local identity made, as `family (1) ||
/// suite (2)` each: a restart walks them again from the identity's roots.
fn hops_key(id: &Identity) -> alloc::string::String {
    alloc::format!("hops-{id}")
}

/// The crossing `local` signs with its bridge of `family` to `suite` in
/// `epoch` for the network of `genesis`: the record, the new local half and the
/// checkpoints of its chain (stored under [`Local::chain_key`]). Deterministic:
/// the same identity crosses the same way on any machine.
#[must_use]
pub fn crossing_record(local: &Local, family: Family, suite: Suite, epoch: u64, genesis: &Identity, rule: u16) -> Option<(Vec<u8>, Local, Vec<u8>)> {
    let roots = local.roots()?;
    let (next, anchor, marks) = local.cross(family, suite, epoch)?;
    let to = Next {
        suite: suite.number(),
        key: next.public().0.to_vec(),
        anchor: anchor.to_vec(),
        bridges: listed(&next.roots()?.commitments()),
        recovery: Vec::new(),
    };
    let body = Crossing { rule, inception: local.inception.to_bytes().to_vec(), epoch, bridge: roots.public(family)?, to };
    let (dom, scheme) = (bound(domain::REC_CROSS, genesis), scheme_of(family)?);
    let mut failed = false;
    let signed = seal(&body, |b| {
        n333_crypto::bridge::sign(roots, family, &dom, b).map_or_else(
            || {
                failed = true;
                (0, Vec::new())
            },
            |(_, sig)| (scheme, sig),
        )
    });
    (!failed).then(|| (encode(&signed), next, marks))
}

impl<J: Journal, P: Platform> Engine<J, P> {
    /// Whether the peer on `conn` takes bridge records and crossings.
    pub(crate) fn takes_bridges(&self, conn: ConnId) -> bool {
        self.conns.get(&conn).is_some_and(|c| c.peer.as_ref().is_none_or(|h| h.caps.0.contains(&CAP_BRIDGE)))
    }

    /// Whether signature scheme `scheme` is retired: the switch began and it is
    /// not the new suite's.
    pub(crate) fn scheme_retired(&self, scheme: u8) -> bool {
        self.cfg.switch.is_some_and(|s| self.epoch >= s.epoch && scheme != s.suite.scheme().number())
    }

    /// Whether `item` is a record signed in a retired scheme. A bridge record
    /// is judged by its own rules ([`Self::take_bridge`]).
    pub(crate) fn retired_scheme(&self, item: &Item) -> bool {
        let signed = matches!(Kind::from_number(item.kind), Some(Kind::Address | Kind::Batch | Kind::Rotation | Kind::Where));
        signed && signed_scheme(&item.bytes).is_some_and(|n| self.scheme_retired(n))
    }

    /// Refuses a second document under the name of one this node holds: only
    /// a break of the name's hash makes one, and the first stays.
    pub(crate) fn same_document(&mut self, id: &Identity, inc: &Inception) -> Result<(), Outcome> {
        match self.inception_of(id) {
            Some(held) if held != *inc => {
                self.log(crate::command::Event::Impostor { identity: *id });
                Err(Outcome::Refused("another document under a held name"))
            }
            _ => Ok(()),
        }
    }

    /// The bridges a crossing of `id` may be signed by: the ones its last
    /// crossing named; else those of a bridge record held since before the
    /// switch, signed by the identity's key now; else, before any rotation,
    /// its document's.
    pub(crate) fn valid_bridges(&self, id: &Identity, inc: &Inception) -> Option<[Digest; 2]> {
        let before = |h: &&Held| self.cfg.switch.is_none_or(|s| h.seen < s.epoch);
        let record = self.bridged.get(id).filter(before).map(|h| h.bridges);
        match self.turns.get(id) {
            Some(Turn { next: Some(next), .. }) => Some(*next),
            Some(Turn { head: None, .. }) => None,
            Some(_) => record,
            None => record.or(inc.bridges),
        }
    }

    /// Whether a crossing of `id` is signed by one of its valid bridges, in a
    /// family other than the one its suite hashes in now.
    fn crossing_signed(&self, id: &Identity, inc: &Inception, c: &Crossing, signed: &Signed) -> bool {
        let (Some(family), Some(genesis)) = (family_of(signed.scheme), self.genesis) else {
            return false;
        };
        let now = self.turns.get(id).map_or(Suite::One, |t| t.suite);
        let at = BRIDGE_FAMILIES.iter().position(|f| *f == family);
        let committed = self.valid_bridges(id, inc).zip(at).and_then(|(v, at)| v.get(at).copied());
        family != now.family()
            && committed.is_some_and(|c0| c0 != [0; 32] && c0 == commitment(family, &c.bridge))
            && verify(family, &c.bridge, &bound(domain::REC_CROSS, &genesis), &signed.body, &signed.signature)
    }

    /// Takes a bridge record. Before the switch the newest of an identity
    /// wins and the epoch is noted; from the switch on none is taken, except by
    /// a node that first opened after it, which takes the first it is given of
    /// an identity made before it (it trusts its contacts for that, as for
    /// history).
    pub(crate) fn take_bridge(&mut self, bytes: &[u8]) -> Outcome {
        let Ok(o) = open_canonical::<Bridges>(bytes) else {
            return Outcome::Refused("malformed bridge record");
        };
        let Some(inc) = o.body.document() else {
            return Outcome::Refused("malformed identity document");
        };
        let id = inc.identity();
        if !self.rule_known(o.body.rule) || o.body.epoch > self.epoch + 1 || id.prefix() != Prefix::Faithful || inc.created < self.floor() {
            return Outcome::Refused("bridge record fails its checks");
        }
        if let Err(o) = self.same_document(&id, &inc) {
            return o;
        }
        let item = item_id(Kind::Bridge.number(), bytes);
        if self.bridged.get(&id).is_some_and(|h| (o.body.epoch, item) <= (h.epoch, h.item)) || self.turns.get(&id).is_some_and(|t| t.next.is_some()) {
            return Outcome::Known;
        }
        let seen = match self.cfg.switch.filter(|s| self.epoch >= s.epoch) {
            None => self.epoch,
            Some(s) if self.born() >= s.epoch && !self.bridged.contains_key(&id) && o.body.epoch < s.epoch => o.body.epoch,
            Some(_) => return Outcome::Refused("bridge record after the switch"),
        };
        if self.watch.find(&id).is_none() {
            return Outcome::Pending;
        }
        let Some(signer) = self.signing_key(&id, &inc) else {
            return Outcome::Refused("retired");
        };
        match self.signed_by(&signer, domain::REC_BRIDGE, &o.signed) {
            None => return Outcome::Pending,
            Some(false) => return Outcome::Refused("bridge record signature"),
            Some(true) => {}
        }
        let Some(at) = self.journal.append(Log::Bridge, bytes) else {
            return Outcome::Refused("storage");
        };
        self.bridged.insert(id, Held { at, item, epoch: o.body.epoch, seen, bridges: in_order(&o.body.bridges) });
        self.save_seen();
        Outcome::Stored
    }

    /// Takes a crossing: from its epoch on, the identity signs with the key and
    /// reveals the chain it names, in its suite.
    pub(crate) fn take_crossing(&mut self, bytes: &[u8]) -> Outcome {
        let Ok(o) = open_canonical::<Crossing>(bytes) else {
            return Outcome::Refused("malformed crossing");
        };
        let (Some(s), Some(inc)) = (self.cfg.switch, o.body.document()) else {
            return Outcome::Refused("crossing fails its checks");
        };
        let id = inc.identity();
        let to = o.body.to.head().filter(|(suite, _, _)| *suite == s.suite);
        let fits = self.rule_known(o.body.rule) && o.body.epoch >= s.epoch && o.body.epoch <= self.epoch + 1;
        let (Some((suite, key, anchor)), Some(at), true) =
            (to, inc.leaf_at(o.body.epoch), fits && id.prefix() == Prefix::Faithful && inc.created >= self.floor())
        else {
            return Outcome::Refused("crossing fails its checks");
        };
        if let Err(o) = self.same_document(&id, &inc) {
            return o;
        }
        let item = item_id(Kind::Crossing.number(), bytes);
        let turn = Turn { epoch: o.body.epoch, head: Some((key, at.batch, anchor)), at: 0, item, key: 0, suite, next: Some(in_order(&o.body.to.bridges)) };
        if let Some(t) = self.turns.get(&id) {
            if t.suite == suite || t.head.is_none() || turn.rank() <= t.rank() {
                return Outcome::Known;
            }
        } else if self.watch.find(&id).is_none() {
            return Outcome::Pending;
        }
        if self.genesis.is_none() {
            return Outcome::Pending;
        }
        if !self.crossing_signed(&id, &inc, &o.body, &o.signed) {
            return Outcome::Refused("crossing signature");
        }
        let Some(at) = self.journal.append(Log::Crossing, bytes) else {
            return Outcome::Refused("storage");
        };
        self.turn_to(id, Turn { at, ..turn });
        Outcome::Stored
    }

    /// A waiting crossing of `id` whose new key signed `address` (see
    /// `pending_rotation`).
    pub(crate) fn pending_crossing(&mut self, id: &Identity, address: &Signed) -> Option<Item> {
        let kind = Kind::Crossing.number();
        let waiting: Vec<Item> = self.pending.iter().filter(|i| i.kind == kind).cloned().collect();
        waiting.into_iter().find(|item| {
            let Some((o, inc)) = open_signed::<Crossing>(&item.bytes).ok().and_then(|o| Some((o.clone(), o.body.document()?))) else {
                return false;
            };
            let Some((_, key, _)) = o.body.to.head().filter(|_| inc.identity() == *id) else {
                return false;
            };
            self.crossing_signed(id, &inc, &o.body, &o.signed) && self.signed_by(&key, domain::REC_ADDR, address) == Some(true)
        })
    }

    /// The newest crossing kept of each identity, then the bridge records
    /// still signed by the key each identity has now.
    pub(crate) fn load_crossings(&mut self) {
        if self.journal.get(BORN_KEY).is_none() {
            self.journal.put(BORN_KEY, &self.epoch.to_be_bytes());
        }
        for at in self.journal.positions(Log::Crossing) {
            let Some(b) = self.journal.read(Log::Crossing, at) else {
                continue;
            };
            let Some((c, inc)) = open_signed::<Crossing>(&b).ok().and_then(|o| Some((o.body.clone(), o.body.document()?))) else {
                continue;
            };
            let (Some((suite, key, anchor)), Some(leaf)) = (c.to.head(), inc.leaf_at(c.epoch)) else {
                continue;
            };
            let (id, item) = (inc.identity(), item_id(Kind::Crossing.number(), &b));
            let t = Turn { epoch: c.epoch, head: Some((key, leaf.batch, anchor)), at, item, key: 0, suite, next: Some(in_order(&c.to.bridges)) };
            if self.turns.get(&id).is_none_or(|held| t.rank() > held.rank()) {
                self.turns.insert(id, t);
            }
        }
        self.load_bridges();
    }

    fn load_bridges(&mut self) {
        let seen = self.bridges_seen();
        for at in self.journal.positions(Log::Bridge) {
            let Some(b) = self.journal.read(Log::Bridge, at) else {
                continue;
            };
            let Some(o) = open_signed::<Bridges>(&b).ok() else {
                continue;
            };
            let Some(id) = o.body.identity().filter(|id| self.turns.get(id).is_none_or(|t| t.next.is_none())) else {
                continue;
            };
            let item = item_id(Kind::Bridge.number(), &b);
            // Not noted: taken just before a crash, as if after any switch.
            let first = seen.iter().find(|(i, _)| *i == id).map_or(u64::MAX, |(_, e)| *e);
            let held = Held { at, item, epoch: o.body.epoch, seen: first, bridges: in_order(&o.body.bridges) };
            let newer = self.bridged.get(&id).is_none_or(|h| (held.epoch, held.item) > (h.epoch, h.item));
            if newer && self.still_signed(&id, domain::REC_BRIDGE, &o.signed) {
                self.bridged.insert(id, held);
            }
        }
    }

    /// The epochs the bridge records were first taken in.
    fn bridges_seen(&self) -> Vec<(Identity, u64)> {
        let bytes = self.journal.get(SEEN_KEY).unwrap_or_default();
        bytes
            .chunks_exact(40)
            .filter_map(|c| {
                let (id, e) = c.split_at(32);
                Some((Identity(id.try_into().ok()?), u64::from_be_bytes(e.try_into().ok()?)))
            })
            .collect()
    }

    fn save_seen(&mut self) {
        let mut out = Vec::with_capacity(self.bridged.len() * 40);
        for (id, h) in &self.bridged {
            out.extend_from_slice(&id.0);
            out.extend_from_slice(&h.seen.to_be_bytes());
        }
        self.journal.put(SEEN_KEY, &out);
    }

    /// The epoch this node's storage was first opened in.
    fn born(&self) -> u64 {
        self.journal.get(BORN_KEY).and_then(|b| b.try_into().ok()).map_or(0, u64::from_be_bytes)
    }

    /// The bridge record of `id` to send with its address while it is fresh.
    pub(crate) fn fresh_bridge(&self, id: &Identity) -> Option<Item> {
        let h = self.bridged.get(id).filter(|h| h.seen.saturating_add(1) >= self.epoch)?;
        Some(Item { kind: Kind::Bridge.number(), bytes: self.journal.read(Log::Bridge, h.at)? })
    }

    /// `local` as it is after the crossings this node made of it (a restart).
    pub(crate) fn reopen_crossed(&self, local: Local) -> Local {
        let Some(hops) = self.journal.get(&hops_key(&local.id)) else {
            return local;
        };
        let mut now = None::<Local>;
        for hop in hops.chunks_exact(3) {
            let (Some(family), Some(suite)) =
                (hop.first().copied().and_then(Family::from_number), hop.get(1..3).and_then(|s| Suite::from_number(u16::from_be_bytes(s.try_into().ok()?))))
            else {
                return local;
            };
            match now.as_ref().unwrap_or(&local).crossed(family, suite) {
                Some(next) => now = Some(next),
                None => return local,
            }
        }
        let key = self.turns.get(&local.id).and_then(|t| t.head).map(|h| h.0);
        match now {
            Some(next) if key == Some(*next.public()) => next,
            _ => local,
        }
    }

    /// At the first epoch of a switch each local identity not on the new suite
    /// crosses with the first of its bridges the network holds for it.
    pub(crate) fn cross_own(&mut self, epoch: u64) {
        let (Some(s), Some(genesis)) = (self.cfg.switch.filter(|s| epoch >= s.epoch), self.genesis) else {
            return;
        };
        for i in 0..self.locals.len() {
            let Some(l) = self.locals.get(i).filter(|l| l.suite() != s.suite && l.roots().is_some() && self.watch.find(&l.id).is_some()) else {
                continue;
            };
            if !self.live(i) {
                continue;
            }
            let Some(valid) = self.valid_bridges(&l.id, &l.inception) else {
                continue;
            };
            let leaving = l.suite().family();
            let Some(family) = BRIDGE_FAMILIES.iter().zip(valid).find(|(f, c)| **f != leaving && *c != [0; 32]).map(|(f, _)| *f) else {
                continue;
            };
            // Signed for the switch's epoch, whenever the node gets to it: a
            // bridge signs once, so every node of the identity, early or late,
            // signs the same bytes (spec/stable.md 12.3).
            let Some((bytes, next, marks)) = crossing_record(l, family, s.suite, s.epoch, &genesis, self.cfg.rule) else {
                continue;
            };
            let (id, batch) = (next.id, next.inception.leaf_at(s.epoch).map(|a| a.batch));
            let stored = self.take(&Item { kind: Kind::Crossing.number(), bytes }) == Outcome::Stored;
            // Another node of the identity may have crossed first: its record is this one.
            let held = self.turns.get(&id).and_then(|t| t.head).is_some_and(|h| h.0 == *next.public());
            if !stored && !held {
                continue;
            }
            if let Some(batch) = batch {
                self.journal.put(&Local::chain_key(&id, batch), &marks);
            }
            let mut hops = self.journal.get(&hops_key(&id)).unwrap_or_default();
            hops.push(family.number());
            hops.extend_from_slice(&s.suite.number().to_be_bytes());
            self.journal.put(&hops_key(&id), &hops);
            if let Some(slot) = self.locals.get_mut(i) {
                *slot = next;
            }
        }
    }

    /// Before a switch each local identity whose bridges the network does not
    /// hold (a document of version 1, or a rotation) states them in a bridge
    /// record signed by its key.
    pub(crate) fn bridge_own(&mut self, epoch: u64) {
        if self.cfg.switch.is_some_and(|s| epoch >= s.epoch) || self.genesis.is_none() {
            return;
        }
        for i in 0..self.locals.len() {
            let Some(l) = self.locals.get(i).filter(|l| self.watch.find(&l.id).is_some() && self.valid_bridges(&l.id, &l.inception).is_none()) else {
                continue;
            };
            let Some(roots) = l.roots().filter(|_| self.live(i)) else {
                continue;
            };
            let body = Bridges { rule: self.cfg.rule, inception: l.inception.to_bytes().to_vec(), epoch, bridges: listed(&roots.commitments()) };
            if let Some(bytes) = self.sign_record(i, domain::REC_BRIDGE, &body) {
                self.take(&Item { kind: Kind::Bridge.number(), bytes });
            }
        }
    }
}
