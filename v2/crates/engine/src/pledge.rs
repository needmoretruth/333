//! What an identity committed to when it was made, which documents a node
//! takes, and how the records that move an identity are checked
//! (spec/stable.md 12).
//!
//! A document of version 2 commits to the identity's bridges and recovery
//! bridges itself, and its name is half SHA-3 and half BLAKE2s. A document of
//! version 1 commits to neither and is named by SHA-256 alone: a node takes the
//! one the program carries ([`crate::Pin`], the genesis), compared byte for
//! byte, and no other. A record that moves an identity (a crossing, a
//! recovery) is taken only with the signature of every bridge it committed to:
//! a break of one family forges one of them, never all.

use crate::accept::Outcome;
use crate::command::{ConnId, Event};
use crate::engine::Engine;
use crate::journal::Journal;
use crate::platform::Platform;
use alloc::vec::Vec;
use n333_crypto::bridge::all_signed;
use n333_crypto::{BRIDGE_FAMILIES, Digest, Family, PublicKey, Suite};
use n333_msg::{Item, Proof, bound, proof_view};
use n333_wire::{CAP_BRIDGE, Identity, Inception, Kind, Signed, signed_scheme};

/// What a document commits to: the node's bridges and the recovery bridges,
/// each in the order of `BRIDGE_FAMILIES`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Pledges {
    /// The node's bridges: they sign its first crossing.
    pub bridges: [Digest; 2],
    /// The recovery bridges, from the backup: they sign its recoveries.
    pub recovery: [Digest; 2],
}

/// The families and commitments a record must be signed by: every one
/// committed to (a zero commitment is none).
pub(crate) fn required(commitments: &[Digest; 2]) -> Vec<(Family, Digest)> {
    BRIDGE_FAMILIES.into_iter().zip(*commitments).filter(|(_, c)| *c != [0; 32]).collect()
}

impl<J: Journal, P: Platform> Engine<J, P> {
    /// What `inc` commits to: its own commitments (version 2), or the pinned
    /// genesis's (the one document of version 1 taken); `None` for any other.
    #[must_use]
    pub fn pledges(&self, inc: &Inception) -> Option<Pledges> {
        match (inc.bridges, inc.recovery) {
            (Some(bridges), Some(recovery)) => Some(Pledges { bridges, recovery }),
            _ => self.cfg.pin.filter(|p| p.document == *inc).map(|p| Pledges { bridges: p.bridges, recovery: p.recovery }),
        }
    }

    /// Whether a node takes `inc` under `id` (its name). A document of
    /// version 1 is taken only as the pinned genesis's; without a pin (a
    /// release before the pin was written), only the genesis's, and only
    /// until a switch. A second document under a held name is refused: only a
    /// break of the name's hash makes one, and the first stays.
    pub(crate) fn admit_document(&mut self, id: &Identity, inc: &Inception) -> Result<(), Outcome> {
        let pinned = self.cfg.pin.is_some_and(|p| p.document == *inc);
        let interim = self.cfg.pin.is_none() && self.cfg.switch.is_none() && Some(*id) == self.genesis;
        if inc.version() == 1 && !pinned && !interim {
            return Err(Outcome::Refused("a document of version 1"));
        }
        match self.inception_of(id) {
            Some(held) if held != *inc => {
                self.log(Event::Impostor { identity: *id });
                Err(Outcome::Refused("another document under a held name"))
            }
            _ => Ok(()),
        }
    }

    /// The suite the network runs on in `epoch`.
    #[must_use]
    pub fn suite_at(&self, epoch: u64) -> Suite {
        crate::Switch::suite_at(self.cfg.switch, epoch)
    }

    /// Whether the peer on `conn` takes recoveries and crossings.
    pub(crate) fn takes_bridges(&self, conn: ConnId) -> bool {
        self.conns.get(&conn).is_some_and(|c| c.peer.as_ref().is_none_or(|h| h.caps.0.contains(&CAP_BRIDGE)))
    }

    /// Whether signature scheme `scheme` is retired: the switch began and it is
    /// not the new suite's.
    pub(crate) fn scheme_retired(&self, scheme: u8) -> bool {
        self.cfg.switch.is_some_and(|s| self.epoch >= s.epoch && scheme != s.suite.scheme().number())
    }

    /// Whether `item` is a record signed in a retired scheme. A record signed
    /// by bridges is judged by its own rules.
    pub(crate) fn retired_scheme(&self, item: &Item) -> bool {
        let signed = matches!(Kind::from_number(item.kind), Some(Kind::Address | Kind::Batch | Kind::Where));
        signed && signed_scheme(&item.bytes).is_some_and(|n| self.scheme_retired(n))
    }

    /// Whether `proofs` hold a signature of every bridge in `commitments` at
    /// `leaf` over `claim` under `dom` bound to the genesis, and (`key`) a
    /// signature of the new key in `suite` over the whole record body under
    /// `key_dom`.
    pub(crate) fn proven(
        &mut self,
        commitments: &[Digest; 2],
        leaf: u32,
        dom: &[u8],
        claim: &[u8],
        proofs: &[Proof],
        key: Option<(&PublicKey, Suite, &[u8], &[u8])>,
    ) -> bool {
        let Some(genesis) = self.genesis else {
            return false;
        };
        if !all_signed(&required(commitments), &proof_view(proofs), leaf, &bound(dom, &genesis), claim) {
            return false;
        }
        let Some((key, suite, key_dom, body)) = key else {
            return true;
        };
        let scheme = suite.scheme().number();
        let Some(p) = proofs.iter().find(|p| p.scheme == scheme && p.public[..] == key.0[..]) else {
            return false;
        };
        let signed = Signed { body: body.to_vec(), scheme, signature: p.signature.clone() };
        self.signed_by(key, suite, key_dom, &signed) == Some(true)
    }
}
