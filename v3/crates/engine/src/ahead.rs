//! Names searched ahead of a switch (spec/stable.md 4.4 and 12.4): once a
//! release names a switch, the document each local identity's crossing (or
//! move) will make is known but for its nonce, so the runtime searches its
//! nonces in spare time for a name that keeps the identity's mark, and the
//! engine keeps where the search stands. The crossing takes the nonce found;
//! a restart goes on from it. An identity of mark 1 needs no search: the
//! first nonce that makes a name the network takes keeps it.

use crate::engine::Engine;
use crate::journal::Journal;
use crate::local::{Local, Unnamed};
use crate::platform::Platform;
use alloc::vec::Vec;
use n333_crypto::bridge::Roots;
use n333_crypto::{Seed, Suite};
use n333_wire::{Identity, Inception, MARK_STEP};

/// What a search for a name starts from: the identity's seed, document and
/// roots, and where its step goes. The new document's key and bridge roots
/// (a move of version 1 derives every bridge key) are seconds of work, so
/// they are made on the search's thread, never on the node's loop.
pub struct Unmade {
    seed: Seed,
    inception: Inception,
    suite: Suite,
    roots: Option<Roots>,
    /// The suite and key generation a crossing goes to; `None`: a move of
    /// version 1.
    to: Option<(Suite, u8)>,
    created: u64,
}

impl core::fmt::Debug for Unmade {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        f.debug_struct("Unmade").field("old", &self.inception.identity()).field("to", &self.to).field("created", &self.created).finish_non_exhaustive()
    }
}

impl Unmade {
    /// The document before its nonce: what the search hashes.
    #[must_use]
    pub fn unnamed(self) -> Option<Unnamed> {
        let l = Local::open_in(self.seed, self.inception, self.suite, self.roots);
        match self.to {
            None => Some(l.unnamed_upgrade(self.created)),
            Some((suite, generation)) => l.unnamed_cross(suite, self.created, generation),
        }
    }
}

/// The storage key of where the search for `old`'s next name stands.
fn named_key(old: &Identity) -> alloc::string::String {
    alloc::format!("named-{old}")
}

/// Where a search for a document's nonce stands.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Named {
    /// The epoch the document is made in (its `created`): the switch's for a
    /// crossing, the epoch the search began for a move of version 1.
    pub created: u64,
    /// The best nonce found: the first that reaches the threes wanted once
    /// `complete`, else the one with the most threes so far.
    pub nonce: u64,
    /// How many threes its name starts with.
    pub threes: u8,
    /// Every nonce from the start of the search below this one was tried.
    pub upto: u64,
    /// Whether `nonce` is the first that reaches the threes wanted.
    pub complete: bool,
    /// The name it makes, once known (the search learns it by building the
    /// document's chain when it ends).
    pub name: Option<Identity>,
}

/// Bytes of a stored [`Named`].
const NAMED_LEN: usize = 8 + 8 + 1 + 8 + 1 + 32;

impl Named {
    /// Its stored form (fixed, big-endian).
    #[must_use]
    pub fn to_bytes(&self) -> Vec<u8> {
        let mut out = Vec::with_capacity(NAMED_LEN);
        out.extend_from_slice(&self.created.to_be_bytes());
        out.extend_from_slice(&self.nonce.to_be_bytes());
        out.push(self.threes);
        out.extend_from_slice(&self.upto.to_be_bytes());
        out.push(u8::from(self.complete));
        out.extend_from_slice(&self.name.map_or([0; 32], |n| n.0));
        out
    }

    /// Reads [`Self::to_bytes`].
    #[must_use]
    pub fn from_bytes(b: &[u8]) -> Option<Self> {
        let u = |at: usize| Some(u64::from_be_bytes(b.get(at..at + 8)?.try_into().ok()?));
        (b.len() == NAMED_LEN).then_some(())?;
        let name: [u8; 32] = b.get(26..58)?.try_into().ok()?;
        Some(Self {
            created: u(0)?,
            nonce: u(8)?,
            threes: *b.get(16)?,
            upto: u(17)?,
            complete: *b.get(25)? == 1,
            name: (name != [0; 32]).then_some(Identity(name)),
        })
    }

    /// Whether `self` stands further than `other`: complete, or more threes,
    /// or as many and further searched.
    #[must_use]
    pub fn better_than(&self, other: &Self) -> bool {
        (self.complete, self.threes, self.upto, self.name.is_some()) > (other.complete, other.threes, other.upto, other.name.is_some())
    }
}

/// A name a crossing of a local identity will need, while a switch is ahead.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Ahead {
    /// The name it leaves.
    pub old: Identity,
    /// The epoch the new document is made in.
    pub created: u64,
    /// The threes that keep the old name's mark.
    pub want: u8,
    /// Where the search stands, if it began.
    pub found: Option<Named>,
}

/// The epochs before a switch from which a move of version 1 waiting for its
/// search is made with the best name found: the others take a move until the
/// switch's window ends, so two epochs leave it time to spread.
pub(crate) const MOVE_LATEST: u64 = 2;

impl<J: Journal, P: Platform> Engine<J, P> {
    /// The names this node's crossings will need, oldest local first: one per
    /// live local identity of mark 2 or more that has a step ahead of a named
    /// switch (the move of a document of version 1, else the crossing).
    #[must_use]
    pub fn names_ahead(&self) -> Vec<Ahead> {
        let Some(s) = self.cfg.switch.filter(|s| self.epoch < s.epoch && self.cfg.cross_here) else {
            return Vec::new();
        };
        let mut out = Vec::new();
        for (i, l) in self.locals.iter().enumerate() {
            if !self.live(i) || l.id.mark() < 2 {
                continue;
            }
            let found = self.named(&l.id);
            let created = if l.inception.version() == 1 {
                found.map_or(self.epoch, |n| n.created)
            } else if l.suite() != s.suite && self.bridges_now(&l.id, &l.inception) == l.bridge_commitments() {
                s.epoch
            } else {
                continue;
            };
            out.push(Ahead { old: l.id, created, want: l.id.mark() * MARK_STEP, found: found.filter(|n| n.created == created) });
        }
        out
    }

    /// What the document the step of `a` will make comes from, for the
    /// runtime's search to make on its own thread ([`Unmade::unnamed`]).
    /// `None` once the identity is not a live local one, or holds no roots
    /// to cross with.
    #[must_use]
    pub fn unnamed_ahead(&self, a: &Ahead) -> Option<Unmade> {
        let s = self.cfg.switch?;
        let l = self.locals.iter().enumerate().find(|(i, l)| l.id == a.old && self.live(*i)).map(|(_, l)| l)?;
        let v1 = l.inception.version() == 1;
        let to = (!v1).then(|| (s.suite, self.generation(&l.id)));
        if to.is_some() && (l.roots().is_none() || l.inception.recovery.is_none()) {
            return None;
        }
        Some(Unmade { seed: l.seed().clone(), inception: l.inception, suite: l.suite(), roots: l.roots().cloned(), to, created: a.created })
    }

    /// Where the search for `old`'s next name stands, if it began.
    #[must_use]
    pub fn named(&self, old: &Identity) -> Option<Named> {
        self.journal.get(&named_key(old)).and_then(|b| Named::from_bytes(&b))
    }

    /// Keeps `n` as where the search for `old`'s next name stands, when it
    /// stands further than what is kept (or is for another document).
    pub fn set_named(&mut self, old: &Identity, n: Named) {
        if self.named(old).is_none_or(|k| k.created != n.created || n.better_than(&k)) {
            self.journal.put(&named_key(old), &n.to_bytes());
        }
    }

    /// For the step of local identity `id` (made in `epoch` unless the
    /// search fixed another), whether to make it now and with which nonce:
    /// a move of version 1 of mark 2 or more waits for its search until
    /// [`MOVE_LATEST`] epochs before the switch; a crossing takes the nonce
    /// found for its epoch, whatever the search reached.
    pub(crate) fn nonce_for(&self, id: &Identity, v1: bool, epoch: u64) -> Option<(u64, Option<u64>)> {
        let found = self.named(id);
        if !v1 {
            return Some((epoch, found.filter(|n| n.created == epoch).map(|n| n.nonce)));
        }
        if id.mark() < 2 {
            return Some((epoch, None));
        }
        let last = self.cfg.switch.is_some_and(|s| epoch + MOVE_LATEST >= s.epoch);
        match found {
            Some(n) if n.complete || last => Some((n.created, Some(n.nonce))),
            None if last => Some((epoch, None)),
            _ => None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_named_round_trips_and_the_further_one_wins() {
        let n = Named { created: 9, nonce: (7 << 32) + 5, threes: 6, upto: 1 << 33, complete: true, name: None };
        assert_eq!(Named::from_bytes(&n.to_bytes()), Some(n));
        let named = Named { name: Some(Identity([0x33; 32])), ..n };
        assert_eq!(Named::from_bytes(&named.to_bytes()), Some(named));
        assert!(named.better_than(&n));
        assert_eq!(Named::from_bytes(&[0; 3]), None);
        let fewer = Named { threes: 5, complete: false, ..n };
        assert!(n.better_than(&fewer) && !fewer.better_than(&n));
        assert!(Named { upto: n.upto + 1, ..fewer }.better_than(&fewer));
    }
}
