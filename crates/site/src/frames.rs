//! Frames as a node writes them: a four-byte big-endian length, then that many bytes.
//!
//! The board is handed to clients in this shape.

/// Put frames one after another, each behind its length.
///
/// A frame too long for four bytes to announce is left out rather than announced
/// wrongly. Nothing that reaches here is longer than 512 bytes.
pub(crate) fn join<'a>(frames: impl Iterator<Item = &'a [u8]>) -> Vec<u8> {
    let mut out = Vec::new();
    for frame in frames {
        let Ok(length) = u32::try_from(frame.len()) else {
            continue;
        };
        out.extend_from_slice(&length.to_be_bytes());
        out.extend_from_slice(frame);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_frame_stands_behind_its_length() {
        let bytes = join([b"one".as_slice(), b"".as_slice(), b"two!".as_slice()].into_iter());
        assert_eq!(bytes, b"\0\0\0\x03one\0\0\0\0\0\0\0\x04two!".to_vec());
    }
}
