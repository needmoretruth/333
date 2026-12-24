//! Locking a letter to a name's keys of a day (spec/messages.md 3.3 and 4).
//!
//! FROZEN v1. A letter is
//!
//! ```text
//! version  1 byte      1
//! day      4 bytes BE  the day it was sent
//! bits     1 byte      how much of the reader's place it shows
//! place    4 bytes BE
//! kem      1,568 bytes ML-KEM-1024 ciphertext to the reader's `kem`
//! noise    the one message of Noise_Xpsk0_25519_ChaChaPoly_SHA256: reader's static
//!          `dh`, sender's static `seal`, psk = the ML-KEM secret,
//!          prologue = "333.v2.msg.letter" and everything before it
//! nonce    8 bytes BE
//! ```
//!
//! exactly one of six sizes long. The Noise messages and the ML-KEM are clatter's
//! and RustCrypto's; what is ours is which of them, and in what order.

use crate::card::KEM_LEN;
use crate::item::mask;
use crate::{CardSecret, DaySecret, Keys, NONCE_LEN, VERSION};
use alloc::string::String;
use alloc::vec;
use alloc::vec::Vec;
use clatter::bytearray::{ByteArray, SensitiveByteArray};
use clatter::crypto::cipher::ChaChaPoly;
use clatter::crypto::dh::X25519;
use clatter::crypto::kem::rust_crypto_ml_kem::MlKem1024;
use clatter::handshakepattern::{HandshakePattern, noise_x};
use clatter::traits::{Dh, Handshaker, Kem, Rng};
use clatter::{KeyPair, NqHandshakeCore};
use n333_crypto::domain;
use n333_seal::hash::Sha256;
use n333_wire::Identity;
use serde::{Deserialize, Serialize};
use zeroize::{Zeroize, Zeroizing};

/// The six sizes of a letter (FROZEN v1).
pub const SIZES: [usize; 6] = [2048, 4096, 8192, 16_384, 32_768, 65_536];

/// The most letters one message is cut into (FROZEN v1).
pub const PARTS_MAX: u16 = 256;

/// version, day, bits, place.
const HEAD: usize = 10;
/// The sender's ephemeral key, its static key and tag, the tag of the inside.
const NOISE_OVER: usize = 32 + 48 + 16;
/// What locking adds to the inside.
pub const LOCKED_OVER: usize = HEAD + KEM_LEN + NOISE_OVER + NONCE_LEN;
/// The most the inside's fields take beside its kind and text: two names, the
/// letter's number, the time, and the lengths.
const FIELDS: usize = 32 + 32 + 16 + 10 + 1 + 3 + 3 + 3;

type Noise<R> = NqHandshakeCore<X25519, ChaChaPoly, Sha256, R>;

fn pattern() -> HandshakePattern {
    noise_x().add_psks(&[0], "Xpsk0")
}

/// What is locked in a letter.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Inside {
    /// Who wrote it.
    pub from: Identity,
    /// To whom.
    pub to: Identity,
    /// The message's own number, the same in all its parts and every time it is
    /// sent again.
    pub letter: [u8; 16],
    /// When, by its writer.
    pub at: u64,
    /// What it is (see [`is_kind`]).
    pub kind: String,
    /// Which part, from 0.
    pub part: u16,
    /// Of how many.
    pub parts: u16,
    /// What it says.
    pub text: Vec<u8>,
}

impl Drop for Inside {
    fn drop(&mut self) {
        self.text.zeroize();
    }
}

/// Whether a word may be a message's kind: 1 to 32 of `a-z 0-9 . -`.
#[must_use]
pub fn is_kind(word: &str) -> bool {
    (1..=32).contains(&word.len()) && word.bytes().all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || matches!(b, b'.' | b'-'))
}

/// How much text of a `kind` a letter of `size` holds.
#[must_use]
pub fn room(size: usize, kind: &str) -> usize {
    size.saturating_sub(LOCKED_OVER + FIELDS + kind.len())
}

/// How much of the reader's place a letter shows: `bits` of it.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Slot {
    /// How many bits.
    pub bits: u8,
    /// They, and zeros.
    pub place: u32,
}

fn prologue(head: &[u8]) -> Vec<u8> {
    [domain::MSG_LETTER, head].concat()
}

/// Locks `inside` to the reader's `keys`, in the smallest size that holds it, with
/// nonce 0. `None` when it is too long for one letter.
pub fn lock<R: Rng>(rng: &mut R, keys: &Keys, sender: &CardSecret, inside: &Inside, day: u32, slot: Slot) -> Option<Vec<u8>> {
    lock_with(rng, keys, sender, inside, day, slot, None)
}

/// [`lock`] with the ephemeral key given, for the vectors.
pub(crate) fn lock_with<R: Rng>(
    rng: &mut R,
    keys: &Keys,
    sender: &CardSecret,
    inside: &Inside,
    day: u32,
    slot: Slot,
    ephemeral: Option<KeyPair<[u8; 32], SensitiveByteArray<[u8; 32]>>>,
) -> Option<Vec<u8>> {
    if !is_kind(&inside.kind) || inside.parts == 0 || inside.parts > PARTS_MAX || inside.part >= inside.parts {
        return None;
    }
    let mut plain = Zeroizing::new(postcard::to_allocvec(inside).ok()?);
    let size = SIZES.into_iter().find(|s| s.saturating_sub(LOCKED_OVER) >= plain.len())?;
    let padded = size - LOCKED_OVER;
    // Room for all of it first, so that growing leaves no copy behind.
    let mut full = Zeroizing::new(Vec::with_capacity(padded));
    full.extend_from_slice(&plain);
    full.resize(padded, 0);
    plain.zeroize();

    let (ct, secret) = MlKem1024::encapsulate(keys.kem(), rng).ok()?;
    let mut out = Vec::with_capacity(size);
    out.push(VERSION);
    out.extend_from_slice(&day.to_be_bytes());
    out.push(slot.bits);
    out.extend_from_slice(&(slot.place & mask(slot.bits)).to_be_bytes());
    out.extend_from_slice(ct.as_slice());
    let seal = sender.seal();
    let mut noise =
        Noise::<R>::new(pattern(), &prologue(&out), true, Some(KeyPair::new(X25519::pubkey(&seal), seal)), ephemeral, Some(*keys.dh()), None).ok()?;
    noise.push_psk(secret.as_slice());
    let mut message = vec![0u8; padded + NOISE_OVER];
    let n = noise.write_message(&full, &mut message).ok()?;
    out.extend_from_slice(message.get(..n)?);
    out.extend_from_slice(&[0; NONCE_LEN]);
    (out.len() == size).then_some(out)
}

/// A letter as whoever carries it sees it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Letter<'a> {
    /// The day it was sent.
    pub day: u32,
    /// Where on the ring it belongs, as far as it says.
    pub slot: Slot,
    head: &'a [u8],
    kem: &'a [u8],
    noise: &'a [u8],
}

impl<'a> Letter<'a> {
    /// Reads a letter's bytes.
    #[must_use]
    pub fn read(bytes: &'a [u8]) -> Option<Self> {
        if !SIZES.contains(&bytes.len()) || bytes.first() != Some(&VERSION) {
            return None;
        }
        let (head, rest) = bytes.split_at_checked(HEAD + KEM_LEN)?;
        let kem = head.get(HEAD..)?;
        let noise = rest.get(..rest.len().checked_sub(NONCE_LEN)?)?;
        let day = u32::from_be_bytes(*head.get(1..)?.first_chunk::<4>()?);
        let slot = Slot { bits: *head.get(5)?, place: u32::from_be_bytes(*head.get(6..)?.first_chunk::<4>()?) };
        (slot.bits <= 32 && slot.place & !mask(slot.bits) == 0).then_some(Self { day, slot, head, kem, noise })
    }

    /// Opens it with a day's secrets: what it says and the X25519 key that wrote
    /// it, or `None` when it is not locked to them.
    #[must_use]
    pub fn open<R: Rng>(&self, keys: &DaySecret) -> Option<(Inside, [u8; 32])> {
        let secret = MlKem1024::decapsulate(self.kem, keys.kem()).ok()?;
        let dh = keys.dh();
        let mut noise = Noise::<R>::new(pattern(), &prologue(self.head), false, Some(KeyPair::new(X25519::pubkey(&dh), dh)), None, None, None).ok()?;
        noise.push_psk(secret.as_slice());
        let mut plain = Zeroizing::new(vec![0u8; self.noise.len()]);
        let n = noise.read_message(self.noise, &mut plain).ok()?;
        let shown = noise.get_remote_static()?;
        let (inside, zeros) = postcard::take_from_bytes::<Inside>(plain.get(..n)?).ok()?;
        let good = is_kind(&inside.kind) && inside.parts <= PARTS_MAX && inside.part < inside.parts && zeros.iter().all(|z| *z == 0);
        good.then_some((inside, shown))
    }
}
