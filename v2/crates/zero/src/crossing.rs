//! A board's crossings to a new suite (spec/stable.md 12.4), made by its
//! computer and kept in its journal until their epoch comes.
//!
//! A board never signs, and making a crossing takes deriving a key and building
//! a chain in the new suite: minutes in software. So the computer that made its
//! identity makes each step ahead (the move of a document of version 1, then
//! the crossing at the switch) with the new identity's secret, and the board
//! takes each when its epoch comes and goes on under the new name
//! ([`crate::board::Board`]). The kit also names the switch, so a test
//! firmware whose release names none still runs it.

use crate::board::Out;
use crate::settings::{Secret, identity};
use alloc::format;
use alloc::vec::Vec;
use n333_engine::{Engine, Journal, KeySign, Local, Move, Platform, Switch, Unnamed, crossing_with};
use n333_wire::{Inception, MARK_STEP};
use serde::{Deserialize, Serialize};

/// The journal value of the kit.
pub const CROSSING: &str = "crossing";

/// One step: the record that moves the identity, and the secret of the
/// identity it goes on as.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Step {
    /// The first epoch it is taken in.
    pub epoch: u64,
    /// The signed crossing record.
    pub record: Vec<u8>,
    /// The identity it goes on as.
    pub secret: Secret,
}

/// What the computer puts in for a switch.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Kit {
    /// The switch's first epoch.
    pub switch: u64,
    /// The suite it moves to (`n333_crypto::Suite::number`).
    pub suite: u16,
    /// The steps, oldest first.
    pub steps: Vec<Step>,
}

impl Kit {
    /// The switch the kit was made for.
    #[must_use]
    pub fn switch(&self) -> Option<Switch> {
        n333_crypto::Suite::from_number(self.suite).map(|suite| Switch { epoch: self.switch, suite })
    }

    /// The step the identity of document `now` takes in `epoch`: the one that
    /// names it as the ancestor, once its epoch has come.
    #[must_use]
    pub fn due(&self, now: &Inception, epoch: u64) -> Option<&Step> {
        let id = now.identity();
        self.steps.iter().find(|s| s.epoch <= epoch && Inception::from_bytes(&s.secret.inception).and_then(|i| i.ancestor()) == Some(id))
    }
}

/// The steps board identity `local` takes to `switch` from epoch `now` on
/// network `network` under rule `rule`, each with the identity it goes on as
/// and its chain's checkpoints; empty when it is on the switch's suite
/// already, `None` when one cannot be made (no bridges held). What the
/// computer makes; the keys' proofs by `key_sign`. A name with a mark keeps
/// it (spec/stable.md 4.4): `name` searches each new document (made in the
/// epoch given) for a nonce whose name starts with the 3s given, on the
/// computer's threads; `None` from it takes the first nonce.
#[must_use]
pub fn steps(
    local: &Local,
    switch: Switch,
    network: &n333_wire::Identity,
    now: u64,
    rule: u16,
    key_sign: KeySign<'_>,
    name: Namer<'_>,
) -> Option<Vec<(Step, Local, Vec<u8>)>> {
    let mut out: Vec<(Step, Local, Vec<u8>)> = Vec::new();
    loop {
        let at = out.last().map_or(local, |(_, l, _)| l);
        let mut to = if at.inception.version() == 1 {
            Move { suite: at.suite(), epoch: now, generation: 0, network, rule, nonce: None }
        } else if at.suite() != switch.suite {
            Move { suite: switch.suite, epoch: switch.epoch, generation: 0, network, rule, nonce: None }
        } else {
            return Some(out);
        };
        if at.id.mark() >= 2 {
            let unnamed = if at.inception.version() == 1 { at.unnamed_upgrade(to.epoch) } else { at.unnamed_cross(to.suite, to.epoch, 0)? };
            to.nonce = name(&unnamed, to.epoch, at.id.mark() * MARK_STEP);
        }
        let (record, next, marks) = crossing_with(at, &to, key_sign)?;
        let secret = Secret { seed: *next.seed().as_bytes(), key: next.key().to_bytes().to_vec(), inception: next.inception.to_bytes().to_vec() };
        out.push((Step { epoch: to.epoch, record, secret }, next, marks));
    }
}

/// What searches a new document's nonces for a name with as many 3s as the
/// one it leaves: the document, the epoch it is made in, the 3s wanted.
pub type Namer<'a> = &'a mut dyn FnMut(&Unnamed, u64, u8) -> Option<u64>;

/// The kit the journal holds.
#[must_use]
pub fn kit(journal: &impl Journal) -> Option<Kit> {
    journal.get(CROSSING).and_then(|b| postcard::from_bytes(&b).ok())
}

/// Takes each step of the kit whose epoch has come and goes on under its
/// name; the address records of the name it leaves go. What the board says
/// about it, and the secret of each name it now runs under, to keep.
pub(crate) fn go_on<J: Journal, P: Platform>(engine: &mut Engine<J, P>, epoch: u64) -> Vec<Out> {
    let mut out = Vec::new();
    let Some(kit) = kit(engine.journal_mut()) else { return out };
    while let Some(step) = engine.locals().first().and_then(|l| kit.due(&l.inception, epoch)) {
        let next = match identity(&step.secret) {
            Ok(next) => next,
            Err(why) => {
                out.push(Out::Log(format!("crossing not taken: {why}")));
                break;
            }
        };
        let Some((from, old)) = engine.locals().first().map(|l| (l.id.text(), l.inception.to_bytes())) else { break };
        let to = next.id.text();
        if !engine.go_on_as(step.record.clone(), next) {
            out.push(Out::Log(format!("crossing to {to} not taken")));
            break;
        }
        crate::ahead::drop_of(engine.journal_mut(), &old);
        out.push(Out::Log(format!("{from} crossed to {to}")));
        out.push(Out::Identity(step.secret.clone()));
    }
    out
}
