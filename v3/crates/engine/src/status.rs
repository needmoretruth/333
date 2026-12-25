//! What `333-nano status` shows, as data. Every number is this node's own
//! observation; another node may see other numbers, and neither is wrong.

use crate::contact::JoinFailure;
use crate::engine::Engine;
use crate::journal::Journal;
use crate::platform::Platform;
use alloc::string::String;
use alloc::vec::Vec;
use n333_roll::{Estimate, Watch};
use n333_rules::standing;
use n333_wire::Identity;

/// One watched identity, or one of this node's own not yet watched, as status
/// shows it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct IdentityStatus {
    /// The identity.
    pub id: Identity,
    /// Whether this process holds its seed.
    pub local: bool,
    /// Whether this node prays for it from a kit, without its key (`crate::guest`).
    pub guest: bool,
    /// My seen period: the epochs this node has seen it in, from the first (or
    /// from the age it inherited) to the current one, both counted, so that it is
    /// never smaller than the present count.
    pub seen_for: u64,
    /// Epochs this node counted it present in, of the last 333.
    pub present: u32,
    /// Epochs this node watched it and did not receive its leaf, of the last 333.
    pub absent: u32,
    /// Present in at least two thirds of the epochs marked (shown to the user;
    /// no rule reads it).
    pub standing: bool,
    /// Counted present in this epoch or the one before.
    pub now: bool,
    /// Its leaf of the current epoch came (`now` also takes the epoch before).
    pub praying: bool,
    /// The newest epoch this node counted it present in, of the last 333.
    pub last: Option<u64>,
    /// It took a leaf of this node's identities this epoch.
    pub took: bool,
    /// Others can dial it (it stated an address).
    pub reachable: bool,
    /// It was proven to have signed two contradicting records.
    pub duplicity: bool,
    /// The epoch its recovery key moved it to a new key in, if it did.
    pub rotated: Option<u64>,
    /// The first eight bytes of the key it signs with: nodes with the same
    /// owner are one identity's (spec/stable.md 4.2).
    pub owner: u64,
    /// The names it went by before, the last one first, as the crossings this
    /// node took say (spec/stable.md 12.4 and 12.9).
    pub was: Vec<Identity>,
}

/// The state of a node.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Status {
    /// Unix time.
    pub now: u64,
    /// The current epoch.
    pub epoch: u64,
    /// Epoch length in seconds.
    pub net: u32,
    /// The genesis identity, once known.
    pub genesis: Option<Identity>,
    /// Active peers: identities counted present in the epoch before.
    pub active: usize,
    /// Identities counted present in the current epoch so far: whose leaf for
    /// it arrived (a board's screen shows it as praying now).
    pub praying: usize,
    /// Identities watched.
    pub watched: usize,
    /// K, the most identities this node watches.
    pub limit: usize,
    /// Every watched identity.
    pub identities: Vec<IdentityStatus>,
    /// A join is under way.
    pub joining: bool,
    /// Why the join stopped, if it did.
    pub refused: Option<JoinFailure>,
    /// Whether this node holds `333.txt`.
    pub file: bool,
    /// Bytes of memory per watched identity.
    pub bytes_per_identity: usize,
    /// The neighbours this epoch (pinned first).
    pub neighbours: Vec<Identity>,
    /// First contacts reached in this run, by entry source.
    pub first_contacts: Vec<(crate::entry::Source, usize)>,
    /// Nodes in the DHT routing table.
    pub dht_nodes: usize,
    /// Peers that took a local identity's leaf from this node this epoch so far.
    pub took_leaf: usize,
    /// The same in the epoch before.
    pub took_leaf_before: usize,
    /// When the first of them took it (unix seconds).
    pub took_leaf_at: Option<u64>,
    /// When a node this node chose to dial (or its inviter) last answered.
    pub last_contact: Option<u64>,
    /// When a node of this network last dialled this one.
    pub last_reached: Option<u64>,
    /// The address the first local identity's record of this epoch states, when
    /// it differs from the one this node states now (one record an epoch: the
    /// new address takes over at the next epoch).
    pub stated_before: Option<Option<String>>,
    /// How many nodes were present in the epoch before, by this node's
    /// sample (spec/sample.md); a count while it watches everybody it heard of.
    pub estimate: Estimate,
    /// The official counts (spec/stable.md 8) by this node's sample: the
    /// network's believers (`believers`) and the nodes praying now, whose leaf
    /// of this epoch came (`present`).
    pub counts: Estimate,
    /// Identities this node knows to be retired for good (no longer watched).
    pub retired: usize,
}

impl<J: Journal, P: Platform> Engine<J, P> {
    /// Its own names the network has no record of yet (a name just found, a node
    /// still connecting): listed too, seen by no one, so the window shows a mark
    /// the moment the name is made rather than once the network has it.
    fn unwatched_own(&self) -> Vec<IdentityStatus> {
        self.locals
            .iter()
            .enumerate()
            .filter(|(i, l)| self.live(*i) && self.watch.find(&l.id).is_none())
            .map(|(_, l)| IdentityStatus {
                id: l.id,
                local: true,
                guest: false,
                seen_for: 0,
                present: 0,
                absent: 0,
                standing: false,
                now: false,
                praying: false,
                last: None,
                took: false,
                reachable: false,
                duplicity: false,
                rotated: self.rotated(&l.id),
                owner: crate::nodes::owner_of(&l.inception.key),
                was: self.names_before(&l.id),
            })
            .collect()
    }

    /// What this node knows of one identity it watches.
    fn watched(&self, e: &n333_roll::Entry) -> IdentityStatus {
        let (epoch, base) = (self.epoch, self.watch.base());
        let (present, absent) = (self.watch.present(e), self.watch.absent(e));
        IdentityStatus {
            id: e.id,
            local: self.local_index(&e.id).is_some(),
            guest: self.guests.contains_key(&e.id),
            seen_for: epoch.saturating_sub(u64::from(e.first_seen)) + 1,
            present,
            absent,
            standing: standing(present, absent),
            now: e.present.get(base, epoch) || epoch.checked_sub(1).is_some_and(|p| e.present.get(base, p)),
            praying: e.present.get(base, epoch),
            last: e.present.newest(base),
            took: self.has_taken(&e.id),
            reachable: self.reachable.contains_key(&e.id),
            duplicity: self.duplicity.contains_key(&e.id),
            rotated: self.rotated(&e.id),
            owner: e.owner,
            was: self.names_before(&e.id),
        }
    }

    /// The node's state now.
    #[must_use]
    pub fn status(&self) -> Status {
        let epoch = self.epoch;
        let mut identities: Vec<IdentityStatus> = self.watch.iter().map(|e| self.watched(e)).collect();
        identities.extend(self.unwatched_own());
        Status {
            now: self.now,
            epoch,
            net: self.cfg.net,
            genesis: self.genesis,
            active: self.watch.counted(epoch.saturating_sub(1)),
            praying: self.watch.counted(epoch),
            watched: self.watch.len(),
            limit: self.watch.limit(),
            identities,
            joining: self.joining.is_some(),
            refused: self.refused,
            file: self.has_file,
            bytes_per_identity: Watch::bytes_per_entry(),
            neighbours: self.nb.chosen.clone(),
            first_contacts: self.entry.reached.iter().filter_map(|(s, n)| Some((crate::entry::Source::from_number(*s)?, *n))).collect(),
            dht_nodes: self.dht.table.len(),
            took_leaf: self.took_counts().0,
            took_leaf_before: self.took_counts().1,
            took_leaf_at: self.took_at(),
            last_contact: self.entry.last_contact,
            last_reached: self.entry.last_reached,
            stated_before: self.stated_before(),
            estimate: self.watch.estimate(epoch.saturating_sub(1)),
            counts: self.watch.estimate(epoch),
            retired: self.retired(),
        }
    }
}
