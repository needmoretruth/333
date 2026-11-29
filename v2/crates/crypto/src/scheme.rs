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

/// Which signature scheme a signature was made with.
///
/// FROZEN. The number is one byte in front of every signature on the wire. Only
/// one scheme exists today; the byte is there so that, should SLH-DSA ever need to
/// be replaced, a new scheme can be switched on by rule number and identities can
/// move to it through their pre-committed next keys, without a new message format
/// (design section 10.4).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Scheme {
    /// SLH-DSA-SHA2-256s (FIPS 205), pure mode with an empty context.
    SlhDsaSha2_256s,
}

impl Scheme {
    /// The number written on the wire.
    #[must_use]
    pub const fn number(self) -> u8 {
        match self {
            Self::SlhDsaSha2_256s => 1,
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
            _ => None,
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
        assert_eq!(Scheme::from_number(2), None);
    }
}
