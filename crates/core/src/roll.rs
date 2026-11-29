//! Who is on the roll, and since when.
//!
//! A node is on the roll because somebody handed it the file and both of them signed
//! for it ([`crate::transfer`]). There is no other way on. Nobody admits themselves,
//! nobody is admitted by a list, and there is no roll anywhere that is the real one:
//! each node's roll is whatever admissions it has seen, and two nodes may hold
//! different ones without either being wrong.
//!
//! MERGING IS ALWAYS A GAIN, WHICH IS WHY IT HAPPENS BY ITSELF. Two nodes that meet
//! exchange admissions and each keeps the union. Nothing has to be reconciled, because
//! an admission means the same thing to everybody who can check two signatures, and
//! nothing is lost, because a node that is already known is simply already known. A
//! merge that could cost somebody something would be a merge nobody performs.
//!
//! A NODE NOT ON MY ROLL IS NOT ABSENT, IT IS UNKNOWN. Standing is only ever read for
//! members, so a node from a part of the network this one has never met does not
//! accrue absences here while they are apart — it accrues nothing at all, and joining
//! the two rolls does not hand it a punishment for the time they were separated.
//!
//! THE FOUNDER IS NOT HERE. Whoever first held the file was given it by nobody, so
//! there is no admission for them and they are on no roll. That is deliberate: a
//! founder on the roll is a member who can never leave, and a count that can never
//! reach zero. The roll still remembers who handed the file on, which is how a founder
//! is known at all: a giver no admission names as receiving it. That is what the draw
//! takes founders from ([`Roll::pool`]), and nothing else reads it.

use std::collections::{BTreeMap, BTreeSet};

use crate::draw::Pool;
use crate::epoch::Epoch;
use crate::transfer::{self, Half, Signed, Transfer};

/// One member, and the admission that put them there.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Member {
    /// The member's public key.
    pub key: [u8; 32],
    /// The epoch they received the file in.
    pub received_in: Epoch,
    /// Who handed it to them.
    pub sponsor: [u8; 32],
}

impl Member {
    /// The first epoch this member's record covers.
    #[must_use]
    pub const fn counts_from(&self) -> Epoch {
        crate::enrollment::active_from(self.received_in)
    }
}

/// What one node knows about who is a member.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Roll {
    /// Members by key. A map rather than a set so that a member's admission can be
    /// looked up, and ordered so that two nodes holding the same members hold them
    /// in the same order.
    members: BTreeMap<[u8; 32], Member>,
    /// Everybody any admission names as the giver, from every admission rather than
    /// only the one each member is kept by. Kept from all of them so that two nodes
    /// holding the same admissions know the same givers whichever order they came in,
    /// and two nodes that differ by one admission differ only about its two keys.
    givers: BTreeSet<[u8; 32]>,
}

/// What reading a pile of admission records produced.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Read {
    /// How many admissions were assembled from two matching halves.
    pub admitted: usize,
    /// How many records could not be read at all.
    pub unreadable: usize,
    /// How many halves never found their other half.
    ///
    /// Ordinary rather than suspicious: one side's record often arrives before the
    /// other's. A half on its own says nothing and admits nobody.
    pub unpaired: usize,
}

impl Roll {
    /// An empty roll.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// How many members.
    #[must_use]
    pub fn len(&self) -> usize {
        self.members.len()
    }

    /// Is the roll empty?
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.members.is_empty()
    }

    /// The member behind a key, if this node knows of them.
    #[must_use]
    pub fn member(&self, key: &[u8; 32]) -> Option<&Member> {
        self.members.get(key)
    }

    /// Every member's key, in the shape the verifier draw takes.
    #[must_use]
    pub fn keys(&self) -> BTreeSet<[u8; 32]> {
        self.members.keys().copied().collect()
    }

    /// Every member, in key order.
    pub fn members(&self) -> impl Iterator<Item = &Member> {
        self.members.values()
    }

    /// Who handed the file on without being on the roll: the founders of the line, and
    /// of any other line this node has met.
    #[must_use]
    pub fn founders(&self) -> BTreeSet<[u8; 32]> {
        self.givers
            .iter()
            .filter(|giver| !self.members.contains_key(*giver))
            .copied()
            .collect()
    }

    /// Everybody the verifier draw may pick from.
    #[must_use]
    pub fn pool(&self) -> Pool {
        Pool::new(self.keys(), &self.givers)
    }

    /// Add an admission.
    ///
    /// A member already on the roll keeps the earlier admission. Somebody who
    /// received the file twice joined once, and which of the two counts must not
    /// depend on the order the records happened to arrive in.
    pub fn admit(&mut self, transfer: &Transfer) {
        self.givers.insert(transfer.gave.record.author);
        self.keep(Member {
            key: transfer.received.record.author,
            received_in: transfer.epoch(),
            sponsor: transfer.gave.record.author,
        });
    }

    /// Put a member on the roll, or keep whichever admission comes first.
    ///
    /// Earlier epoch wins; on the same epoch, the lower sponsor key wins. The
    /// tie-break is not cosmetic — without it, two nodes that merge the same pair of
    /// rolls in opposite directions end up naming different sponsors for one member,
    /// and a lineage that reads differently on two machines is a lineage nobody can
    /// follow.
    fn keep(&mut self, member: Member) {
        let better_than = |existing: &Member| {
            (member.received_in.0, member.sponsor) < (existing.received_in.0, existing.sponsor)
        };
        self.members
            .entry(member.key)
            .and_modify(|existing| {
                if better_than(existing) {
                    *existing = member.clone();
                }
            })
            .or_insert(member);
    }

    /// Take everything the other roll knows and keep the union.
    ///
    /// Nothing is dropped and nothing is overwritten except by an earlier admission
    /// for the same member. This is the whole of healing a split: it cannot fail and
    /// it cannot cost anybody anything, which is why it does not need to be agreed.
    pub fn merge(&mut self, other: &Self) {
        for member in other.members.values() {
            self.keep(member.clone());
        }
        self.givers.extend(&other.givers);
    }

    /// Build a roll out of admission halves, in any order, from anywhere.
    ///
    /// Each record is one side's signed statement about one handover. A statement on
    /// its own admits nobody; only a matching pair does, and a pair needs two keys.
    /// Anything that does not open, does not pair, or does not agree with its other
    /// half is counted and left out.
    #[must_use]
    pub fn from_halves(frames: &[Vec<u8>]) -> (Self, Read) {
        let mut held = Admissions::new();
        for frame in frames {
            held.add(frame);
        }
        let read = held.read();
        (held.roll, read)
    }
}

/// Admission halves as they arrive, and the roll they have made so far.
///
/// WHY A NODE KEEPS THIS RATHER THAN READING EVERYTHING AGAIN. [`Roll::from_halves`]
/// opens and checks every half it is handed, which is right for a pile of records and
/// wrong for a node that is running: gossip hands a node the admissions it already
/// holds several times an epoch, and rebuilding from the whole file each time makes
/// the cost of one new member the cost of every member ever admitted. Kept here
/// instead, a half that pairs is paired once and a half that arrives twice costs
/// nothing.
///
/// PAIRED HALVES ARE DROPPED, THE HANDOVER THEY NAMED IS REMEMBERED. Once two halves
/// have made a member there is nothing left for them to pair with, so what is kept is
/// what they were about rather than the halves themselves: the ones still here are the
/// ones still waiting for their other side, which is a handful in a network that is
/// working rather than everything anybody was ever admitted by.
#[derive(Debug, Clone, Default)]
pub struct Admissions {
    /// Givers' halves that have not found their other side.
    gave: BTreeMap<Pairing, Signed>,
    /// Receivers' halves that have not found their other side.
    received: BTreeMap<Pairing, Signed>,
    /// The handovers already made, each named the same way from either side.
    done: BTreeSet<Pairing>,
    /// Who has been admitted by a pair.
    roll: Roll,
    /// How many frames opened as nothing.
    unreadable: usize,
}

impl Admissions {
    /// Nothing admitted and nothing waiting.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Take one half, and admit somebody if it completes a pair.
    ///
    /// The same half twice is not an error and does nothing: whoever passed it on the
    /// second time was doing the one thing that makes a record travel.
    pub fn add(&mut self, frame: &[u8]) {
        let Some((half, signed)) = open_either(frame) else {
            self.unreadable += 1;
            return;
        };
        let key = Pairing::of(&signed);
        let mirror = key.mirrored();
        let handover = key.min(mirror);
        if self.done.contains(&handover) {
            return;
        }
        let paired = {
            let (mine, theirs) = match half {
                Half::Gave => (&mut self.gave, &mut self.received),
                Half::Received => (&mut self.received, &mut self.gave),
            };
            // A pairing already held is already accounted for, whether it paired or is
            // still waiting. Keeping the first is what makes two nodes that were handed
            // the same records in different orders hold the same roll.
            if mine.insert(key, signed.clone()).is_some() {
                return;
            }
            let Some(other) = theirs.get(&mirror).cloned() else {
                return;
            };
            let (given, taken) = match half {
                Half::Gave => (signed, other),
                Half::Received => (other, signed),
            };
            match Transfer::assemble(given, taken) {
                Ok(transfer) => {
                    mine.remove(&key);
                    theirs.remove(&mirror);
                    transfer
                }
                // Two halves that name the same handover and do not agree about it
                // admit nobody, and both stay where they are. One of them is a lie and
                // nothing here can say which, so dropping either would be choosing.
                Err(_) => return,
            }
        };
        self.done.insert(handover);
        self.roll.admit(&paired);
    }

    /// Who these halves have admitted.
    #[must_use]
    pub const fn roll(&self) -> &Roll {
        &self.roll
    }

    /// What has been made of everything taken so far.
    #[must_use]
    pub fn read(&self) -> Read {
        Read {
            admitted: self.done.len(),
            unreadable: self.unreadable,
            unpaired: self.gave.len() + self.received.len(),
        }
    }
}

/// What has to match for two halves to be about the same handover.
///
/// EVERY SIGNED FIELD IS IN HERE, and that is the point. A key that names only some of
/// them lets one node overwrite its own half with a second, differently-worded frame —
/// same author, same counterparty, same epoch, a different file — and whichever arrived
/// last would occupy the slot. The good pair would then fail to assemble and be dropped
/// in silence, so one key would have retracted a record that takes two keys to make,
/// and two nodes reading the same frames in different orders would hold different rolls.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
struct Pairing {
    /// Which version of the wire format said it.
    protocol: u16,
    /// Who signed.
    author: [u8; 32],
    /// Who they named.
    counterparty: [u8; 32],
    /// When.
    epoch: u64,
    /// What was handed over.
    subject: [u8; 32],
}

impl Pairing {
    fn of(signed: &Signed) -> Self {
        Self {
            protocol: signed.record.protocol,
            author: signed.record.author,
            counterparty: signed.record.counterparty,
            epoch: signed.record.epoch,
            subject: signed.record.subject,
        }
    }

    /// The same handover, seen from the other side.
    const fn mirrored(self) -> Self {
        Self {
            protocol: self.protocol,
            author: self.counterparty,
            counterparty: self.author,
            epoch: self.epoch,
            subject: self.subject,
        }
    }
}

/// Read a frame as whichever half it turns out to be.
///
/// Both are tried because a stored record does not say which it is: the domain inside
/// the signature does, and the only way to ask is to check.
fn open_either(frame: &[u8]) -> Option<(Half, Signed)> {
    for half in [Half::Gave, Half::Received] {
        if let Ok(signed) = transfer::open(frame, half) {
            return Some((half, signed));
        }
    }
    None
}

#[cfg(test)]
mod tests;
