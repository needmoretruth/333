//! Who asks whom, each epoch.
//!
//! FROZEN. The domain, the count, the ordering and the epoch the founders join the
//! draw decide which nodes are entitled to challenge a given node in a given epoch, so
//! two nodes that disagree about them cannot read each other's records.
//!
//! Three verifiers are drawn for each prover, each epoch, by giving every candidate a
//! hash and taking the smallest three. Nothing is random: every node computes the
//! same three from public values, and a node can work out for itself whether a
//! challenge it received was one it was entitled to send.
//!
//! WHAT IS DELIBERATELY NOT IN THE HASH. Not a snapshot of the membership roll, not a
//! root over it, not the previous epoch's aggregate. Folding the roll in would make
//! every ticket depend on the whole roll, so two nodes whose rolls differ by one
//! newcomer would compute three entirely unrelated verifiers for everybody — a
//! disagreement about one member becomes a disagreement about all of them. Here a
//! ticket depends only on the epoch, the prover and the one candidate, so two nodes
//! agree about every member they both know, and disagreement is bounded to the
//! members one of them has not heard of. It also removes a canonical-ordering rule
//! for hashing, a snapshot object, two more domains, and the question of who gets to
//! choose the last input to a shared seed.
//!
//! WHO THE CANDIDATES ARE. Everybody on the roll, and from [`FOUNDERS_DRAWN_FROM`] the
//! founders of the line as well: whoever an admission names as having handed the file
//! on and none names as having received it. A founder is on no roll, because nobody
//! gave them the file, and that is what keeps them out of every count — but the
//! specification lets a founder attest, and a founder left out of the draw could never
//! ask anybody anything. So a founder is drawn to ask and is never asked: provers are
//! read off the roll alone, and the founder is not on it.
//!
//! THE CHANGE IS AT AN EPOCH, NOT AT AN UPDATE. Every node must draw the same three,
//! and nodes update when they update. So both rules stay computable for every epoch —
//! the roll alone before [`FOUNDERS_DRAWN_FROM`], the roll and the founders from it —
//! and for [`CHANGEOVER_EPOCHS`] after it a node still on the earlier build is treated
//! as the specification treats a split: what the two rules disagree about is never
//! counted against anybody. See [`may_ask`] and [`silence_binds`].
//!
//! THE DRAW IS NOT A DEFENCE. Somebody who runs many nodes gets many tickets, and
//! this hands them more of the draws. The protocol does not try to prevent that — see
//! the project's own statement of what it does not claim. What the draw buys is that
//! nobody chooses when it is their turn.

use std::collections::BTreeSet;

use crate::epoch::Epoch;
use crate::subject::digest_of;
use crate::wire::DOMAIN_LEN;

/// How many verifiers are drawn for one prover in one epoch.
///
/// FROZEN. Three is the whole of it: the count is not raised when the network grows,
/// because the cost of being asked has to stay flat for the weakest machine.
pub const VERIFIERS_PER_EPOCH: usize = 3;

/// The domain a ticket is hashed under. FROZEN, and exactly [`DOMAIN_LEN`] bytes.
pub const DOMAIN_TICKET: &[u8; DOMAIN_LEN] = b"333.v1.draw.tick";

/// The first epoch whose draw takes the founders as well as the roll.
///
/// FROZEN. Epoch 89,888 begins at 2026-11-29 14:24 UTC. A founder's ticket is the same
/// ticket anybody's is; all that changes here is who holds one.
pub const FOUNDERS_DRAWN_FROM: Epoch = Epoch(89_888);

/// How long after [`FOUNDERS_DRAWN_FROM`] a node may still be drawing from the roll
/// alone without anything it disagrees about being held against anybody.
///
/// FROZEN. The specification's span for keeping old versions compatible: 333 epochs,
/// about 77 days.
pub const CHANGEOVER_EPOCHS: u64 = 333;

/// Everybody a draw may pick from: the roll, and the founders of the line.
///
/// Both are read off the same admissions, so two nodes holding the same admissions hold
/// the same pool, and two nodes that differ by one admission differ only about the two
/// keys it names. The founders are kept apart because they are drawn to ask and never
/// asked, never counted, and drawn only from [`FOUNDERS_DRAWN_FROM`].
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Pool {
    /// Everybody on the roll.
    members: BTreeSet<[u8; 32]>,
    /// Whoever handed the file on without being on the roll themselves.
    founders: BTreeSet<[u8; 32]>,
}

impl Pool {
    /// A pool of these members and these givers. A giver who is also a member is a
    /// member: having handed the file on does not take anybody off the roll.
    #[must_use]
    pub fn new(members: BTreeSet<[u8; 32]>, givers: &BTreeSet<[u8; 32]>) -> Self {
        let founders = givers.difference(&members).copied().collect();
        Self { members, founders }
    }

    /// Everybody on the roll: the only ones anybody is ever drawn to ask.
    #[must_use]
    pub const fn members(&self) -> &BTreeSet<[u8; 32]> {
        &self.members
    }

    /// The founders this pool knows of.
    #[must_use]
    pub const fn founders(&self) -> &BTreeSet<[u8; 32]> {
        &self.founders
    }

    /// Everybody who might be drawn in some epoch, members first.
    pub fn everyone(&self) -> impl Iterator<Item = &[u8; 32]> {
        self.members.iter().chain(&self.founders)
    }

    /// Who a draw under `rule` takes from.
    fn candidates(&self, rule: Rule) -> impl Iterator<Item = &[u8; 32]> {
        let founders = (rule == Rule::WithFounders).then_some(&self.founders);
        self.members.iter().chain(founders.into_iter().flatten())
    }
}

impl From<BTreeSet<[u8; 32]>> for Pool {
    /// A roll and no founders.
    fn from(members: BTreeSet<[u8; 32]>) -> Self {
        Self {
            members,
            founders: BTreeSet::new(),
        }
    }
}

/// The two rules there have been for who holds a ticket.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Rule {
    /// Before [`FOUNDERS_DRAWN_FROM`]: the roll alone.
    RollOnly,
    /// From [`FOUNDERS_DRAWN_FROM`]: the roll and the founders.
    WithFounders,
}

impl Rule {
    /// The rule `epoch` is drawn under.
    const fn of(epoch: Epoch) -> Self {
        if epoch.0 >= FOUNDERS_DRAWN_FROM.0 {
            Self::WithFounders
        } else {
            Self::RollOnly
        }
    }
}

/// Is `epoch` one in which a node may still be drawing from the roll alone?
const fn changing_over(epoch: Epoch) -> bool {
    epoch.0 >= FOUNDERS_DRAWN_FROM.0 && epoch.0 - FOUNDERS_DRAWN_FROM.0 < CHANGEOVER_EPOCHS
}

/// One candidate's ticket for one prover in one epoch.
///
/// The epoch is written big-endian and fixed width, and every field has a fixed
/// length, so no two different inputs can produce the same byte string to hash.
#[must_use]
pub fn ticket(epoch: Epoch, prover: &[u8; 32], candidate: &[u8; 32]) -> [u8; 32] {
    let mut input = Vec::with_capacity(DOMAIN_LEN + 8 + 32 + 32);
    input.extend_from_slice(DOMAIN_TICKET);
    input.extend_from_slice(&epoch.0.to_be_bytes());
    input.extend_from_slice(prover);
    input.extend_from_slice(candidate);
    digest_of(&input)
}

/// The verifiers entitled to challenge `prover` in `epoch`.
///
/// Returns fewer than [`VERIFIERS_PER_EPOCH`] when the pool holds fewer candidates,
/// and an empty list when the prover is the only one. **The list is never padded
/// back to three** by repeating a candidate or wrapping around: with two members, two
/// verifiers is the truth, and a rule that reads "all three said nothing" would
/// otherwise be satisfiable by a roll that never had three.
///
/// The prover is excluded from its own draw. Nobody witnesses themselves.
#[must_use]
pub fn verifiers_for(epoch: Epoch, prover: &[u8; 32], pool: &Pool) -> Vec<[u8; 32]> {
    drawn_under(Rule::of(epoch), epoch, prover, pool)
}

/// The draw as one rule makes it.
fn drawn_under(rule: Rule, epoch: Epoch, prover: &[u8; 32], pool: &Pool) -> Vec<[u8; 32]> {
    let mut tickets: Vec<([u8; 32], [u8; 32])> = pool
        .candidates(rule)
        .filter(|candidate| *candidate != prover)
        .map(|candidate| (ticket(epoch, prover, candidate), *candidate))
        .collect();
    // Ordered by ticket, then by key: two candidates whose tickets collide must still
    // land in the same order on every machine.
    tickets.sort_unstable();
    tickets
        .into_iter()
        .take(VERIFIERS_PER_EPOCH)
        .map(|(_, candidate)| candidate)
        .collect()
}

/// How many verifiers a prover has in `epoch`: `min(3, candidates without the prover)`.
///
/// The denominator every judgement about an epoch is read against. An epoch in which
/// this is zero cannot produce an absence, because nobody was entitled to ask.
#[must_use]
pub fn verifier_count(epoch: Epoch, prover: &[u8; 32], pool: &Pool) -> usize {
    pool.candidates(Rule::of(epoch))
        .filter(|candidate| *candidate != prover)
        .count()
        .min(VERIFIERS_PER_EPOCH)
}

/// Was `verifier` drawn to challenge `prover` in `epoch`?
///
/// The verifier's question — whether to go and ask — and every reader's: only the
/// statements of those drawn are read.
#[must_use]
pub fn is_entitled(epoch: Epoch, prover: &[u8; 32], verifier: &[u8; 32], pool: &Pool) -> bool {
    verifiers_for(epoch, prover, pool).contains(verifier)
}

/// May `verifier` challenge `prover` in `epoch`, as the prover sees it?
///
/// Whoever [`is_entitled`] may, and during the changeover so may whoever the roll alone
/// would have drawn: a verifier still on the earlier build asks the member the founder
/// displaced, and turning it away would put a silence on that member's record that
/// only the change of rule made. Answering one more question costs a signature; the
/// draw still bounds how many anybody can make this node sign.
#[must_use]
pub fn may_ask(epoch: Epoch, prover: &[u8; 32], verifier: &[u8; 32], pool: &Pool) -> bool {
    is_entitled(epoch, prover, verifier, pool)
        || (changing_over(epoch)
            && drawn_under(Rule::RollOnly, epoch, prover, pool).contains(verifier))
}

/// Does a drawn verifier's silence count towards an absence in `epoch`?
///
/// Always, except a founder's during the changeover. A prover still on the earlier
/// build turns a founder away as not drawn, and the founder can only say it heard
/// nothing — so that silence is the two rules disagreeing, not the prover being gone,
/// and the specification settles disagreement between two parts of a network by
/// counting none of it. Members are drawn under both rules alike (a member among the
/// three smallest tickets of a larger pool is among the three smallest of the roll),
/// so no member's silence can be the change speaking. A founder's positive always
/// counts: it carries the prover's own signature.
#[must_use]
pub fn silence_binds(epoch: Epoch, verifier: &[u8; 32], pool: &Pool) -> bool {
    !(changing_over(epoch) && pool.founders.contains(verifier))
}

#[cfg(test)]
mod tests;
