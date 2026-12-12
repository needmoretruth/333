//! Leaving a hash family with no release (spec/stable.md 12.4): a proof that
//! a family the network signs and chains in fell names the switch by itself.
//! A proof is a collision (two inputs of one digest) or a forgery (a
//! signature under a canary key, which nobody holds).
//!
//! Anyone raises a proof; every node checks it, keeps it, passes it on to
//! every node it talks to and reconciles at once with one more, so it reaches
//! all of them within minutes and every node started later at its first
//! connection. The switch is [`LEAD`] epochs after the epoch the proof names,
//! not after the moment a node first saw it: every node that holds the proof
//! names the same epoch. Of several proofs the earliest switch wins on every
//! node, so all that hold the same proofs agree whatever order they came in.
//! The suite is the next one whose family has no proof against it; when every
//! suite after the current one has fallen too, nothing changes, as a switch to
//! a fallen family would gain nothing. A release's switch (or a lab's setting)
//! still stands where it is earlier.
//!
//! A proof names its own epoch and nobody signs it, so a node keeps the epoch
//! only where it can be true ([`FRESH`]): a node that has run a whole epoch
//! got every proof the network held at its first connection, so one that
//! reaches it later with an epoch more than [`FRESH`] behind is new, whatever
//! it says, and one ahead of the present is too; the node keeps it as raised
//! now and passes that on. An old epoch would otherwise bring the switch to
//! the present and leave no time to make crossings ahead; a far one would put
//! it off while its raiser forges. A node in the first epoch of its run keeps
//! the epoch as written: it may be catching up with a switch the network made
//! while it was away. A false proof fails the check where it lands and is not
//! passed on.

use crate::accept::Outcome;
use crate::command::{ConnId, Event};
use crate::config::Switch;
use crate::engine::Engine;
use crate::journal::Journal;
use crate::platform::Platform;
use alloc::collections::BTreeMap;
use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;
use n333_crypto::{Family, Suite};
use n333_msg::{Collision, Forgery, Item, Items};
use n333_wire::{Frame, Kind, encode};

/// Epochs from the epoch a proof names to the switch it starts (FROZEN,
/// version 1): time for the proof to reach every node and for each to make
/// its identities' crossings ahead, as a release's switch gives (about a day
/// on the main network).
pub const LEAD: u64 = 4;

/// How far, in epochs, the epoch a proof names may be from the present at a
/// node that has run a whole epoch and still be kept as written (FROZEN,
/// version 1): one epoch, for a proof raised as an epoch ended. So the switch
/// is at least `LEAD - FRESH` epochs ahead of every node that holds a proof
/// when it first reaches the network.
pub const FRESH: u64 = 1;

/// The suites in the order a network leaves them.
const SUITES: [Suite; 2] = [Suite::One, Suite::Two];

/// The families a proof may be held for, one of each kind each.
const FAMILIES: [Family; 3] = [Family::Sha2, Family::Sha3, Family::Blake2s];

/// The kinds of proof, each kept apart.
const KINDS: [Kind; 2] = [Kind::Collision, Kind::Forgery];

/// A proof that a family fell.
#[derive(Clone, Debug)]
pub(crate) enum Fallen {
    /// Two inputs of one digest.
    Collision(Collision),
    /// A signature under a canary key.
    Forgery(Forgery),
}

impl Fallen {
    /// Reads a proof of kind `kind`.
    fn read(kind: Kind, bytes: &[u8]) -> Option<Self> {
        match kind {
            Kind::Collision => Collision::from_bytes(bytes).map(Self::Collision),
            Kind::Forgery => Forgery::from_bytes(bytes).map(Self::Forgery),
            _ => None,
        }
    }

    const fn kind(&self) -> Kind {
        match self {
            Self::Collision(_) => Kind::Collision,
            Self::Forgery(_) => Kind::Forgery,
        }
    }

    /// The family it proves fallen, if it holds.
    fn check(&self) -> Option<Family> {
        match self {
            Self::Collision(c) => c.check(),
            Self::Forgery(f) => f.check(),
        }
    }

    const fn epoch(&self) -> u64 {
        match self {
            Self::Collision(c) => c.epoch,
            Self::Forgery(f) => f.epoch,
        }
    }

    /// The same proof named in `epoch` (nothing it proves depends on it).
    fn at(mut self, epoch: u64) -> Self {
        match &mut self {
            Self::Collision(c) => c.epoch = epoch,
            Self::Forgery(f) => f.epoch = epoch,
        }
        self
    }

    fn bytes(&self) -> Vec<u8> {
        match self {
            Self::Collision(c) => encode(c),
            Self::Forgery(f) => encode(f),
        }
    }

    fn item(&self) -> Item {
        Item { kind: self.kind().number(), bytes: self.bytes() }
    }
}

/// The storage key of the proof of kind `kind` held against `family`.
fn key(kind: Kind, family: Family) -> String {
    let name = if kind == Kind::Forgery { "forgery" } else { "collision" };
    format!("{name}-{}", family.number())
}

/// The proofs a store holds, read by key with `get`, each that holds against
/// the family it was kept for.
fn held(get: impl Fn(&str) -> Option<Vec<u8>>) -> Vec<((Kind, Family), Fallen)> {
    let keys = KINDS.into_iter().flat_map(|k| FAMILIES.map(|f| (k, f)));
    keys.filter_map(|(k, f)| Some(((k, f), get(&key(k, f)).and_then(|b| Fallen::read(k, &b)).filter(|p| p.check() == Some(f))?))).collect()
}

/// The switch a node goes by with `given` from its release or setting and the
/// proofs its store holds, read by key with `get`: the one the engine settles
/// on as it starts, for a program that makes an identity or a node beside it.
#[must_use]
pub fn stored_switch(given: Option<Switch>, get: impl Fn(&str) -> Option<Vec<u8>>) -> Option<Switch> {
    earlier(given, raised_switch(held(get).iter().map(|((_, f), p)| (*f, p.epoch()))))
}

/// The switch that checked proofs `fallen` (each a family and the epoch it
/// names) name by themselves: to the first suite whose family has none,
/// [`LEAD`] epochs after the earliest epoch named against a suite before it.
/// `None` while the first suite stands, or when every suite has fallen.
#[must_use]
pub fn raised_switch(fallen: impl IntoIterator<Item = (Family, u64)>) -> Option<Switch> {
    let mut first: BTreeMap<Family, u64> = BTreeMap::new();
    for (f, epoch) in fallen {
        let e = first.entry(f).or_insert(epoch);
        *e = (*e).min(epoch);
    }
    let fell = |s: &Suite| first.get(&s.family()).copied();
    let at = SUITES.iter().position(|s| fell(s).is_none())?;
    let from = SUITES.get(..at)?.iter().filter_map(fell).min()?;
    Some(Switch { epoch: from.saturating_add(LEAD), suite: *SUITES.get(at)? })
}

/// The earlier of two switches.
fn earlier(a: Option<Switch>, b: Option<Switch>) -> Option<Switch> {
    match (a, b) {
        (Some(a), Some(b)) => Some(if b.epoch < a.epoch { b } else { a }),
        (a, b) => a.or(b),
    }
}

impl<J: Journal, P: Platform> Engine<J, P> {
    /// The switch this node goes by: its release's (or its setting's), or the
    /// one proofs of a fallen family name, whichever comes first.
    #[must_use]
    pub const fn switch(&self) -> Option<Switch> {
        self.cfg.switch
    }

    /// Raises a proof that `a` and `b` collide in `family`, named in `epoch`
    /// (`None`: this one), as if it came from the network: whether it holds
    /// (taken now, or one as early held already).
    pub fn raise_collision(&mut self, family: Family, a: &[u8], b: &[u8], epoch: Option<u64>) -> bool {
        let Some(c) = Collision::of(family, epoch.unwrap_or(self.epoch), a, b) else {
            return false;
        };
        self.raise(&Fallen::Collision(c))
    }

    /// Raises a proof that `signature` over `message` verifies under the
    /// canary key of scheme `scheme`, named in `epoch` (`None`: this one), as
    /// [`Self::raise_collision`] does.
    pub fn raise_forgery(&mut self, scheme: u8, message: &[u8], signature: &[u8], epoch: Option<u64>) -> bool {
        let f = Forgery { scheme, epoch: epoch.unwrap_or(self.epoch), message: message.to_vec(), signature: signature.to_vec() };
        self.raise(&Fallen::Forgery(f))
    }

    fn raise(&mut self, proof: &Fallen) -> bool {
        matches!(self.take(&proof.item()), Outcome::Stored | Outcome::Known)
    }

    /// The epoch a proof that names `epoch` is kept with here (the module):
    /// as written while it can be true, else this one.
    const fn kept_epoch(&self, epoch: u64) -> u64 {
        let settled = self.began.is_some() && self.epoch >= self.ran_from;
        let ahead = epoch > self.epoch.saturating_add(FRESH);
        let behind = epoch.saturating_add(FRESH) < self.epoch;
        if ahead || (behind && settled) { self.epoch } else { epoch }
    }

    /// Takes a proof of kind `kind`: kept when it holds and names, as kept
    /// here, an earlier epoch for its family than the one of its kind held;
    /// then passed on and the switch settled.
    pub(crate) fn take_fallen(&mut self, kind: Kind, bytes: &[u8]) -> Outcome {
        let Some(proof) = Fallen::read(kind, bytes) else {
            return Outcome::Refused("not a proof of a fallen family");
        };
        let Some(family) = proof.check() else {
            return Outcome::Refused("the proof does not hold");
        };
        let raised = proof.epoch();
        let proof = proof.at(self.kept_epoch(raised));
        let bytes = proof.bytes();
        if self.fallen.get(&(kind, family)).is_some_and(|h| (h.epoch(), h.bytes()) <= (proof.epoch(), bytes.clone())) {
            return Outcome::Known;
        }
        self.journal.put(&key(kind, family), &bytes);
        let epoch = proof.epoch();
        self.fallen.insert((kind, family), proof);
        self.settle_switch();
        self.log(Event::Fallen { family: family.number(), forged: kind == Kind::Forgery, raised, epoch, switch: self.cfg.switch });
        let open: Vec<ConnId> = self.conns.iter().filter(|(_, c)| c.peer.is_some()).map(|(id, _)| *id).collect();
        for conn in open {
            self.send_fallen(conn);
        }
        // A reconciliation now, rather than in up to a third of an epoch: its
        // Hello carries the proof to one more neighbour, which does the same,
        // so it crosses the network in seconds a hop.
        self.next_reconcile = self.next_reconcile.min(self.now);
        Outcome::Stored
    }

    /// Sends every proof held to `conn`, once its Hello came, when it takes
    /// records of a switch.
    pub(crate) fn send_fallen(&mut self, conn: ConnId) {
        if self.fallen.is_empty() || !self.takes_bridges(conn) {
            return;
        }
        let items = self.fallen.values().map(Fallen::item).collect();
        self.send(conn, &Frame::of(Kind::Items.number(), &Items { items }));
    }

    /// Reads the proofs kept and settles the switch they name.
    pub(crate) fn load_fallen(&mut self) {
        let journal = &self.journal;
        self.fallen = held(|k| journal.get(k)).into_iter().collect();
        self.settle_switch();
    }

    /// The switch from the release's and the proofs', whichever is earlier.
    fn settle_switch(&mut self) {
        let fallen = self.fallen.iter().map(|((_, f), p)| (*f, p.epoch()));
        self.cfg.switch = earlier(self.given_switch, raised_switch(fallen));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_switch_needs_the_first_suite_fallen_and_a_later_one_standing() {
        assert_eq!(raised_switch([]), None);
        assert_eq!(raised_switch([(Family::Sha3, 3)]), None, "the first suite stands");
        let two = |epoch| Some(Switch { epoch, suite: Suite::Two });
        assert_eq!(raised_switch([(Family::Sha2, 9), (Family::Sha2, 3)]), two(3 + LEAD), "the earliest proof of a family");
        assert_eq!(raised_switch([(Family::Sha2, 3), (Family::Sha3, 5)]), None, "no suite left");
        assert_eq!(earlier(two(9), two(7)).map(|s| s.epoch), Some(7));
        assert_eq!(earlier(None, two(7)).map(|s| s.epoch), Some(7));
    }
}
