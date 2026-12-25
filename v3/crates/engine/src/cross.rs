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
//!
//! An identity of version 2 or 3 goes on under a new name whenever its holder
//! wants, signed by its backup (spec/stable.md 12.9, [`crate::rename`]): no
//! window ends such a move. A node that watched the old name moves what it
//! holds of it; one that knows only the new name keeps the record too and
//! shows which name it was before.

use crate::accept::Outcome;
use crate::command::{ConnId, Event};
use crate::conn::Purpose;
use crate::engine::Engine;
use crate::journal::{Journal, Log};
use crate::platform::Platform;
use crate::rotate::Turn;
use alloc::vec::Vec;
use n333_crypto::{Digest, PublicKey, domain};
use n333_msg::{Crossing, Find, Hello, Item, item_id, open_canonical, open_signed, proofs_of};
use n333_roll::Entry;
use n333_wire::{Frame, Identity, Inception, Kind, Prefix, Signed};

/// How many crossings back a name is followed: an identity of version 1
/// moves once before a switch and crosses at it; a few more leave room for
/// switches to come.
const HOPS: usize = 4;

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
    /// Who signed it.
    pub by: By,
}

impl Crossed {
    /// Whether it is a move to a new name, which only a peer that lists
    /// [`n333_wire::CAP_RENAME`] is sent.
    pub(crate) const fn renames(&self) -> bool {
        matches!(self.by, By::Renamer)
    }
}

/// Who signed a crossing.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum By {
    /// The bridges the node holds, or the node key of a document of version 1.
    Node,
    /// The backup's recovery key (a document of version 1).
    Recovery,
    /// The key the backup's recovery bridges name (spec/stable.md 12.9).
    Renamer,
}

impl By {
    /// Who signed the crossing of `old` in `signed`, read without checking
    /// the signatures.
    fn of(old: &Inception, signed: &Signed) -> Self {
        if recovery_key(old, signed).is_some() {
            Self::Recovery
        } else if crate::rename::renamer(old, signed).is_some() {
            Self::Renamer
        } else {
            Self::Node
        }
    }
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
        c.by != By::Node || self.epoch <= c.epoch + 1 || self.cfg.switch.is_some_and(|s| c.epoch < s.epoch && self.epoch <= s.epoch + 1)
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

    /// The names `id` went by before, the last one first.
    pub(crate) fn names_before(&self, id: &Identity) -> Vec<Identity> {
        self.made_by(id).into_iter().map(|(_, c)| c.old).collect()
    }

    /// Whether `old` crossed, as far as this node knows.
    pub(crate) fn crossed_from(&self, old: &Identity) -> bool {
        self.crossings.values().any(|c| c.old == *old)
    }

    /// The newest name `id` crossed to, as far as this node knows.
    #[must_use]
    pub fn name_now(&self, id: &Identity) -> Option<Identity> {
        let next = |at: Identity| self.crossings.iter().find(|(_, c)| c.old == at).map(|(new, _)| *new);
        // A switch a few years apart: the walk is short.
        core::iter::successors(next(*id), |at| next(*at)).take(16).last()
    }

    /// Whether `c` fits: a switch's epoch and new suite, in its window (the
    /// epoch before to the one after); for a document of version 1, a move
    /// made before the switch in the suite it runs on, taken until the
    /// switch's window ends (its machine moves it when the release reaches
    /// it, the others when it reaches them). And a new document made of the
    /// old one: the same recovery commitments and key generation, the old
    /// name as its ancestor. A move by the backup of a document of version 1
    /// makes key generation 1; a move to a new name ([`Self::rename_fits`])
    /// has rules of its own.
    fn crossing_fits(&self, c: &Crossing, old: &Inception, new: &Inception, by: By) -> bool {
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
        let generation = if by == By::Recovery { 1 } else { self.turns.get(&id).map_or(old.generation(), |t| t.generation) };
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
    fn crossing_signed(&mut self, old: &Inception, new: &Inception, c: &Crossing, signed: &Signed, by: By) -> bool {
        if by == By::Renamer {
            return self.rename_signed(old, signed);
        }
        let backup = by == By::Recovery;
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
        let by = By::of(&old, &o.signed);
        let item = item_id(Kind::Crossing.number(), bytes);
        let held = self.crossings.iter().find(|(_, c)| c.old == old_id).map(|(n, c)| (*n, *c));
        if self.crossings.contains_key(&new_id) || held.is_some_and(|(n, c)| !self.gives_way(&n, &c, (by, o.body.epoch, item))) {
            return Outcome::Known;
        }
        let fits = match by {
            By::Renamer => self.rename_fits(&o.body, &old, &new),
            _ if self.crossing_fits(&o.body, &old, &new, by) => Outcome::Stored,
            _ => Outcome::Refused("crossing fails its checks"),
        };
        if fits != Outcome::Stored {
            return fits;
        }
        let instead = held.map(|(n, _)| n);
        if let Some(no_use) = self.no_use_for(&[Some(old_id), instead], &new_id, by) {
            return no_use;
        }
        if let Err(o) = self.admit_document(&new_id, &new) {
            return o;
        }
        if !self.crossing_signed(&old, &new, &o.body, &o.signed, by) {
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
        self.crossings.insert(new_id, Crossed { old: old_id, epoch: o.body.epoch, at, item, by });
        self.carry_pin(&old_id, new_id);
        self.moved_to(old_id, new_id, instead);
        self.log(Event::Crossed { identity: old_id, to: new_id, suite: new.suite().map_or(0, |s| s.number()) });
        Outcome::Stored
    }

    /// What becomes of a crossing from the names `from` to `new` that this
    /// node has no use for now. A node that does not watch the old name (nor
    /// the name a move by its node key made) holds nothing to move: the new
    /// name reaches it like any other. A move to a new name is kept for that
    /// name too, so it waits until the name is watched.
    fn no_use_for(&self, from: &[Option<Identity>], new: &Identity, by: By) -> Option<Outcome> {
        let watched = |id: &Identity| self.watch.find(id).is_some();
        if self.genesis.is_none() {
            return Some(Outcome::Pending);
        }
        match (from.iter().flatten().any(watched), by) {
            (true, _) => None,
            (false, By::Renamer) => (!watched(new)).then_some(Outcome::Pending),
            (false, _) => Some(Outcome::Known),
        }
    }

    /// Whether the held crossing `c` of a name (to `new`) gives way to
    /// another of the same name, signed by `by` for `epoch` with item id
    /// `item`: one by the node to one by the backup, and of two moves to a new
    /// name (one backup on two machines) the one of the earlier epoch to that of
    /// the later, or, in one epoch, the smaller item id to the greater, unless its
    /// new name moved on already. So every node ends at one name whichever came
    /// to it first.
    fn gives_way(&self, new: &Identity, c: &Crossed, (by, epoch, item): (By, u64, u64)) -> bool {
        match (c.by, by) {
            (By::Node, By::Recovery | By::Renamer) => true,
            (By::Renamer, By::Renamer) => (epoch, item) > (c.epoch, c.item) && !self.crossed_from(new),
            _ => false,
        }
    }

    /// `old` goes by `new` now, and so does `instead`, a move by the node key
    /// that a move by the backup wins over: its name folds into `new`.
    fn moved_to(&mut self, old: Identity, new: Identity, instead: Option<Identity>) {
        self.redirect(old, new);
        if let Some(instead) = instead {
            self.redirect(instead, new);
            self.crossings.remove(&instead);
            self.fold(instead, new);
            self.refresh_kin();
        }
    }

    /// The node of `old` goes by `new` now: whatever would dial `old` dials
    /// `new` at the same address and key, so no dial meets a name that moved
    /// (the new name's own address record, when it comes, takes over). The
    /// neighbours, the epoch's pushes and the DHT table all change at once.
    fn redirect(&mut self, old: Identity, new: Identity) {
        if self.is_local(&old) || self.is_local(&new) {
            return;
        }
        if let Some(addr) = self.reachable.remove(&old) {
            self.reachable.entry(new).or_insert(addr);
        }
        if let Some(key) = self.keys.remove(&old) {
            self.keys.entry(new).or_insert(key);
        }
        if self.doors.through.remove(&old) {
            self.doors.through.insert(new);
        }
        if let Some(c) = self.dht.table.get(&old).copied() {
            self.dht.table.remove(&old);
            self.dht.table.insert(n333_dht::Contact::new(new, c.addr));
        }
        for n in &mut self.nb.chosen {
            if *n == old {
                *n = new;
            }
        }
        self.nb.chosen.dedup();
        for p in self.pushes.iter_mut().filter(|p| p.target == old) {
            (p.target, p.addr, p.busy) = (new, None, false);
        }
    }

    /// The crossings that made `new`, newest first, as far back as this node
    /// holds them ([`HOPS`] at most).
    pub(crate) fn made_by(&self, new: &Identity) -> Vec<(Identity, &Crossed)> {
        let mut out = Vec::new();
        let mut at = *new;
        while out.len() < HOPS {
            let Some(c) = self.crossings.get(&at) else {
                break;
            };
            out.push((at, c));
            at = c.old;
        }
        out
    }

    /// The crossings by which `old` became a name of this node, oldest
    /// first, whenever they came: a Find for the old name carries them, so a
    /// node that dialled it before it held them moves to the name this node
    /// goes by now on that very connection ([`Self::stated_other`],
    /// [`Self::find_hello`]), however many crossings back the name it dialled
    /// is. Only a node that dialled a name gone by asks for it, so it costs
    /// nobody else. One that does not take moves to a new name (`renames`)
    /// gets none that hold one.
    pub(crate) fn own_crossings(&self, old: &Identity, renames: bool) -> Vec<Item> {
        for l in &self.locals {
            let chain = self.made_by(&l.id);
            if let Some(i) = chain.iter().position(|(_, c)| c.old == *old) {
                let back = chain.get(..=i).unwrap_or_default().iter().rev();
                if !renames && back.clone().any(|(_, c)| c.renames()) {
                    return Vec::new();
                }
                return back.filter_map(|(_, c)| Some(Item { kind: Kind::Crossing.number(), bytes: self.journal.read(Log::Crossing, c.at)? })).collect();
            }
        }
        Vec::new()
    }

    /// Whether this node took crossings that led from `old` to `new`.
    pub(crate) fn crossed_to(&self, old: &Identity, new: &Identity) -> bool {
        self.made_by(new).iter().any(|(_, c)| c.old == *old)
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
            let (old, new, by) = (doc.identity(), new.identity(), By::of(&doc, &o.signed));
            let item = item_id(Kind::Crossing.number(), &b);
            // The one that took the place of another, whichever is read first.
            match self.crossings.iter().find(|(_, c)| c.old == old).map(|(n, c)| (*n, *c)) {
                Some((n, c)) if self.gives_way(&n, &c, (by, o.body.epoch, item)) => {
                    self.crossings.remove(&n);
                }
                Some(_) => continue,
                None => {}
            }
            self.crossings.insert(new, Crossed { old, epoch: o.body.epoch, at, item, by });
            self.carry_pin(&old, new);
        }
    }

    /// The crossing that made `id`, while it is fresh (its window): the nodes
    /// it goes to with the new name's records need it to move the old name.
    /// `renames`: they take a move to a new name.
    pub(crate) fn fresh_crossing(&self, id: &Identity, renames: bool) -> Option<Item> {
        self.crossings.get(id).filter(|c| self.epoch <= c.epoch + 1)?;
        self.held_crossing(id, renames)
    }

    /// The crossing that made `id`, however long ago.
    pub(crate) fn held_crossing(&self, id: &Identity, renames: bool) -> Option<Item> {
        let c = self.crossings.get(id).filter(|c| renames || !c.renames())?;
        Some(Item { kind: Kind::Crossing.number(), bytes: self.journal.read(Log::Crossing, c.at)? })
    }

    /// Dialled as `t`, the node showed another name. If this node took a
    /// crossing from `t` to it (the dial went out before), the connection
    /// goes on under the new name. Any other name may be `t`'s new one whose
    /// crossing has not come yet (a node first started on the release that
    /// moves it dials the names it held): the connection stays, and a Find
    /// for the dialled name asks the node for the crossing from it
    /// ([`Self::own_crossing`], [`Self::renamed_found`]); a node that shows
    /// a third name is a neighbour that failed.
    pub(crate) fn stated_other(&mut self, conn: ConnId, t: Identity, h: Hello) {
        let shown = h.identity;
        let crossed = shown.is_some_and(|s| self.crossed_to(&t, &s));
        if let (Some(_), Some(c)) = (shown, self.conns.get_mut(&conn).filter(|c| c.renamed.is_none())) {
            let reply = !c.hello_sent;
            (c.peer, c.renamed) = (Some(h), Some(t));
            if reply {
                self.send_hello(conn);
            }
            if crossed {
                return self.renamed_found(conn, true);
            }
            return self.send(conn, &Frame::of(Kind::Find.number(), &Find { target: t.0 }));
        }
        self.neighbour_failed(t);
        self.drop_conn(conn, "the node is not the identity it states");
    }

    /// The node dialled as an old name showed another (and answered the Find
    /// for it): if a crossing from the old name to it came, the connection
    /// goes on as one to the new name (and every dial already goes there,
    /// [`Self::redirect`]); else the node is not the one dialled (`carried`:
    /// its answer held a crossing, for the log).
    pub(crate) fn renamed_found(&mut self, conn: ConnId, carried: bool) {
        let Some(c) = self.conns.get_mut(&conn) else {
            return;
        };
        let (Some(t), Some(s)) = (c.renamed.take(), c.peer.as_ref().and_then(|h| h.identity)) else {
            return;
        };
        if !self.crossed_to(&t, &s) {
            self.neighbour_failed(t);
            let why = if carried {
                "the node is not the identity it states: the crossing it sent does not take"
            } else {
                "the node is not the identity it states: it sent no crossing from the name dialled"
            };
            return self.drop_conn(conn, why);
        }
        let Some(c) = self.conns.get_mut(&conn) else {
            return;
        };
        c.purpose = match c.purpose {
            Purpose::Push(_) => Purpose::Push(s),
            Purpose::Reconcile(_) => Purpose::Reconcile(s),
            Purpose::Ask(_) => Purpose::Ask(s),
            ref other => other.clone(),
        };
        self.went_on_as(conn, s);
    }
}
