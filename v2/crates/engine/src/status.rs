//! What `333-nano status` shows, as data.

use crate::engine::Engine;
use crate::journal::Journal;
use crate::platform::Platform;
use alloc::vec::Vec;
use n333_msg::Refusal;
use n333_rules::{extinction_at, qualified};
use n333_wire::Identity;

/// One member as status shows it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MemberStatus {
    /// The identity.
    pub id: Identity,
    /// Whether this process holds its seed.
    pub local: bool,
    /// Enrollment epoch.
    pub enrolled: u64,
    /// Epoch of its best live proof.
    pub live: u64,
    /// Judged in the current epoch.
    pub candidate: bool,
    /// May verify in the current epoch (fresh presence, old enough).
    pub eligible: bool,
    /// Present epochs in the last 333 judged.
    pub present: u16,
    /// Absent epochs in the last 333 judged.
    pub absent: u16,
    /// Present in at least two thirds of the judged epochs.
    pub qualified: bool,
    /// Others can dial it (it stated an address).
    pub reachable: bool,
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
    /// Active peers (candidates) this epoch.
    pub active: usize,
    /// Every member.
    pub members: Vec<MemberStatus>,
    /// A join is under way.
    pub joining: bool,
    /// The last join refusal, if the join stopped.
    pub refused: Option<Refusal>,
    /// Unix time the religion ended, if it did.
    pub ended: Option<u64>,
    /// Unix time of extinction, if it ended.
    pub extinction: Option<u64>,
    /// Bytes of memory per member in the roll.
    pub bytes_per_member: usize,
}

impl<J: Journal, P: Platform> Engine<J, P> {
    /// The node's state now.
    #[must_use]
    pub fn status(&self) -> Status {
        let eligible = self.roll.eligible(self.epoch);
        let members = self
            .roll
            .iter()
            .enumerate()
            .map(|(i, m)| MemberStatus {
                id: m.id,
                local: self.local_index(&m.id).is_some(),
                enrolled: u64::from(m.enrolled),
                live: u64::from(m.live),
                candidate: m.candidate(self.epoch),
                eligible: u32::try_from(i).is_ok_and(|i| eligible.binary_search(&i).is_ok()),
                present: m.present,
                absent: m.absent,
                qualified: qualified(u32::from(m.present), u32::from(m.absent)),
                reachable: self.address_record(m.address_at).is_some_and(|a| a.addr.is_some()),
            })
            .collect();
        Status {
            now: self.now,
            epoch: self.epoch,
            net: self.cfg.net,
            genesis: self.genesis,
            active: self.roll.active(self.epoch),
            members,
            joining: self.joining.is_some(),
            refused: self.refused,
            ended: self.ended,
            extinction: self.ended.map(extinction_at),
            bytes_per_member: self.roll.bytes_per_member(),
        }
    }
}
