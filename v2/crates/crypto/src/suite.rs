//! Suites: which hash family and which signature scheme an identity runs on.
//!
//! An identity runs on one suite at a time: its presence chains are hashed in
//! the suite's family and its records signed in the suite's scheme. Suite 1 is
//! what 333 began on; a crossing (spec/stable.md 12) moves an identity to
//! another suite, chosen when the crossing is made, not when the identity was.
//! Suite 2 exists so that the move is shown working today: a build that knows
//! a suite can take identities that crossed into it.

use crate::family::Family;
use crate::scheme::Scheme;

/// One suite, by its number.
///
/// FROZEN: the numbers are in crossing records. A new suite takes a new number.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Suite {
    /// SHA-256 chains and SLH-DSA-SHA2-256s.
    One,
    /// SHA3-256 chains and SLH-DSA-SHAKE-256s.
    Two,
}

impl Suite {
    /// The number written in records.
    #[must_use]
    pub const fn number(self) -> u16 {
        match self {
            Self::One => 1,
            Self::Two => 2,
        }
    }

    /// The suite a number names, if this build knows it.
    #[must_use]
    pub const fn from_number(number: u16) -> Option<Self> {
        match number {
            1 => Some(Self::One),
            2 => Some(Self::Two),
            _ => None,
        }
    }

    /// The family its presence chains and key derivations hash in.
    #[must_use]
    pub const fn family(self) -> Family {
        match self {
            Self::One => Family::Sha2,
            Self::Two => Family::Sha3,
        }
    }

    /// The families the names of its documents (version 3) are made in, half
    /// of each (spec/stable.md 12.5): more than one, so a name stands while
    /// one of them does. Suite 2 names in SHA3-256 and BLAKE2s-256.
    #[must_use]
    pub const fn name_families(self) -> &'static [Family] {
        match self {
            Self::One | Self::Two => &[Family::Sha3, Family::Blake2s],
        }
    }

    /// The scheme its records are signed in.
    #[must_use]
    pub const fn scheme(self) -> Scheme {
        match self {
            Self::One => Scheme::SlhDsaSha2_256s,
            Self::Two => Scheme::SlhDsaShake256s,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn numbers_round_trip() {
        for s in [Suite::One, Suite::Two] {
            assert_eq!(Suite::from_number(s.number()), Some(s));
        }
        assert_eq!(Suite::from_number(3), None);
        assert_ne!(Suite::Two.family(), Family::Sha2);
    }
}
