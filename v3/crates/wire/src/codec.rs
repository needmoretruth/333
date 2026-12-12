//! Message bodies: postcard, with trailing bytes refused.

use alloc::vec::Vec;
use core::fmt;
use serde::{Serialize, de::DeserializeOwned};

/// Why a body could not be read.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DecodeError {
    /// The bytes are not a valid encoding of the expected type.
    Malformed,
    /// A valid encoding followed by more bytes (D-45: one message, one encoding).
    Trailing,
}

impl fmt::Display for DecodeError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::Malformed => "malformed body",
            Self::Trailing => "trailing bytes after body",
        })
    }
}

impl core::error::Error for DecodeError {}

/// Encodes a body.
///
/// postcard can only fail on a writer that runs out of room or on a type serde
/// cannot describe; neither happens with a growing vector and our derived types, so
/// failure gives an empty vector, which every reader refuses.
#[must_use]
pub fn encode<T: Serialize>(value: &T) -> Vec<u8> {
    postcard::to_allocvec(value).unwrap_or_default()
}

/// Decodes a body, refusing trailing bytes.
///
/// # Errors
/// [`DecodeError`] when the bytes are not exactly one encoding of `T`.
pub fn decode<T: DeserializeOwned>(bytes: &[u8]) -> Result<T, DecodeError> {
    let (value, rest) = postcard::take_from_bytes::<T>(bytes).map_err(|_| DecodeError::Malformed)?;
    if rest.is_empty() { Ok(value) } else { Err(DecodeError::Trailing) }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn trailing_bytes_are_refused() {
        let mut b = encode(&(7u32, alloc::string::String::from("x")));
        assert_eq!(decode::<(u32, alloc::string::String)>(&b), Ok((7, "x".into())));
        b.push(0);
        assert_eq!(decode::<(u32, alloc::string::String)>(&b), Err(DecodeError::Trailing));
        assert_eq!(decode::<(u32, alloc::string::String)>(&[0xff]), Err(DecodeError::Malformed));
    }
}
