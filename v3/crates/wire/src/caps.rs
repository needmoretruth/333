//! Capability flags.
//!
//! A node lists the capability numbers it has in its Hello. Two nodes use a feature
//! only when both list it. Unknown numbers are ignored, never refused: that is what
//! lets a newer node talk to an older one. To keep every node honest about that,
//! each Hello also carries one GREASE number (RFC 8701's idea): a value of the form
//! `0x?a?a` that means nothing. A node that refused unknown numbers would break on
//! the first Hello it saw, long before a real new capability appeared.

use alloc::vec::Vec;
use serde::{Deserialize, Serialize};

/// FROZEN number: the node takes part in set reconciliation (rateless IBLT).
pub const CAP_RECONCILE: u16 = 1;

/// FROZEN number: the node accepts several records in one Items frame.
pub const CAP_BUNDLE: u16 = 2;

/// FROZEN number: the node understands Range before a reconciliation and keeps
/// only the records of the part of the key space it samples (spec/sample.md).
pub const CAP_RANGE: u16 = 3;

/// FROZEN number: a Show frame follows this Hello, and the node dialled answers
/// once it has read it. Listed only by a dialler that expects an identity, so it is
/// not in [`Caps::ours`]; a node that does not know it answers at once and skips
/// the Show.
pub const CAP_SHOW: u16 = 4;

/// FROZEN number: the node answers Recent with what it observed of the
/// identities it watches (spec/archive.md). Stated in the node's address record
/// (`Offer`), with how many epochs it holds, so an archive finds servers without
/// dialling every node; never in a Hello, where it would tell nobody anything new.
pub const CAP_RECENT: u16 = 5;

/// FROZEN number: the node answers Take with the files of the snapshot an
/// archive beside it wrote (spec/archive.md), so a user without a bucket can
/// pass a full archive on. Stated in the address record with the epochs the
/// snapshot covers; never in a Hello.
pub const CAP_SNAPSHOT: u16 = 6;

/// FROZEN number: the address of this record is not the node's own but its door:
/// a node others can dial that holds a connection the node opened to it, and
/// introduces a dialler to it for a simultaneous open (Punch frames, spec/entry.md
/// section 11). Stated in the address record of a node behind a router; never in a
/// Hello. A reader that does not know it dials the door, meets another key and
/// drops it, as it would any address that does not answer.
pub const CAP_DOOR: u16 = 7;

/// FROZEN number: the node takes tags (Tag and Tags frames, spec/stable.md 11):
/// it keeps what its peers push and pull of them and passes them on in answers to
/// pulls. Listed in a Hello by a node whose program keeps tags; a node that does
/// not list it is sent none, so it spends no byte on them.
pub const CAP_TAGS: u16 = 8;

/// FROZEN number: the node keeps the windows of what it observed that have left
/// its attendance window, and answers History with them (spec/archive.md), so an
/// archive that started late or was off for longer than a window fills them from
/// ordinary nodes. Stated in the address record with how many epochs before the
/// window it keeps; never in a Hello.
pub const CAP_HISTORY: u16 = 9;

/// FROZEN number: the node takes recovery and crossing records (kinds 110 and
/// 111, spec/stable.md 12). Listed in every Hello of a build that has them; a
/// node that does not list it is sent none, in reconciliation or pushes, so an
/// older node is not offered again and again what it refuses.
pub const CAP_BRIDGE: u16 = 10;

/// FROZEN number: the node carries letters (spec/messages.md): a connection to it
/// may begin with Carry instead of a Hello. Stated in the address record while
/// the module that does it runs, so carriers find each other; never in a Hello.
pub const CAP_CARRY: u16 = 11;

/// FROZEN number: the node takes a crossing the backup of a document of version 2
/// or 3 signed (a move to a new name, spec/stable.md 12.9). Listed in every Hello
/// of a build that has them; a node that does not list it is sent none, as it
/// would refuse them again at every reconciliation.
pub const CAP_RENAME: u16 = 12;

/// The capability numbers a node has, in the order it sent them.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Caps(pub Vec<u16>);

impl Caps {
    /// The capabilities this build has, plus one GREASE value picked by `salt`.
    #[must_use]
    pub fn ours(salt: u8) -> Self {
        Self(alloc::vec![CAP_RECONCILE, grease(salt), CAP_BUNDLE, CAP_RANGE, CAP_BRIDGE, CAP_RENAME])
    }

    /// Whether both sides can use capability `cap`.
    #[must_use]
    pub fn shared(&self, other: &Self, cap: u16) -> bool {
        !is_grease(cap) && self.0.contains(&cap) && other.0.contains(&cap)
    }
}

/// One of the sixteen GREASE values `0x0a0a, 0x1a1a, .. 0xfafa`.
#[must_use]
pub const fn grease(salt: u8) -> u16 {
    let nibble = (salt & 0x0f) as u16;
    0x0a0a | (nibble << 12) | (nibble << 4)
}

/// Whether `value` is a GREASE value (meaning nothing, to be ignored).
#[must_use]
pub const fn is_grease(value: u16) -> bool {
    value & 0x0f0f == 0x0a0a && (value >> 12) == ((value >> 4) & 0x0f)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn grease_values_are_recognised_and_never_shared() {
        for s in 0..=255u8 {
            assert!(is_grease(grease(s)));
        }
        assert!(!is_grease(CAP_RECONCILE));
        assert!(!is_grease(CAP_BUNDLE));
        let a = Caps::ours(1);
        let b = Caps::ours(2);
        assert!(a.shared(&b, CAP_RECONCILE));
        assert!(!a.shared(&b, grease(1)));
        let old = Caps(alloc::vec![CAP_RECONCILE, 0x7777]);
        assert!(!a.shared(&old, CAP_BUNDLE));
    }
}
