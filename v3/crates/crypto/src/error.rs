//! What can be wrong with a signature.

use core::fmt;

/// Why a signature was not accepted.
///
/// The variants are kept apart because the protocol treats them differently: an
/// unknown scheme means "cannot count this record" (a newer node may know it), the
/// others mean "this record is false".
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Error {
    /// The scheme number is not one this build knows.
    UnknownScheme(u8),
    /// The bytes have the wrong length, or the key is not a key.
    Malformed,
    /// The signature does not verify.
    Invalid,
    /// The implementation refused to sign.
    Signing,
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::UnknownScheme(n) => write!(f, "unknown signature scheme {n}"),
            Self::Malformed => f.write_str("malformed signature or key"),
            Self::Invalid => f.write_str("signature does not verify"),
            Self::Signing => f.write_str("signing failed"),
        }
    }
}

impl core::error::Error for Error {}
