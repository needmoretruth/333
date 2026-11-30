//! The handshake with every random choice fixed, for the test vectors.
//!
//! Another implementation recomputes the same four messages from the same keys:
//! the ephemeral X25519 keys of both sides, the dialler's ML-KEM-768 key pair from
//! its 64-byte seed (FIPS 203 `ML-KEM.KeyGen_internal(d, z)`), and the answering
//! side's encapsulation randomness, which is fixed to the bytes 00 01 .. 1f; then a
//! resumption with the ticket that handshake left, from two more ephemeral keys.
//! Never used on a connection: nothing outside this module can choose this generator.

use crate::handshake::{Error, Handshake, Session, StaticKey};
use crate::resume::{Resume, TICKET_ID, Ticket};
use alloc::vec::Vec;
use clatter::KeyPair;
use clatter::bytearray::{ByteArray, SensitiveByteArray};
use clatter::crypto::dh::X25519;
use clatter::crypto::kem::rust_crypto_ml_kem::MlKem768;
use clatter::rand_core::{CryptoRng, Error as RandError, RngCore};
use clatter::traits::{Dh, Kem};

/// Gives back fixed bytes: the given ones, then 00 01 02 .. counting on.
#[derive(Clone, Default)]
struct Replay {
    given: Vec<u8>,
    at: usize,
}

impl RngCore for Replay {
    fn next_u32(&mut self) -> u32 {
        let mut b = [0u8; 4];
        self.fill_bytes(&mut b);
        u32::from_le_bytes(b)
    }

    fn next_u64(&mut self) -> u64 {
        let mut b = [0u8; 8];
        self.fill_bytes(&mut b);
        u64::from_le_bytes(b)
    }

    fn fill_bytes(&mut self, dest: &mut [u8]) {
        for d in dest {
            *d = self.given.get(self.at).copied().unwrap_or(self.at.wrapping_sub(self.given.len()) as u8);
            self.at += 1;
        }
    }

    fn try_fill_bytes(&mut self, dest: &mut [u8]) -> Result<(), RandError> {
        self.fill_bytes(dest);
        Ok(())
    }
}

impl CryptoRng for Replay {}

/// What the vector fixes.
pub struct Inputs {
    /// The answering node's static secret.
    pub responder_static: [u8; 32],
    /// The dialler's ephemeral X25519 secret.
    pub dialler_ephemeral: [u8; 32],
    /// The answering side's ephemeral X25519 secret.
    pub responder_ephemeral: [u8; 32],
    /// The dialler's ML-KEM-768 seed: d, then z.
    pub kem_seed: [u8; 64],
    /// The dialler's ephemeral X25519 secret in the resumption.
    pub resume_dialler_ephemeral: [u8; 32],
    /// The answering side's ephemeral X25519 secret in the resumption.
    pub resume_responder_ephemeral: [u8; 32],
}

/// What both sides compute.
pub struct Transcript {
    /// The four handshake messages, in order.
    pub messages: [Vec<u8>; 4],
    /// The handshake hash.
    pub hash: [u8; 32],
    /// The first chunk each way when the plaintext is `333` (dialler's first).
    pub chunks: [Vec<u8>; 2],
    /// The id of the ticket the handshake left.
    pub ticket: [u8; TICKET_ID],
    /// The two messages of the resumption with that ticket.
    pub resume: [Vec<u8>; 2],
    /// The resumption's handshake hash.
    pub resume_hash: [u8; 32],
    /// The resumption's first chunk each way (`333`, dialler's first).
    pub resume_chunks: [Vec<u8>; 2],
    /// The id of the ticket the resumption leaves.
    pub next_ticket: [u8; TICKET_ID],
}

/// A ticket made from fixed bytes, for tests of what keeps tickets.
#[must_use]
pub fn ticket(n: u8) -> Ticket {
    Ticket::of_chaining_key(&[n; 32])
}

fn first_chunks(d: &mut Session, r: &mut Session) -> Result<[Vec<u8>; 2], Error> {
    if d.hash != r.hash {
        return Err(Error::Handshake);
    }
    Ok([d.sealer.seal(b"333")?, r.sealer.seal(b"333")?])
}

fn pair(secret: [u8; 32]) -> KeyPair<[u8; 32], SensitiveByteArray<[u8; 32]>> {
    let s = SensitiveByteArray::from_slice(&secret);
    KeyPair::new(X25519::pubkey(&s), s)
}

/// Runs both sides of one handshake with the fixed keys.
///
/// # Errors
/// If the two sides do not agree (they always do).
pub fn run(i: &Inputs) -> Result<Transcript, Error> {
    let mut seed = Replay { given: i.kem_seed.to_vec(), at: 0 };
    let kem = MlKem768::genkey_rng(&mut seed).map_err(|_| Error::Handshake)?;
    let key = StaticKey::from_secret(i.responder_static);
    let mut d = Handshake::<Replay>::with_keys(true, None, Some(key.public()), Some(pair(i.dialler_ephemeral)), Some(kem))?;
    let mut r = Handshake::<Replay>::with_keys(false, Some(pair(i.responder_static)), None, Some(pair(i.responder_ephemeral)), None)?;
    let mut messages: [Vec<u8>; 4] = Default::default();
    for (n, m) in messages.iter_mut().enumerate() {
        let (from, to) = if n % 2 == 0 { (&mut d, &mut r) } else { (&mut r, &mut d) };
        *m = from.outgoing()?.ok_or(Error::Handshake)?;
        to.take(m)?;
    }
    let (mut d, mut r) = (d.finish()?, r.finish()?);
    let chunks = first_chunks(&mut d, &mut r)?;
    let peer = d.peer.ok_or(Error::Handshake)?;
    let (rd, m1) = Resume::<Replay>::dial_with(&d.ticket, peer, Some(pair(i.resume_dialler_ephemeral)))?;
    let (m2, mut r2) = Resume::<Replay>::answer_with(&r.ticket, &m1, Some(pair(i.resume_responder_ephemeral)))?;
    let mut d2 = rd.finish(&m2)?;
    let resume_chunks = first_chunks(&mut d2, &mut r2)?;
    Ok(Transcript { messages, hash: d.hash, chunks, ticket: d.ticket.id, resume: [m1, m2], resume_hash: d2.hash, resume_chunks, next_ticket: d2.ticket.id })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_vector_is_the_same_every_time() {
        let i = Inputs {
            responder_static: [1; 32],
            dialler_ephemeral: [2; 32],
            responder_ephemeral: [3; 32],
            kem_seed: [4; 64],
            resume_dialler_ephemeral: [5; 32],
            resume_responder_ephemeral: [6; 32],
        };
        let (a, b) = (run(&i).unwrap(), run(&i).unwrap());
        assert_eq!(a.messages, b.messages);
        assert_eq!(a.hash, b.hash);
        assert_eq!(a.chunks, b.chunks);
        assert_eq!(a.chunks[0].len(), 2 + 3 + 16);
        assert_eq!((a.resume, a.resume_hash, a.next_ticket), (b.resume, b.resume_hash, b.next_ticket));
        assert_ne!(a.ticket, a.next_ticket);
    }
}
