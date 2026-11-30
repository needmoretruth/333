//! The handshake, without I/O: the runtime moves its messages in Seal frames.
//!
//! FROZEN: the four messages (spec/stable.md section 5.1).
//!
//! ```text
//! outer  Noise_NX_25519_ChaChaPoly_SHA256, prologue "333.v2.seal"
//!   1 ->  e                                      32 bytes
//!   2 <-  e, ee, s, es                           96 bytes
//! inner  Noise_pqNN_MLKEM768_ChaChaPoly_SHA256, prologue "333.v2.seal",
//!        after MixHash("clatter.hybrid_dual_layer.outer"), MixKeyAndHash(h_outer);
//!        each message sealed with the outer transport keys
//!   3 ->  e                                      1,200 bytes
//!   4 <-  ekem                                   1,120 bytes
//! ```
//!
//! This is clatter's `HybridDualLayerHandshake` step for step (a test runs one
//! against the other); it is driven by hand only so that the dialler sees the
//! answering node's static key between messages 2 and 3, and stops before it sends
//! anything more to a node that showed the wrong one.

use crate::hash::Sha256;
use crate::resume::Ticket;
use crate::transport::{Opener, Sealer};
use alloc::vec;
use alloc::vec::Vec;
use clatter::bytearray::{ByteArray, SensitiveByteArray};
use clatter::constants::HYBRID_DUAL_LAYER_HANDSHAKE_DOMAIN;
use clatter::crypto::cipher::ChaChaPoly;
use clatter::crypto::dh::X25519;
use clatter::crypto::kem::rust_crypto_ml_kem::MlKem768;
use clatter::handshakepattern::{noise_nx, noise_pqnn};
use clatter::traits::{Dh, Handshaker, Rng};
use clatter::transportstate::TransportState;
use clatter::{KeyPair, NqHandshakeCore, PqHandshakeCore};
use core::fmt;
use n333_crypto::domain;

pub(crate) type Outer<R> = NqHandshakeCore<X25519, ChaChaPoly, Sha256, R>;
pub(crate) type Inner<R> = PqHandshakeCore<MlKem768, MlKem768, ChaChaPoly, Sha256, R>;
type Outward = TransportState<ChaChaPoly, Sha256>;

/// The longest handshake message (message 3 is 1,200 bytes); a Seal frame with a
/// longer body ends the connection.
pub const MAX_MESSAGE: usize = 2048;

/// A node's static X25519 public key, as its address record states it.
pub type PublicKey = [u8; 32];

/// Why a handshake or a sealed connection ends.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Error {
    /// A message was malformed, out of turn, or did not authenticate.
    Handshake,
    /// The answering node showed a static key other than the one its record names.
    WrongKey,
    /// A sealed chunk did not authenticate: changed, reordered, cut or replayed.
    Chunk,
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::Handshake => "the handshake failed",
            Self::WrongKey => "the node showed another key than its record names",
            Self::Chunk => "a sealed chunk did not authenticate",
        })
    }
}

impl<T: Into<clatter::error::HandshakeError>> From<T> for Error {
    fn from(_: T) -> Self {
        Self::Handshake
    }
}

/// A node's static X25519 key: what it shows when it answers a sealed connection.
#[derive(Clone)]
pub struct StaticKey(SensitiveByteArray<[u8; 32]>);

impl StaticKey {
    /// The key of these 32 secret bytes (clamped as X25519 does).
    #[must_use]
    pub fn from_secret(secret: [u8; 32]) -> Self {
        Self(SensitiveByteArray::from_slice(&secret))
    }

    /// The public key, for the node's address record.
    #[must_use]
    pub fn public(&self) -> PublicKey {
        X25519::pubkey(&self.0)
    }

    fn pair(&self) -> KeyPair<[u8; 32], SensitiveByteArray<[u8; 32]>> {
        KeyPair::new(self.public(), self.0.clone())
    }
}

#[allow(clippy::large_enum_variant, reason = "one per handshake in progress, moved from the first variant to the second once")]
enum Step<R: Rng> {
    /// Messages 1 and 2.
    Outer(Outer<R>, Inner<R>),
    /// Messages 3 and 4, sealed with the outer keys.
    Inner(Outward, Inner<R>),
    Failed,
}

/// One side of a handshake in progress.
pub struct Handshake<R: Rng> {
    step: Step<R>,
    /// The dialler's: the static key the answering node must show, if its record
    /// named one.
    expect: Option<PublicKey>,
    /// The static key the answering node showed (the dialler's view).
    shown: Option<PublicKey>,
}

/// A finished handshake: the keys of both directions.
pub struct Session {
    /// Seals what this side sends.
    pub sealer: Sealer,
    /// Opens what the other side sends.
    pub opener: Opener,
    /// The answering node's static key (the dialler's view; `None` on the answering side).
    pub peer: Option<PublicKey>,
    /// The handshake hash: the same on both sides, different for every connection.
    pub hash: [u8; 32],
    /// What the next connection between the two nodes resumes with.
    pub ticket: Ticket,
}

impl<R: Rng> Handshake<R> {
    /// The dialler's side. `expect` is the static key the dialled node's record
    /// names; `None` takes whatever key it shows (an address from an invitation, a
    /// seed list or a DHT answer, which name no key).
    ///
    /// # Errors
    /// Never with these patterns; kept for clatter's constructors.
    pub fn dial(expect: Option<PublicKey>) -> Result<Self, Error> {
        Self::with_keys(true, None, expect, None, None)
    }

    /// The answering side, showing `key`.
    ///
    /// # Errors
    /// Never with these patterns; kept for clatter's constructors.
    pub fn answer(key: &StaticKey) -> Result<Self, Error> {
        Self::with_keys(false, Some(key.pair()), None, None, None)
    }

    /// Both sides with every key given: the test vectors fix the ephemeral keys so
    /// that another implementation can recompute the same bytes.
    pub(crate) fn with_keys(
        dialler: bool,
        s: Option<KeyPair<[u8; 32], SensitiveByteArray<[u8; 32]>>>,
        expect: Option<PublicKey>,
        e: Option<KeyPair<[u8; 32], SensitiveByteArray<[u8; 32]>>>,
        kem: Option<KeyPair<<MlKem768 as clatter::traits::Kem>::PubKey, <MlKem768 as clatter::traits::Kem>::SecretKey>>,
    ) -> Result<Self, Error> {
        let outer = Outer::new(noise_nx(), domain::SEAL, dialler, s, e, None, None)?;
        let inner = Inner::new(noise_pqnn(), domain::SEAL, dialler, None, kem, None, None)?;
        Ok(Self { step: Step::Outer(outer, inner), expect, shown: None })
    }

    /// Whether the handshake is done and [`Self::finish`] gives the keys.
    #[must_use]
    pub fn is_finished(&self) -> bool {
        matches!(&self.step, Step::Inner(_, inner) if inner.is_finished())
    }

    /// The next message this side sends, or `None` when it waits for the other.
    ///
    /// # Errors
    /// When the handshake failed before.
    pub fn outgoing(&mut self) -> Result<Option<Vec<u8>>, Error> {
        let out = match &mut self.step {
            Step::Outer(outer, _) if outer.is_write_turn() => {
                let mut buf = vec![0u8; 256];
                let n = outer.write_message(&[], &mut buf)?;
                buf.truncate(n);
                buf
            }
            Step::Inner(outward, inner) if !inner.is_finished() && inner.is_write_turn() => {
                let mut buf = vec![0u8; MAX_MESSAGE];
                let n = inner.write_message(&[], &mut buf)?;
                buf.truncate(n);
                outward.send_vec(&buf)?
            }
            Step::Failed => return Err(Error::Handshake),
            _ => return Ok(None),
        };
        self.after_outer()?;
        Ok(Some(out))
    }

    /// Takes the other side's next message.
    ///
    /// # Errors
    /// When it is malformed, out of turn, fails to authenticate, or shows a static
    /// key other than the expected one; the handshake cannot go on after.
    pub fn take(&mut self, message: &[u8]) -> Result<(), Error> {
        let r = self.read(message);
        if r.is_err() {
            self.step = Step::Failed;
        }
        r
    }

    fn read(&mut self, message: &[u8]) -> Result<(), Error> {
        if message.len() > MAX_MESSAGE {
            return Err(Error::Handshake);
        }
        let mut buf = vec![0u8; MAX_MESSAGE];
        match &mut self.step {
            Step::Outer(outer, _) if !outer.is_write_turn() => {
                outer.read_message(message, &mut buf)?;
            }
            Step::Inner(outward, inner) if !inner.is_finished() && !inner.is_write_turn() => {
                let plain = outward.receive_vec(message)?;
                inner.read_message(&plain, &mut buf)?;
            }
            _ => return Err(Error::Handshake),
        }
        self.after_outer()
    }

    /// When the outer handshake just finished: checks the static key the
    /// answering node showed, then binds the inner handshake to the outer one.
    fn after_outer(&mut self) -> Result<(), Error> {
        if !matches!(&self.step, Step::Outer(outer, _) if outer.is_finished()) {
            return Ok(());
        }
        let Step::Outer(outer, mut inner) = core::mem::replace(&mut self.step, Step::Failed) else {
            return Err(Error::Handshake);
        };
        if outer.is_initiator() {
            let shown = outer.get_remote_static().ok_or(Error::Handshake)?;
            if self.expect.is_some_and(|k| k != shown) {
                return Err(Error::WrongKey);
            }
            self.shown = Some(shown);
        }
        let outward = outer.finalize()?;
        // What clatter's HybridDualLayerHandshake does when its outer layer ends.
        let state = inner.get_state_mut();
        state.mix_hash(HYBRID_DUAL_LAYER_HANDSHAKE_DOMAIN);
        state.mix_key_and_hash(outward.get_handshake_hash().as_slice());
        self.step = Step::Inner(outward, inner);
        Ok(())
    }

    /// The keys, once [`Self::is_finished`].
    ///
    /// # Errors
    /// When the handshake is not finished.
    pub fn finish(self) -> Result<Session, Error> {
        let Step::Inner(_, inner) = self.step else {
            return Err(Error::Handshake);
        };
        session(inner, self.shown)
    }
}

/// The keys of finished handshake `hs`, and the ticket for the next connection
/// (`crate::resume`) from its last chaining key.
pub(crate) fn session<H: Handshaker<ChaChaPoly, Sha256>>(hs: H, peer: Option<PublicKey>) -> Result<Session, Error> {
    if !hs.is_finished() {
        return Err(Error::Handshake);
    }
    let dialler = hs.is_initiator();
    let ticket = Ticket::of_chaining_key(hs.get_state().get_chaining_key().as_slice());
    let t = hs.finalize()?;
    let mut hash = [0u8; 32];
    hash.copy_from_slice(t.get_handshake_hash().as_slice());
    let c = t.take();
    let (send, receive) = if dialler { (c.initiator_to_responder, c.responder_to_initiator) } else { (c.responder_to_initiator, c.initiator_to_responder) };
    Ok(Session { sealer: Sealer::new(send), opener: Opener::new(receive), peer, hash, ticket })
}

#[cfg(test)]
#[path = "handshake_tests.rs"]
pub(crate) mod tests;
