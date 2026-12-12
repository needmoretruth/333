//! Sealed chunks: what a connection carries after its handshake.
//!
//! FROZEN: a chunk is its length (2 bytes, big-endian) and then that many bytes of
//! ChaCha20-Poly1305 ciphertext under the direction's key, with the chunk's number
//! in that direction as nonce (Noise's `EncryptWithAd`, empty associated data). The
//! plaintext of all chunks one way, end to end, is exactly the frames a plain
//! connection carries. A chunk changed, dropped, repeated or moved fails its tag,
//! and the connection ends there.

use crate::handshake::Error;
use alloc::vec;
use alloc::vec::Vec;
use clatter::cipherstate::CipherState;
use clatter::crypto::cipher::ChaChaPoly;

/// The tag each chunk carries.
pub const TAG_LEN: usize = 16;

/// The most plaintext one chunk holds (Noise's 65,535-byte message, less the tag).
pub const CHUNK_PLAIN: usize = 65_535 - TAG_LEN;

/// The length of the ciphertext a chunk's 2-byte prefix announces, if a chunk can
/// have it (an empty chunk is never sent).
#[must_use]
pub fn chunk_len(prefix: [u8; 2]) -> Option<usize> {
    let n = usize::from(u16::from_be_bytes(prefix));
    (n > TAG_LEN).then_some(n)
}

/// Seals what one side sends.
pub struct Sealer(CipherState<ChaChaPoly>);

impl Sealer {
    pub(crate) const fn new(c: CipherState<ChaChaPoly>) -> Self {
        Self(c)
    }

    /// `plain` as chunks, ready for the socket. Bytes given in one call may be
    /// split over several chunks; nothing is held back between calls.
    ///
    /// # Errors
    /// After 2^64 - 1 chunks (never in practice: the connection then ends).
    pub fn seal(&mut self, plain: &[u8]) -> Result<Vec<u8>, Error> {
        let mut out = Vec::with_capacity(plain.len() + (plain.len() / CHUNK_PLAIN + 1) * (TAG_LEN + 2));
        for part in plain.chunks(CHUNK_PLAIN) {
            let n = part.len() + TAG_LEN;
            let at = out.len() + 2;
            out.extend_from_slice(&u16::try_from(n).map_err(|_| Error::Chunk)?.to_be_bytes());
            out.resize(at + n, 0);
            let room = out.get_mut(at..).ok_or(Error::Chunk)?;
            self.0.encrypt_with_ad(&[], part, room).map_err(|_| Error::Chunk)?;
        }
        Ok(out)
    }
}

/// Opens what the other side sends.
pub struct Opener(CipherState<ChaChaPoly>);

impl Opener {
    pub(crate) const fn new(c: CipherState<ChaChaPoly>) -> Self {
        Self(c)
    }

    /// The plaintext of the next chunk (`chunk` is its ciphertext, after the prefix).
    ///
    /// # Errors
    /// When the chunk does not authenticate: the connection must end.
    pub fn open(&mut self, chunk: &[u8]) -> Result<Vec<u8>, Error> {
        let n = chunk.len().checked_sub(TAG_LEN).filter(|n| *n > 0).ok_or(Error::Chunk)?;
        let mut out = vec![0u8; n];
        self.0.decrypt_with_ad(&[], chunk, &mut out).map_err(|_| Error::Chunk)?;
        Ok(out)
    }
}
