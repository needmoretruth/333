//! Frames and signed envelopes.

use crate::codec::{DecodeError, decode, encode};
use alloc::vec::Vec;
use serde::{Deserialize, Serialize};

/// Bytes of the length prefix in front of every frame (big-endian `u32`).
pub const LENGTH_LEN: usize = 4;

/// The largest frame accepted, in bytes.
///
/// FROZEN as a floor: a node must accept frames this large. Two megabytes holds a
/// batch of 64 signed records of 30 KB each. The buffer is allocated per frame from
/// the announced length and freed after it, never kept: memory, not traffic, is the
/// constraint (owner, B32).
pub const MAX_FRAME: usize = 2 * 1024 * 1024;

/// The body length a length prefix announces, if acceptable.
#[must_use]
pub fn frame_length(prefix: [u8; LENGTH_LEN]) -> Option<usize> {
    let n = usize::try_from(u32::from_be_bytes(prefix)).ok()?;
    (2..=MAX_FRAME).contains(&n).then_some(n)
}

/// One frame: a kind number and a body.
///
/// The kind is outside the body so that a node can skip a kind it does not know
/// without understanding its body.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Frame {
    /// The kind number (see [`crate::Kind`]).
    pub kind: u16,
    /// The postcard body.
    pub body: Vec<u8>,
}

impl Frame {
    /// A frame of `kind` whose body is `value`.
    #[must_use]
    pub fn of<T: Serialize>(kind: u16, value: &T) -> Self {
        Self { kind, body: encode(value) }
    }

    /// The bytes on the wire, length prefix included.
    #[must_use]
    pub fn to_bytes(&self) -> Vec<u8> {
        let len = u32::try_from(2 + self.body.len()).unwrap_or(u32::MAX);
        let mut out = Vec::with_capacity(LENGTH_LEN + 2 + self.body.len());
        out.extend_from_slice(&len.to_be_bytes());
        out.extend_from_slice(&self.kind.to_be_bytes());
        out.extend_from_slice(&self.body);
        out
    }

    /// Reads the bytes after the length prefix.
    #[must_use]
    pub fn from_bytes(bytes: Vec<u8>) -> Option<Self> {
        let mut bytes = bytes;
        if bytes.len() < 2 {
            return None;
        }
        let body = bytes.split_off(2);
        let kind = u16::from_be_bytes([*bytes.first()?, *bytes.get(1)?]);
        Some(Self { kind, body })
    }

    /// The body read as `T`.
    ///
    /// # Errors
    /// [`DecodeError`] when the body is not exactly one `T`.
    pub fn read<T: serde::de::DeserializeOwned>(&self) -> Result<T, DecodeError> {
        decode(&self.body)
    }
}

/// A signed record: its body, the scheme number and the signature.
///
/// Every record that is passed from node to node (address statement, batch
/// root) is one of these, stored and forwarded as these exact bytes. A record
/// therefore verifies itself wherever it travels: an archive keeps it without
/// trusting whoever sent it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Signed {
    /// The postcard body of the record.
    pub body: Vec<u8>,
    /// The signature scheme number (see `n333_crypto::Scheme`).
    pub scheme: u8,
    /// The signature over the body under the record kind's domain.
    pub signature: Vec<u8>,
}

/// The scheme number of an encoded [`Signed`], read without copying its body
/// or signature: a node refuses records of a retired scheme before it decodes
/// them (spec/stable.md 12).
#[must_use]
pub fn signed_scheme(bytes: &[u8]) -> Option<u8> {
    let (_, rest) = postcard::take_from_bytes::<&[u8]>(bytes).ok()?;
    rest.first().copied()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_scheme_of_a_signed_record_is_read_in_place() {
        let s = Signed { body: alloc::vec![1; 300], scheme: 2, signature: alloc::vec![3; 9] };
        assert_eq!(signed_scheme(&crate::encode(&s)), Some(2));
        assert_eq!(signed_scheme(&[]), None);
    }

    #[test]
    fn frames_round_trip_and_lengths_are_bounded() {
        let f = Frame::of(7, &(1u8, 2u64));
        let b = f.to_bytes();
        let n = frame_length([b[0], b[1], b[2], b[3]]).unwrap();
        assert_eq!(n, b.len() - LENGTH_LEN);
        let g = Frame::from_bytes(b[LENGTH_LEN..].to_vec()).unwrap();
        assert_eq!(g, f);
        assert_eq!(g.read::<(u8, u64)>(), Ok((1, 2)));
        assert_eq!(frame_length(u32::try_from(MAX_FRAME + 1).unwrap().to_be_bytes()), None);
        assert_eq!(frame_length([0, 0, 0, 1]), None);
        assert_eq!(Frame::from_bytes(alloc::vec![1]), None);
    }
}
