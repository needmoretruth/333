//! Resumption: a sealed connection to a node this node sealed with before, in two
//! short messages instead of the full handshake's 2,488 bytes.
//!
//! FROZEN: the messages and the ticket (spec/stable.md section 5.2).
//!
//! ```text
//! Noise_NNpsk0_25519_ChaChaPoly_SHA256, prologue "333.v2.seal", psk = the ticket's key
//!   1 ->  the ticket's id, then  psk, e         16 + 48 bytes
//!   2 <-  e, ee                                 48 bytes
//!   2 <-  nothing: no such ticket here; the dialler goes on with a full handshake
//! ```
//!
//! Every finished handshake, full or resumed, leaves both sides one ticket: HKDF of
//! its last chaining key with input "333.v2.seal.resume" gives the id (the first 16
//! bytes of the first output) and the key (the second output). The key descends
//! from the ML-KEM secret of the last full handshake, so reading a recorded
//! resumption still takes breaking ML-KEM, unless a ticket was taken from one of the
//! two nodes. A ticket opens one connection: the resumption replaces it by the next,
//! and the old one cannot be computed from the new, so a ticket taken opens no
//! connection made before it. The fresh `ee` keeps two resumptions from the same
//! ticket apart; the answering node shows no static key, since only the node that
//! made the ticket with this one holds its key.

use crate::handshake::{Error, MAX_MESSAGE, PublicKey, Session, session};
use crate::hash::Sha256;
use alloc::vec;
use alloc::vec::Vec;
use clatter::NqHandshakeCore;
use clatter::bytearray::{ByteArray, SensitiveByteArray};
use clatter::crypto::cipher::ChaChaPoly;
use clatter::crypto::dh::X25519;
use clatter::handshakepattern::noise_nn_psk0;
use clatter::traits::{Handshaker, Hash, Rng};
use n333_crypto::domain;

type Nq<R> = NqHandshakeCore<X25519, ChaChaPoly, Sha256, R>;
type Pair = clatter::KeyPair<[u8; 32], SensitiveByteArray<[u8; 32]>>;

/// The length of a ticket's id, which a resumption's first message starts with.
pub const TICKET_ID: usize = 16;

/// What one finished handshake leaves both sides for the next connection between
/// them. Kept secret: its key opens that connection.
#[derive(Clone)]
pub struct Ticket {
    /// The name the dialler sends in the clear; it says nothing about the ticket
    /// before it, so two resumptions do not link to each other.
    pub id: [u8; TICKET_ID],
    key: SensitiveByteArray<[u8; 32]>,
}

impl Ticket {
    pub(crate) fn of_chaining_key(ck: &[u8]) -> Self {
        let (first, key) = Sha256::hkdf(ck, domain::SEAL_RESUME);
        let mut id = [0u8; TICKET_ID];
        id.copy_from_slice(first.as_slice().get(..TICKET_ID).unwrap_or(&[0; TICKET_ID]));
        Self { id, key }
    }
}

/// The ticket id a resumption's first message names, if it is long enough to name one.
#[must_use]
pub fn named(message: &[u8]) -> Option<[u8; TICKET_ID]> {
    message.get(..TICKET_ID)?.try_into().ok()
}

fn start<R: Rng>(dialler: bool, ticket: &Ticket, e: Option<Pair>) -> Result<Nq<R>, Error> {
    let mut hs = Nq::<R>::new(noise_nn_psk0(), domain::SEAL, dialler, None, e, None, None)?;
    hs.push_psk(ticket.key.as_slice());
    Ok(hs)
}

/// The dialler's side of a resumption, between its two messages.
pub struct Resume<R: Rng> {
    hs: Nq<R>,
    /// The static key the node showed in the full handshake the ticket descends from.
    peer: PublicKey,
}

impl<R: Rng> Resume<R> {
    /// Starts a resumption with `ticket`, made with the node that showed `peer`;
    /// gives message 1.
    ///
    /// # Errors
    /// Never with this pattern; kept for clatter's constructors.
    pub fn dial(ticket: &Ticket, peer: PublicKey) -> Result<(Self, Vec<u8>), Error> {
        Self::dial_with(ticket, peer, None)
    }

    pub(crate) fn dial_with(ticket: &Ticket, peer: PublicKey, e: Option<Pair>) -> Result<(Self, Vec<u8>), Error> {
        let mut hs = start::<R>(true, ticket, e)?;
        let mut out = vec![0u8; TICKET_ID + 64];
        out.get_mut(..TICKET_ID).ok_or(Error::Handshake)?.copy_from_slice(&ticket.id);
        let n = hs.write_message(&[], out.get_mut(TICKET_ID..).ok_or(Error::Handshake)?)?;
        out.truncate(TICKET_ID + n);
        Ok((Self { hs, peer }, out))
    }

    /// Takes message 2 and gives the keys. An empty message 2 is not handled here:
    /// it means the node holds no such ticket.
    ///
    /// # Errors
    /// When message 2 is malformed or does not authenticate under the ticket.
    pub fn finish(mut self, message: &[u8]) -> Result<Session, Error> {
        if message.len() > MAX_MESSAGE {
            return Err(Error::Handshake);
        }
        let mut buf = vec![0u8; MAX_MESSAGE];
        self.hs.read_message(message, &mut buf)?;
        session(self.hs, Some(self.peer))
    }

    /// The answering side: takes message 1 (whose id named `ticket`) and gives
    /// message 2 and the keys.
    ///
    /// # Errors
    /// When message 1 is malformed or was not made with this ticket.
    pub fn answer(ticket: &Ticket, message: &[u8]) -> Result<(Vec<u8>, Session), Error> {
        Self::answer_with(ticket, message, None)
    }

    pub(crate) fn answer_with(ticket: &Ticket, message: &[u8], e: Option<Pair>) -> Result<(Vec<u8>, Session), Error> {
        if message.len() > MAX_MESSAGE || named(message) != Some(ticket.id) {
            return Err(Error::Handshake);
        }
        let mut hs = start::<R>(false, ticket, e)?;
        let mut buf = vec![0u8; MAX_MESSAGE];
        hs.read_message(message.get(TICKET_ID..).ok_or(Error::Handshake)?, &mut buf)?;
        let mut out = vec![0u8; 64];
        let n = hs.write_message(&[], &mut out)?;
        out.truncate(n);
        Ok((out, session(hs, None)?))
    }
}

#[cfg(test)]
#[path = "resume_tests.rs"]
mod tests;
