//! Moving an identity to a new name (spec/stable.md 12.9): the holder of the
//! backup says "from now on I am this name", at any time and as often as wanted
//! (a new name, or one with more threes), and every node that watches the old
//! name goes on with the new one.
//!
//! The record is a crossing (kind 111) and nothing else of it is new but who
//! signs: the recovery bridges the old document commits to name one key with
//! their leaf 0, which signs nothing else ever, and that key
//! ([`Backup::renamer`]) signs the whole record. A copy of the node's folder
//! holds neither, so it moves nothing. The new document keeps the identity's key,
//! bridges and recovery commitments, so its other nodes and its backup go on
//! as they are; its chain is a new one ([`crate::Local::unnamed_rename`]).
//!
//! A build before this one refuses the record and is sent none
//! ([`n333_wire::CAP_RENAME`]): it meets the new name as one that just came.

use crate::accept::Outcome;
use crate::command::ConnId;
use crate::engine::Engine;
use crate::journal::{Journal, Log};
use crate::platform::Platform;
use crate::recover::{KeySign, deterministic};
use alloc::vec::Vec;
use n333_crypto::bridge::{commitment, family_of, sign_all};
use n333_crypto::{BRIDGE_FAMILIES, Backup, PublicKey, Suite, domain};
use n333_msg::{Crossing, Item, Items, Proof, bound, proofs, proofs_of, seal_proofs};
use n333_rules::RECORD_LIFE;
use n333_wire::{Frame, Identity, Inception, Kind, Prefix, Signed, encode};

/// The leaf of the recovery bridges that names the key ([`crate::recover`]
/// uses the others).
const LEAF: u32 = 0;

/// The nodes remembered as told of a move; past it they are told again.
const MAX_TOLD: usize = 333;

/// What a move to a new name is made of besides the backup and the two
/// documents.
#[derive(Clone, Copy, Debug)]
pub struct Rename<'a> {
    /// The document of the name it leaves.
    pub old: &'a Inception,
    /// The network.
    pub network: &'a Identity,
    /// The rule number to write.
    pub rule: u16,
}

/// The record that moves `to.old` to `next`, the identity
/// [`crate::Local::unnamed_rename`] makes. `None` when the recovery bridges of
/// `backup` are not the ones `to.old` commits to.
#[must_use]
pub fn rename_record(backup: &Backup, to: &Rename<'_>, next: &Inception) -> Option<Vec<u8>> {
    rename_with(backup, to, next, &mut deterministic)
}

/// [`rename_record`] with the key's signature made by `key_sign`.
#[must_use]
pub fn rename_with(backup: &Backup, to: &Rename<'_>, next: &Inception, key_sign: KeySign<'_>) -> Option<Vec<u8>> {
    let roots = backup.recovery_roots();
    if to.old.recovery != Some(roots.commitments()) {
        return None;
    }
    let body = Crossing { rule: to.rule, inception: to.old.to_bytes().to_vec(), epoch: next.created, to: next.to_bytes().to_vec() };
    let key = backup.renamer();
    let public = key.public();
    let mut all = proofs(sign_all(&roots, &BRIDGE_FAMILIES, LEAF, &bound(domain::REC_RENAME_KEY, to.network), &public.0)?);
    let (scheme, signature) = key_sign(&key, &bound(domain::REC_RENAME, to.network), &encode(&body))?;
    all.push(Proof { scheme, public: public.0.to_vec(), signature });
    Some(encode(&seal_proofs(&body, &all)))
}

/// The key that signed a move of `old` to a new name, when `signed` holds a
/// signature of one of the recovery bridges `old` commits to. Read without
/// checking the signatures.
pub(crate) fn renamer(old: &Inception, signed: &Signed) -> Option<PublicKey> {
    let (recovery, all) = (old.recovery?, proofs_of(signed)?);
    let named =
        |p: &Proof| family_of(p.scheme).is_some_and(|f| BRIDGE_FAMILIES.into_iter().zip(recovery).any(|(b, c)| b == f && commitment(f, &p.public) == c));
    if !all.iter().any(named) {
        return None;
    }
    let scheme = Suite::Two.scheme().number();
    all.into_iter().find(|p| p.scheme == scheme).and_then(|p| Some(PublicKey(p.public.try_into().ok()?)))
}

impl<J: Journal, P: Platform> Engine<J, P> {
    /// Whether `c`, a move of `old` to the name of `new`, fits
    /// ([`Outcome::Stored`]): made since the old document and no later than the
    /// epoch after this node's, in the suite the network ran on then, which the
    /// identity runs on; the new document of version 3 with the old one's
    /// height and recovery commitments, the key, generation and bridges the
    /// identity has now, and a chain of its own. [`Outcome::Pending`] while its
    /// generation is one this node has not seen the recovery to.
    pub(crate) fn rename_fits(&self, c: &Crossing, old: &Inception, new: &Inception) -> Outcome {
        let refused = Outcome::Refused("a move to a new name fails its checks");
        let id = old.identity();
        let made = self.cfg.renames
            && self.rule_known(c.rule)
            && (old.created..=self.epoch + 1).contains(&c.epoch)
            && old.created >= self.floor()
            && id.prefix() == Prefix::Faithful;
        let document = new.version() == 3
            && new.created == c.epoch
            && new.height == old.height
            && new.recovery == old.recovery
            && new.anchor != old.anchor
            && new.ancestor() == Some(id)
            && new.identity().prefix() == Prefix::Faithful;
        // `None` once retired: a retirement ends the identity.
        let (Some((key, suite)), true, true) = (self.signing_key(&id, old), made, document) else {
            return refused;
        };
        let generation = self.turns.get(&id).map_or(old.generation(), |t| t.generation);
        if new.generation() > generation {
            return Outcome::Pending;
        }
        let same = new.generation() == generation && new.key == key && new.suite() == Some(suite) && new.bridges == self.bridges_now(&id, old);
        if same { Outcome::Stored } else { refused }
    }

    /// Sends a node this one pushed to the moves to a new name that made the
    /// names it runs or prays for, once each run, for as long as somebody may still list the
    /// old name ([`RECORD_LIFE`]). A push goes out before the other side says it
    /// takes them, and a node behind a router is seldom asked for its records, so
    /// without this whether anybody hears of its move is luck.
    pub(crate) fn tell_moves(&mut self, conn: ConnId) {
        let peer = self.conns.get(&conn).and_then(|c| c.peer.as_ref()).and_then(|h| h.identity);
        let Some(peer) = peer.filter(|p| self.takes_renames(conn) && !self.told.contains(p)) else { return };
        let mut ids: Vec<Identity> = self.locals.iter().map(|l| l.id).collect();
        ids.extend(self.praying_guests());
        let mut news = Vec::new();
        for id in ids {
            // Oldest first: a node that knows the first name follows them all.
            let moves = self.made_by(&id).into_iter().rev().filter(|(_, c)| c.renames() && self.epoch <= c.epoch + RECORD_LIFE);
            news.extend(moves.filter_map(|(_, c)| self.journal.read(Log::Crossing, c.at)));
        }
        if news.is_empty() {
            return;
        }
        if self.told.len() >= MAX_TOLD {
            self.told.clear();
        }
        self.told.insert(peer);
        // One a frame, as records of 39 KB go everywhere.
        for bytes in news {
            self.send(conn, &Frame::of(Kind::Items.number(), &Items { items: alloc::vec![Item { kind: Kind::Crossing.number(), bytes }] }));
        }
    }

    /// Whether every recovery bridge of `old` named the key in `signed` with
    /// leaf 0, and that key signed the whole record.
    pub(crate) fn rename_signed(&mut self, old: &Inception, signed: &Signed) -> bool {
        let (Some(recovery), Some(proofs), Some(key)) = (old.recovery, proofs_of(signed), renamer(old, signed)) else {
            return false;
        };
        self.proven(&recovery, LEAF, domain::REC_RENAME_KEY, &key.0, &proofs, Some((&key, Suite::Two, domain::REC_RENAME, &signed.body)))
    }
}
