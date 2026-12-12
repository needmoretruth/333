//! Taking crossings: how a node learns that an identity left a suite under a
//! new name (spec/stable.md 12.4).
//!
//! A crossing carries a new document in the new suite that names the old one
//! as its ancestor, its name made in the new suite's families. A node takes it
//! only in its window (the switch's epoch and the one after), only of a name
//! it watches, and only with the signature of every bridge the old name holds,
//! so a break of one family forges none. Once the old name's last epoch is
//! over it moves what it holds of the old name (its seen period, the epochs it
//! was present in, pins and tags) to the new one. A node that did not take it
//! in its window, or was first started later, knows only the new name, a
//! document that stands on the new suite's families alone: the old families
//! may all fall later and nobody is misled about the past. A forger who
//! breaks them later makes one more new name that claims the ancestor, and
//! that name is a believer only from the epochs it attends.
//!
//! A document of version 1 holds no bridges. It moves before the switch,
//! while the family it stands on stands: signed by its key, or by the key its
//! `next` commits to, its backup's recovery key. A move by the recovery key
//! wins over one by the node key, taken or not, and stays offered while it is
//! kept: a copy of the node's folder holds the node key, not the backup.
//! Once a name moved, its address no longer makes it watched again.

use crate::accept::Outcome;
use crate::command::{ConnId, Event};
use crate::engine::Engine;
use crate::journal::{Journal, Log};
use crate::platform::Platform;
use crate::rotate::Turn;
use alloc::vec::Vec;
use n333_crypto::{Digest, PublicKey, domain};
use n333_msg::{Crossing, Item, item_id, open_canonical, open_signed, proofs_of};
use n333_roll::Entry;
use n333_wire::{Identity, Inception, Kind, Prefix, Signed};

/// A crossing this node took: kept while the new name is watched.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Crossed {
    /// The name it left.
    pub old: Identity,
    /// The first epoch of the new name.
    pub epoch: u64,
    /// Where the record is stored, and its item id.
    pub at: u32,
    pub item: u64,
    /// Whether the backup's recovery key signed it (a document of version 1).
    pub backup: bool,
}

/// The key that signed a move of `old`, a document of version 1, in place of
/// bridges, when it is the one `old`'s `next` commits to (its backup's
/// recovery key). Read without checking the signature.
fn recovery_key(old: &Inception, signed: &Signed) -> Option<PublicKey> {
    if old.version() != 1 {
        return None;
    }
    proofs_of(signed)?.into_iter().find_map(|p| Some(PublicKey(p.public.try_into().ok()?)).filter(|k| k.commitment() == old.next))
}

impl<J: Journal, P: Platform> Engine<J, P> {
    /// Whether crossing `c` is still offered in reconciliations: in its
    /// window, and a move of a document of version 1 until the switch's
    /// window ends, for a node that ran a build without moves through its
    /// window takes it once it runs one (only one that lacks it gets it;
    /// pushes carry a crossing in its window alone, [`Self::fresh_crossing`]).
    pub(crate) fn offered(&self, c: &Crossed) -> bool {
        c.backup || self.epoch <= c.epoch + 1 || self.cfg.switch.is_some_and(|s| c.epoch < s.epoch && self.epoch <= s.epoch + 1)
    }

    /// The bridges a crossing of `id` must be signed by now: those its newest
    /// recovery named, else those of its document. `None` once retired.
    pub(crate) fn bridges_now(&self, id: &Identity, inc: &Inception) -> Option<[Digest; 2]> {
        match self.turns.get(id) {
            Some(Turn { head: None, .. }) => None,
            Some(t) => Some(t.bridges),
            None => self.pledges(inc).map(|p| p.bridges),
        }
    }

    /// The name `id` crossed from, when this node took the crossing in its
    /// window: what a screen shows as its old name.
    #[must_use]
    pub fn ancestor(&self, id: &Identity) -> Option<Identity> {
        self.crossings.get(id).map(|c| c.old)
    }

    /// Whether `old` crossed, as far as this node knows.
    pub(crate) fn crossed_from(&self, old: &Identity) -> bool {
        self.crossings.values().any(|c| c.old == *old)
    }

    /// Whether `c` fits: a switch's epoch and new suite, in its window (the
    /// epoch before to the one after); for a document of version 1, a move
    /// made before the switch in the suite it runs on, taken until the
    /// switch's window ends (its machine moves it when the release reaches
    /// it, the others when it reaches them). And a new document made of the
    /// old one: the same recovery commitments and key generation, the old
    /// name as its ancestor. A move by the backup makes key generation 1.
    fn crossing_fits(&self, c: &Crossing, old: &Inception, new: &Inception, backup: bool) -> bool {
        let (window, suite) = match (old.version(), self.cfg.switch) {
            (1, s) => (
                c.epoch <= self.epoch + 1 && s.is_none_or(|s| self.epoch <= s.epoch + 1),
                s.is_none_or(|s| c.epoch < s.epoch) && new.suite() == Some(self.suite_at(c.epoch)),
            ),
            (_, Some(s)) => (c.epoch <= self.epoch + 1 && self.epoch <= c.epoch + 1, c.epoch == s.epoch && new.suite() == Some(s.suite)),
            (_, None) => (false, false),
        };
        let recovery = self.pledges(old).map_or(new.recovery.is_some(), |p| new.recovery == Some(p.recovery));
        let id = old.identity();
        let generation = if backup { 1 } else { self.turns.get(&id).map_or(old.generation(), |t| t.generation) };
        self.rule_known(c.rule)
            && window
            && suite
            && recovery
            && new.version() == 3
            && new.created == c.epoch
            && new.ancestor() == Some(id)
            && new.generation() == generation
            && new.identity().prefix() == Prefix::Faithful
    }

    /// Whether every bridge `old` holds now (for a document of version 1, its
    /// key, or with `backup` its recovery key) signed `c`'s claim, and the new
    /// document's key the whole record.
    fn crossing_signed(&mut self, old: &Inception, new: &Inception, c: &Crossing, signed: &Signed, backup: bool) -> bool {
        let (Some(proofs), Some(suite)) = (proofs_of(signed), new.suite()) else {
            return false;
        };
        let id = old.identity();
        let by_new = (&new.key, suite, domain::REC_CROSS_KEY, &signed.body[..]);
        if let Some(key) = recovery_key(old, signed).filter(|_| backup) {
            // The signing key is `None` once retired: a retirement ends it.
            let (Some(by), Some(_)) = (old.suite(), self.signing_key(&id, old)) else {
                return false;
            };
            return self.key_signed(&proofs, (&key, by, domain::REC_CROSS_RECOVERY, &c.claim())) && self.key_signed(&proofs, by_new);
        }
        if old.version() == 1 {
            let Some((key, by)) = self.signing_key(&id, old) else {
                return false;
            };
            return self.key_signed(&proofs, (&key, by, domain::REC_CROSS, &c.claim())) && self.key_signed(&proofs, by_new);
        }
        let Some(bridges) = self.bridges_now(&id, old) else {
            return false;
        };
        self.proven(&bridges, 0, domain::REC_CROSS, &c.claim(), &proofs, Some(by_new))
    }

    /// Takes a crossing: stores the new document and watches the new name
    /// beside the old one until the old one's last epoch is over
    /// ([`Self::settle_crossings`]). A move by the backup takes the place of
    /// one by the node key: the name that one made goes, and what this node
    /// held of it goes to the backup's.
    pub(crate) fn take_crossing(&mut self, bytes: &[u8]) -> Outcome {
        let Ok(o) = open_canonical::<Crossing>(bytes) else {
            return Outcome::Refused("malformed crossing");
        };
        let (Some(old), Some(new)) = (o.body.document(), o.body.next()) else {
            return Outcome::Refused("a document this build does not read");
        };
        let (old_id, new_id) = (old.identity(), new.identity());
        let backup = recovery_key(&old, &o.signed).is_some();
        let held = self.crossings.iter().find(|(_, c)| c.old == old_id).map(|(n, c)| (*n, c.backup));
        if self.crossings.contains_key(&new_id) || held.is_some_and(|(_, by_backup)| by_backup || !backup) {
            return Outcome::Known;
        }
        if !self.crossing_fits(&o.body, &old, &new, backup) {
            return Outcome::Refused("crossing fails its checks");
        }
        // A node that does not watch the old name (nor the name a move by its
        // node key made) holds nothing to move: the new name reaches it like
        // any other.
        let instead = held.map(|(n, _)| n);
        if self.watch.find(&old_id).is_none() && instead.is_none_or(|n| self.watch.find(&n).is_none()) {
            return Outcome::Known;
        }
        if self.genesis.is_none() {
            return Outcome::Pending;
        }
        if let Err(o) = self.admit_document(&new_id, &new) {
            return o;
        }
        if !self.crossing_signed(&old, &new, &o.body, &o.signed, backup) {
            return Outcome::Refused("crossing signature");
        }
        let Some(at) = self.journal.append(Log::Crossing, bytes) else {
            return Outcome::Refused("storage");
        };
        if self.watch.find(&new_id).is_none() {
            let Some(doc_at) = self.journal.append(Log::Inception, &new.to_bytes()) else {
                return Outcome::Refused("storage");
            };
            let mut entry = Entry::new(new_id, self.epoch, doc_at);
            entry.owner = crate::nodes::owner_of(&new.key);
            // Watched from its first epoch: its leaf of that epoch comes after
            // the crossing, which goes with it.
            entry.since = entry.since.min(u32::try_from(o.body.epoch).unwrap_or(u32::MAX));
            self.watch.insert(entry, true);
        }
        let item = item_id(Kind::Crossing.number(), bytes);
        self.crossings.insert(new_id, Crossed { old: old_id, epoch: o.body.epoch, at, item, backup });
        self.carry_pin(&old_id, new_id);
        if let Some(instead) = instead {
            self.crossings.remove(&instead);
            self.fold(instead, new_id);
            self.refresh_kin();
        }
        self.log(Event::Crossed { identity: old_id, to: new_id, suite: new.suite().map_or(0, |s| s.number()) });
        Outcome::Stored
    }

    /// A pin of `old` holds `new` too.
    fn carry_pin(&mut self, old: &Identity, new: Identity) {
        if self.cfg.pinned.contains(old) && !self.cfg.pinned.contains(&new) {
            self.cfg.pinned.push(new);
        }
    }

    /// Once the first epoch of a new name is over, the old name's entry goes
    /// and what this node held of it goes to the new one: the earlier seen
    /// period and watch start, and every epoch either was present in.
    pub(crate) fn settle_crossings(&mut self) {
        let due: Vec<(Identity, Identity)> = self.crossings.iter().filter(|(_, c)| self.epoch > c.epoch).map(|(new, c)| (*new, c.old)).collect();
        for (new, old) in due {
            self.fold(old, new);
        }
        self.refresh_kin();
    }

    /// The entry of `old` goes, and what this node held of it goes to `new`.
    fn fold(&mut self, old: Identity, new: Identity) {
        // The old name is no node's any more: nothing dials it again.
        self.dht.table.remove(&old);
        let Some(gone) = self.watch.remove(&old) else {
            return;
        };
        self.forget_entry(&gone);
        if let Some(e) = self.watch.find_mut(&new) {
            e.first_seen = e.first_seen.min(gone.first_seen);
            e.since = e.since.min(gone.since);
            e.present = e.present.or(&gone.present);
        }
        if let Some(age) = self.inherited.remove(&old) {
            let held = self.inherited.entry(new).or_insert(age);
            *held = (*held).min(age);
            self.save_ages();
        }
        self.rename_tag(&old, new);
    }

    /// The crossings kept (each was checked when it was taken, so not again).
    pub(crate) fn load_crossings(&mut self) {
        for at in self.journal.positions(Log::Crossing) {
            let Some(b) = self.journal.read(Log::Crossing, at) else {
                continue;
            };
            let Some((o, new)) = open_signed::<Crossing>(&b).ok().and_then(|o| Some((o.clone(), o.body.next()?))) else {
                continue;
            };
            let Some(doc) = o.body.document() else {
                continue;
            };
            let (old, new, backup) = (doc.identity(), new.identity(), recovery_key(&doc, &o.signed).is_some());
            // A move by the backup took the place of one by the node key.
            match self.crossings.iter().find(|(_, c)| c.old == old).map(|(n, c)| (*n, c.backup)) {
                Some((n, false)) if backup => {
                    self.crossings.remove(&n);
                }
                Some(_) => continue,
                None => {}
            }
            self.crossings.insert(new, Crossed { old, epoch: o.body.epoch, at, item: item_id(Kind::Crossing.number(), &b), backup });
            self.carry_pin(&old, new);
        }
    }

    /// The crossing that made `id`, while it is fresh (its window): the nodes
    /// it goes to with the new name's records need it to move the old name.
    pub(crate) fn fresh_crossing(&self, id: &Identity) -> Option<Item> {
        let c = self.crossings.get(id).filter(|c| self.epoch <= c.epoch + 1)?;
        Some(Item { kind: Kind::Crossing.number(), bytes: self.journal.read(Log::Crossing, c.at)? })
    }

    /// Dialled as `t`, the node showed `shown`: gone from the table if it
    /// crossed from `t` to it, else a neighbour that failed.
    pub(crate) fn stated_other(&mut self, conn: ConnId, t: Identity, shown: Option<Identity>) {
        if shown.and_then(|s| self.crossings.get(&s)).is_some_and(|c| c.old == t) {
            self.dht.table.remove(&t);
            return self.drop_conn(conn, "the node goes by its new name");
        }
        self.neighbour_failed(t);
        self.drop_conn(conn, "the node is not the identity it states");
    }
}
