//! Which keys a name's messages use (spec/messages.md 3.1 and 3.2).
//!
//! The identity signs one card with its own slow, large signature. The card's two
//! smaller keys, Ed25519 and ML-DSA-87, then sign each day's keys together: a key
//! for locking letters is only as good as the signature that says whose it is, so
//! that must hold when elliptic curves fall, and the younger lattice library has
//! one of the old kind beside it.

use crate::{ItemId, VERSION};
use alloc::vec::Vec;
use clatter::bytearray::{ByteArray, SensitiveByteArray};
use clatter::crypto::dh::X25519;
use clatter::crypto::kem::rust_crypto_ml_kem::MlKem1024;
use clatter::traits::{Dh, Kem, Rng};
use ed25519_dalek::Signer;
use ml_dsa::MlDsa87;
use n333_crypto::{PublicKey, domain, verify};
use n333_wire::{Identity, Inception, decode, encode};
use serde::{Deserialize, Serialize};
use zeroize::{Zeroize, ZeroizeOnDrop};

/// The bytes of a card signature: Ed25519's 64, then ML-DSA-87's 4,627.
pub const SIGNATURE_LEN: usize = 64 + 4627;

/// An ML-DSA-87 public key.
const ML_LEN: usize = 2592;
/// An ML-KEM-1024 encapsulation key.
pub(crate) const KEM_LEN: usize = 1568;

/// What the identity signs.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
struct CardBody {
    version: u8,
    document: Vec<u8>,
    made: u64,
    ed: [u8; 32],
    ml: Vec<u8>,
    seal: [u8; 32],
}

/// A name's card (FROZEN v1).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Card {
    body: CardBody,
    scheme: u8,
    signature: Vec<u8>,
}

impl Card {
    /// Makes the card of the identity of `document`: `sign` signs with the
    /// identity's key and gives the scheme and the signature.
    pub fn make(document: &Inception, made: u64, secret: &CardSecret, sign: impl FnOnce(&[u8], &[u8]) -> Option<(u8, Vec<u8>)>) -> Option<Self> {
        let body = CardBody {
            version: VERSION,
            document: document.to_bytes().to_vec(),
            made,
            ed: secret.ed().verifying_key().to_bytes(),
            ml: secret.ml_public(),
            seal: secret.seal_public(),
        };
        let (scheme, signature) = sign(domain::MSG_CARD, &encode(&body))?;
        Some(Self { body, scheme, signature })
    }

    /// Reads a card's bytes; the signature is not checked here.
    #[must_use]
    pub fn read(bytes: &[u8]) -> Option<Self> {
        let c: Self = decode(bytes).ok()?;
        (c.body.version == VERSION && c.body.ml.len() == ML_LEN && c.document().is_some() && encode(&c) == bytes).then_some(c)
    }

    /// Its bytes.
    #[must_use]
    pub fn bytes(&self) -> Vec<u8> {
        encode(self)
    }

    /// The identity document it is of.
    #[must_use]
    pub fn document(&self) -> Option<Inception> {
        Inception::from_bytes(&self.body.document)
    }

    /// The name: the hash of the document, so a card cannot name another's.
    #[must_use]
    pub fn name(&self) -> Option<Identity> {
        self.document().map(|d| d.identity())
    }

    /// When it was made; of two cards of one name the later is the name's.
    #[must_use]
    pub const fn made(&self) -> u64 {
        self.body.made
    }

    /// The X25519 key its letters are written with.
    #[must_use]
    pub const fn seal(&self) -> &[u8; 32] {
        &self.body.seal
    }

    /// Whether the identity's key signed it.
    #[must_use]
    pub fn holds(&self, key: &PublicKey) -> bool {
        verify(key, domain::MSG_CARD, &encode(&self.body), self.scheme, &self.signature).is_ok()
    }

    /// Whether the card's keys, both of them, signed `message` under `what`.
    #[must_use]
    pub(crate) fn signed(&self, what: &[u8], message: &[u8], signature: &[u8]) -> bool {
        let Some((ed, ml)) = signature.split_first_chunk::<64>() else { return false };
        let old = ed25519_dalek::VerifyingKey::from_bytes(&self.body.ed)
            .is_ok_and(|k| k.verify_strict(&[what, message].concat(), &ed25519_dalek::Signature::from_bytes(ed)).is_ok());
        old && ml_verifies(&self.body.ml, what, message, ml)
    }
}

fn ml_verifies(key: &[u8], what: &[u8], message: &[u8], signature: &[u8]) -> bool {
    let (Ok(key), Ok(signature)) = (ml_dsa::EncodedVerifyingKey::<MlDsa87>::try_from(key), ml_dsa::Signature::<MlDsa87>::try_from(signature)) else {
        return false;
    };
    ml_dsa::VerifyingKey::<MlDsa87>::decode(&key).verify_with_context(message, what, &signature)
}

/// The secrets of a card, from three seeds.
#[derive(Clone, Zeroize, ZeroizeOnDrop)]
pub struct CardSecret {
    ed: [u8; 32],
    ml: [u8; 32],
    seal: [u8; 32],
}

impl core::fmt::Debug for CardSecret {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        f.write_str("CardSecret")
    }
}

impl CardSecret {
    /// The secrets of these 96 random bytes.
    #[must_use]
    pub fn from_bytes(bytes: &[u8; 96]) -> Self {
        let part = |at: usize| bytes.get(at..).and_then(|b| b.first_chunk::<32>()).copied().unwrap_or_default();
        Self { ed: part(0), ml: part(32), seal: part(64) }
    }

    fn ed(&self) -> ed25519_dalek::SigningKey {
        ed25519_dalek::SigningKey::from_bytes(&self.ed)
    }

    fn ml(&self) -> ml_dsa::SigningKey<MlDsa87> {
        ml_dsa::SigningKey::from_seed(&self.ml.into())
    }

    fn ml_public(&self) -> Vec<u8> {
        self.ml().expanded_key().verifying_key().encode().to_vec()
    }

    pub(crate) fn seal(&self) -> SensitiveByteArray<[u8; 32]> {
        SensitiveByteArray::from_slice(&self.seal)
    }

    fn seal_public(&self) -> [u8; 32] {
        X25519::pubkey(&self.seal())
    }

    /// Signs with both keys (the lattice one deterministically).
    pub(crate) fn sign(&self, what: &[u8], message: &[u8]) -> Option<Vec<u8>> {
        let mut out = self.ed().sign(&[what, message].concat()).to_bytes().to_vec();
        out.extend_from_slice(&self.ml().expanded_key().sign_deterministic(message, what).ok()?.encode());
        Some(out)
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
struct KeysBody {
    version: u8,
    card: ItemId,
    name: Identity,
    day: u32,
    dh: [u8; 32],
    kem: Vec<u8>,
    work: u8,
}

/// A day's keys for locking letters to a name (FROZEN v1).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Keys {
    body: KeysBody,
    signature: Vec<u8>,
}

impl Keys {
    /// States the keys of `day` under the card `card` of `name`; `work` is the
    /// least a first letter needs (section 9).
    #[must_use]
    pub fn make(card: ItemId, name: Identity, day: u32, keys: &DaySecret, work: u8, secret: &CardSecret) -> Option<Self> {
        let body = KeysBody { version: VERSION, card, name, day, dh: X25519::pubkey(&keys.dh()), kem: keys.kem_public.clone(), work };
        let signature = secret.sign(domain::MSG_KEYS, &encode(&body))?;
        Some(Self { body, signature })
    }

    /// Reads a day's keys; the signature is not checked here.
    #[must_use]
    pub fn read(bytes: &[u8]) -> Option<Self> {
        let k: Self = decode(bytes).ok()?;
        (k.body.version == VERSION && k.body.kem.len() == KEM_LEN && k.signature.len() == SIGNATURE_LEN && encode(&k) == bytes).then_some(k)
    }

    /// Its bytes.
    #[must_use]
    pub fn bytes(&self) -> Vec<u8> {
        encode(self)
    }

    /// The id of the card it is under.
    #[must_use]
    pub const fn card(&self) -> &ItemId {
        &self.body.card
    }

    /// Whose.
    #[must_use]
    pub const fn name(&self) -> &Identity {
        &self.body.name
    }

    /// Of which day.
    #[must_use]
    pub const fn day(&self) -> u32 {
        self.body.day
    }

    /// The least work a first letter needs.
    #[must_use]
    pub const fn work(&self) -> u8 {
        self.body.work
    }

    pub(crate) const fn dh(&self) -> &[u8; 32] {
        &self.body.dh
    }

    pub(crate) fn kem(&self) -> &[u8] {
        &self.body.kem
    }

    /// Whether `card`, which must be the card it names, signed it.
    #[must_use]
    pub fn holds(&self, card: &Card) -> bool {
        card.name() == Some(self.body.name) && card.signed(domain::MSG_KEYS, &encode(&self.body), &self.signature)
    }
}

/// The secrets of a day's keys.
#[derive(Clone, Zeroize, ZeroizeOnDrop)]
pub struct DaySecret {
    dh: [u8; 32],
    kem: Vec<u8>,
    #[zeroize(skip)]
    kem_public: Vec<u8>,
}

impl core::fmt::Debug for DaySecret {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        f.write_str("DaySecret")
    }
}

impl DaySecret {
    /// New keys from the runtime's generator.
    pub fn draw<R: Rng>(rng: &mut R) -> Option<Self> {
        let mut dh = [0u8; 32];
        rng.fill_bytes(&mut dh);
        let pair = MlKem1024::genkey_rng(rng).ok()?;
        Some(Self { dh, kem: pair.secret.as_slice().to_vec(), kem_public: pair.public.as_slice().to_vec() })
    }

    /// The secrets as bytes, to keep on the owner's disk.
    #[must_use]
    pub fn to_bytes(&self) -> zeroize::Zeroizing<Vec<u8>> {
        zeroize::Zeroizing::new([&self.dh[..], &self.kem, &self.kem_public].concat())
    }

    /// Reads [`Self::to_bytes`].
    #[must_use]
    pub fn from_bytes(bytes: &[u8]) -> Option<Self> {
        let (dh, rest) = bytes.split_first_chunk::<32>()?;
        let (kem, public) = rest.split_at_checked(rest.len().checked_sub(KEM_LEN)?)?;
        (kem.len() == 3168).then(|| Self { dh: *dh, kem: kem.to_vec(), kem_public: public.to_vec() })
    }

    pub(crate) fn dh(&self) -> SensitiveByteArray<[u8; 32]> {
        SensitiveByteArray::from_slice(&self.dh)
    }

    pub(crate) fn kem(&self) -> &[u8] {
        &self.kem
    }
}
