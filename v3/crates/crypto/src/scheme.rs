//! Signature scheme numbers and the frozen parameter set.

/// The SLH-DSA parameter set of scheme 1.
///
/// FROZEN. SLH-DSA-SHA2-256s: the strongest standard set (NIST category 5, the
/// small-signature variant), and the one set for every node on every platform: a
/// weaker option anywhere would make the whole network as weak as its weakest
/// identity (owner, D-94, B50). Measured on the release build
/// (`examples/slh_sets.rs`): signing about 0.33 s, verifying about 0.4 ms, a
/// 29,792-byte signature. A node signs one address record an epoch, so signing costs
/// well under a thousandth of its time; traffic of tens of MB a month is accepted.
pub(crate) type Params = slh_dsa::Sha2_256s;

/// The SLH-DSA parameter set of scheme 2: the same set on SHAKE256 (FIPS 205),
/// the signature of suite 2 (spec/stable.md 12). Same key and signature lengths
/// as scheme 1.
pub(crate) type ParamsShake = slh_dsa::Shake256s;

/// Which signature scheme a signature was made with.
///
/// FROZEN. The number is one byte in front of every signature on the wire, so a
/// new scheme needs no new message format. Numbers 3 and 4 are the one-time
/// bridges ([`crate::bridge::scheme_of`]), which sign only crossings and are not
/// keys of this type.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Scheme {
    /// SLH-DSA-SHA2-256s (FIPS 205), pure mode with an empty context.
    SlhDsaSha2_256s,
    /// SLH-DSA-SHAKE-256s (FIPS 205), the same way: suite 2's signature.
    SlhDsaShake256s,
}

impl Scheme {
    /// The number written on the wire.
    #[must_use]
    pub const fn number(self) -> u8 {
        match self {
            Self::SlhDsaSha2_256s => 1,
            Self::SlhDsaShake256s => 2,
        }
    }

    /// The scheme a wire number names, if this build knows it.
    ///
    /// An unknown number is not malformed: a newer node may use it. The caller treats
    /// a record with an unknown scheme as one it cannot count.
    #[must_use]
    pub const fn from_number(number: u8) -> Option<Self> {
        match number {
            1 => Some(Self::SlhDsaSha2_256s),
            2 => Some(Self::SlhDsaShake256s),
            _ => None,
        }
    }

    /// The hash family the scheme is built on: a break of it is a break of
    /// the scheme.
    #[must_use]
    pub const fn family(self) -> crate::Family {
        match self {
            Self::SlhDsaSha2_256s => crate::Family::Sha2,
            Self::SlhDsaShake256s => crate::Family::Sha3,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn number_round_trips() {
        let s = Scheme::SlhDsaSha2_256s;
        assert_eq!(Scheme::from_number(s.number()), Some(s));
        assert_eq!(Scheme::from_number(0), None);
        assert_eq!(Scheme::from_number(2), Some(Scheme::SlhDsaShake256s));
        assert_eq!(Scheme::from_number(3), None, "a bridge is not a key scheme");
    }
}
