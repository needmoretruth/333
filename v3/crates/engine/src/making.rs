//! Crossings made ahead (spec/stable.md 12.4). Everything a crossing is made
//! of is known once a release names its switch: the new document, the
//! checkpoints of its first chain and every signature. Building the chain and
//! signing take seconds (15 s an identity on a loaded machine at height 20),
//! and a node's loop that does that at the switch answers nobody meanwhile,
//! so its crossing comes after the window others take it in. The node's
//! program makes each one on another thread long before ([`Making::make`],
//! handed out by [`Engine::next_job`]) and hands it back; at the switch the
//! loop only sends it, with the new name's first address record, signed then
//! too (a signature of suite 2 takes 5 s on a loaded machine). The nonce is
//! the one the name's search found ([`Engine::nonce_for`]), so the name keeps
//! its mark; a crossing made with a nonce the search has since passed is made
//! again. A board's computer makes the same steps for it (`n333-zero`).

use crate::ahead::MOVE_LATEST;
use crate::crossing::{Move, crossing_with};
use crate::engine::{Engine, Switch};
use crate::journal::Journal;
use crate::local::Local;
use crate::platform::Platform;
use crate::recover::KeySign;
use alloc::vec::Vec;
use n333_crypto::bridge::Roots;
use n333_crypto::{Digest, Seed, Suite, domain};
use n333_msg::{Address, bound};
use n333_wire::{Identity, Inception, Signed, encode};

/// Where an identity of document `inception`, running on `suite`, goes next on
/// a build that names `switch`, seen at epoch `now`: the suite and the epoch
/// the new document is made in. A document of version 1 moves in its own
/// suite, before the switch only; any other not on the switch's suite crosses
/// at the switch's epoch. `None` when it stays.
#[must_use]
pub fn next_move(inception: &Inception, suite: Suite, switch: Switch, now: u64) -> Option<(Suite, u64)> {
    if inception.version() == 1 { (now < switch.epoch).then_some((suite, now)) } else { (suite != switch.suite).then_some((switch.suite, switch.epoch)) }
}

/// A crossing to make off the loop: a copy of what a local identity's next
/// move is made from ([`next_move`]).
pub struct Making {
    seed: Seed,
    inception: Inception,
    suite: Suite,
    roots: Option<Roots>,
    to: Suite,
    epoch: u64,
    generation: u8,
    network: Identity,
    rule: u16,
    /// The nonce the new document takes, when a search ahead found one that
    /// keeps the name's mark (spec/stable.md 4.4); `None` takes the first
    /// that makes a name the network takes.
    pub nonce: Option<u64>,
    /// The new name's first address record, its document left out, when one
    /// is signed with it.
    stated: Option<Address>,
}

impl core::fmt::Debug for Making {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        write!(f, "Making({} at {})", self.inception.identity(), self.epoch)
    }
}

impl Making {
    /// The next move of `local` to `to` (suite, epoch) at key generation
    /// `generation`, on network `network` under rule `rule`.
    #[must_use]
    pub fn of(local: &Local, to: (Suite, u64), generation: u8, network: Identity, rule: u16) -> Self {
        let (seed, inception, suite, roots) = (local.seed().clone(), local.inception, local.suite(), local.roots().cloned());
        Self { seed, inception, suite, roots, to: to.0, epoch: to.1, generation, network, rule, nonce: None, stated: None }
    }

    /// The name that moves.
    #[must_use]
    pub fn old(&self) -> Identity {
        self.inception.identity()
    }

    /// The epoch the new document is made in.
    #[must_use]
    pub const fn epoch(&self) -> u64 {
        self.epoch
    }

    /// Makes the crossing, the keys' proofs by `key_sign`: seconds of work,
    /// for another thread. `None` when it cannot be made (no bridges held, or
    /// a chosen nonce that does not keep the node's number and the `333`).
    #[must_use]
    pub fn make(self, key_sign: KeySign<'_>) -> Option<Ready> {
        let local = Local::open_in(self.seed, self.inception, self.suite, self.roots);
        let to = Move { suite: self.to, epoch: self.epoch, generation: self.generation, network: &self.network, rule: self.rule, nonce: self.nonce };
        let (record, next, marks) = crossing_with(&local, &to, key_sign)?;
        // Made here, so the loop that takes the new name does not make them.
        let _ = next.bridge_commitments();
        let bridges = local.bridge_commitments();
        let address = match self.stated {
            Some(a) => {
                let body = encode(&Address { inception: next.inception.to_bytes().to_vec(), ..a });
                let (scheme, signature) = key_sign(next.key(), &bound(domain::REC_ADDR, &self.network), &body)?;
                Some(encode(&Signed { body, scheme, signature }))
            }
            None => None,
        };
        let (from, suite, epoch, generation, nonce) = (self.inception, self.to, self.epoch, self.generation, self.nonce);
        Some(Ready { from, bridges, suite, epoch, generation, nonce, record, next, marks, address })
    }
}

/// A crossing made ahead: the record, the identity it goes on as and the
/// checkpoints of its first chain, with what it was made from.
#[derive(Debug)]
pub struct Ready {
    from: Inception,
    bridges: Option<[Digest; 2]>,
    suite: Suite,
    epoch: u64,
    generation: u8,
    nonce: Option<u64>,
    record: Vec<u8>,
    next: Local,
    marks: Vec<u8>,
    /// The new name's first address record, when one was asked for.
    address: Option<Vec<u8>>,
}

impl Ready {
    /// The bytes it holds beside itself.
    pub(crate) fn len(&self) -> usize {
        self.record.len() + self.marks.len() + self.address.as_ref().map_or(0, Vec::len)
    }

    /// The identity it goes on as.
    #[must_use]
    pub const fn next(&self) -> &Local {
        &self.next
    }

    /// The record, the identity and the checkpoints.
    #[must_use]
    pub fn parts(self) -> (Vec<u8>, Local, Vec<u8>) {
        (self.record, self.next, self.marks)
    }

    /// The new name's first address record, taken out.
    pub(crate) const fn address(&mut self) -> Option<Vec<u8>> {
        self.address.take()
    }

    /// Whether it is still the move `local` makes to `suite` at epoch `at`,
    /// key generation `generation` and nonce `nonce`: made from its document
    /// and bridges now, and (a move of version 1, made in any epoch before)
    /// at that epoch.
    pub(crate) fn fits(&self, local: &Local, suite: Suite, at: u64, generation: u8, nonce: Option<u64>) -> bool {
        let epoch = if self.from.version() == 1 { self.epoch <= at } else { self.epoch == at };
        let same = self.suite == suite && self.generation == generation && self.nonce == nonce;
        self.from == local.inception && self.bridges == local.bridge_commitments() && same && epoch
    }
}

impl<J: Journal, P: Platform> Engine<J, P> {
    /// The next crossing of a local identity to make ahead, off the loop:
    /// one a live identity will make ([`next_move`]) with the nonce its
    /// name's search found, that none was made for with that nonce. A
    /// crossing of a marked name waits for its search until the last epochs
    /// before the switch, as a move does ([`Self::nonce_for`]). `None` before
    /// the first epoch, without a switch, and on a node that does not make
    /// its own ([`crate::Config::cross_here`]).
    pub(crate) fn next_making(&self) -> Option<Making> {
        let (network, switch) = (self.genesis.filter(|_| self.cfg.cross_here)?, self.cfg.switch?);
        let epoch = self.began.map(|_| self.epoch)?;
        let last = epoch + MOVE_LATEST >= switch.epoch;
        self.locals.iter().enumerate().filter(|(i, _)| self.live(*i)).find_map(|(i, l)| {
            let (suite, at) = next_move(&l.inception, l.suite(), switch, epoch)?;
            let v1 = l.inception.version() == 1;
            let held = v1 || self.bridges_now(&l.id, &l.inception) == l.bridge_commitments();
            let searched = v1 || last || l.id.mark() < 2 || self.named(&l.id).is_some_and(|n| n.complete && n.created == at);
            let (at, nonce) = self.nonce_for(&l.id, v1, at).filter(|_| held && searched)?;
            let made = self.made.get(&l.id).is_some_and(|r| r.as_ref().is_none_or(|r| r.nonce == nonce));
            let (addr, key, only, offers) = (self.stated_addr(i), self.stated_key(i), self.states_only(i), self.offers_of(i));
            let stated = Some(Address { rule: self.cfg.rule, epoch: at, inception: Vec::new(), addr, key, only, offers });
            (!made).then(|| Making { stated, nonce, ..Making::of(l, (suite, at), self.generation(&l.id), network, self.cfg.rule) })
        })
    }

    /// Takes the crossing made ahead for local identity `old` (`None`: it
    /// could not be made; none is asked for it again until the next start),
    /// and makes it at once when its epoch has come.
    pub(crate) fn take_made(&mut self, old: Identity, ready: Option<Ready>) {
        self.made.insert(old, ready);
        if self.began.is_some() {
            self.cross_own(self.epoch);
        }
    }
}
