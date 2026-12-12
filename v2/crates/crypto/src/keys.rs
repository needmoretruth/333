//! Keys, all derived from one 32-byte seed.
//!
//! An identity's whole secret is its seed: the presence chains and every key
//! generation come out of it by domain-separated hashing. That is why a backup is
//! 32 bytes, and why several nodes holding the same seed are the same identity
//! (design section 7.1).

use crate::Digest;
use crate::domain;
use crate::hash::hash_parts;
use crate::scheme::{Params, ParamsShake, Scheme};
use crate::suite::Suite;
use slh_dsa::{SigningKey, VerifyingKey};
use zeroize::{Zeroize, ZeroizeOnDrop};

/// Length of the security parameter `n` of the frozen parameter set, in bytes.
pub(crate) const N: usize = 32;

/// Length of a public key: `PK.seed || PK.root`, `2n` bytes (FIPS 205).
pub const PUBLIC_KEY_LEN: usize = 2 * N;

/// The 32 secret bytes of one identity, wiped from memory when dropped.
#[derive(Clone, Zeroize, ZeroizeOnDrop)]
pub struct Seed([u8; 32]);

impl Seed {
    /// Wraps bytes that came from the operating system's randomness (or a backup).
    #[must_use]
    pub const fn from_bytes(bytes: [u8; 32]) -> Self {
        Self(bytes)
    }

    /// The raw bytes, for the presence chains and for writing the backup file.
    #[must_use]
    pub const fn as_bytes(&self) -> &[u8; 32] {
        &self.0
    }
}

impl core::fmt::Debug for Seed {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        f.write_str("Seed(..)")
    }
}

/// The public key of one key generation: what others verify signatures with.
#[derive(Clone, Copy, PartialEq, Eq, Hash)]
pub struct PublicKey(pub [u8; PUBLIC_KEY_LEN]);

impl PublicKey {
    /// The pre-rotation commitment to this key.
    ///
    /// An identity document carries the commitment of its recovery key
    /// ([`crate::Backup::recovery`]), which no node holds. A rotation or retirement
    /// reveals the key and anybody checks it hashes to the commitment (KERI
    /// pre-rotation). A thief with a node's seed cannot sign either: the recovery
    /// key comes from the backup, never from a seed. (A document made before
    /// backups committed to generation 1 of its own seed, which protects nothing.)
    #[must_use]
    pub fn commitment(&self) -> Digest {
        hash_parts(domain::NEXT_KEYS, &[&self.0])
    }

    pub(crate) fn verifying(&self) -> Option<VerifyingKey<Params>> {
        VerifyingKey::<Params>::try_from(&self.0[..]).ok()
    }

    pub(crate) fn verifying_shake(&self) -> Option<VerifyingKey<ParamsShake>> {
        VerifyingKey::<ParamsShake>::try_from(&self.0[..]).ok()
    }
}

impl core::fmt::Debug for PublicKey {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        write!(f, "PublicKey({:02x?}..)", self.0.get(N..N + 4).unwrap_or_default())
    }
}

/// The secret key of one key generation (`4n` = 128 bytes, zeroized on drop),
/// in the scheme of its suite.
pub struct SecretKey(pub(crate) Inner);

pub(crate) enum Inner {
    Sha2(SigningKey<Params>),
    Shake(SigningKey<ParamsShake>),
}

impl SecretKey {
    /// Derives generation `generation` of the key of `seed`.
    ///
    /// FROZEN: the derivation is part of every identity. `SK.seed`, `SK.prf` and
    /// `PK.seed` are `H("333.v2.key.slh", seed, generation, part)` for parts 0, 1, 2,
    /// fed to `slh_keygen_internal` (FIPS 205, Algorithm 18). Key generation builds
    /// the top XMSS tree of the hypertree; it is done once per identity per process.
    #[must_use]
    pub fn derive(seed: &Seed, generation: u32) -> Self {
        Self::derive_in(Suite::One, seed, generation)
    }

    /// The same in `suite`: the parts are hashed in the suite's family and the
    /// key is of the suite's scheme. Suite 1 is [`Self::derive`].
    #[must_use]
    pub fn derive_in(suite: Suite, seed: &Seed, generation: u32) -> Self {
        let g = generation.to_be_bytes();
        let mut parts = [[0u8; N]; 3];
        for (i, part) in (0u8..).zip(parts.iter_mut()) {
            *part = suite.family().hash_parts(domain::KEY_SLH, &[seed.as_bytes(), &g, &[i]]);
        }
        let [sk_seed, sk_prf, pk_seed] = &parts;
        let key = match suite.scheme() {
            Scheme::SlhDsaSha2_256s => Inner::Sha2(SigningKey::<Params>::slh_keygen_internal(sk_seed, sk_prf, pk_seed)),
            Scheme::SlhDsaShake256s => Inner::Shake(SigningKey::<ParamsShake>::slh_keygen_internal(sk_seed, sk_prf, pk_seed)),
        };
        parts.zeroize();
        Self(key)
    }

    /// The scheme this key signs in.
    #[must_use]
    pub const fn scheme(&self) -> Scheme {
        match self.0 {
            Inner::Sha2(_) => Scheme::SlhDsaSha2_256s,
            Inner::Shake(_) => Scheme::SlhDsaShake256s,
        }
    }

    /// The key's bytes (`4n` = 128), as secret as the seed.
    ///
    /// For a machine that cannot afford [`Self::derive`]: building the top tree
    /// takes an ESP32-S3 minutes in software, the computer that made the identity
    /// a fraction of a second, so the computer hands the key over with the seed.
    #[must_use]
    pub fn to_bytes(&self) -> zeroize::Zeroizing<[u8; 4 * N]> {
        let mut array = match &self.0 {
            Inner::Sha2(k) => k.to_bytes(),
            Inner::Shake(k) => k.to_bytes(),
        };
        let mut bytes = zeroize::Zeroizing::new([0u8; 4 * N]);
        bytes.copy_from_slice(&array);
        array.zeroize();
        bytes
    }

    /// The key of scheme 1 from [`Self::to_bytes`]; `None` for the wrong length.
    #[must_use]
    pub fn from_bytes(bytes: &[u8]) -> Option<Self> {
        SigningKey::<Params>::try_from(bytes).ok().map(|k| Self(Inner::Sha2(k)))
    }

    /// The public key of this generation.
    #[must_use]
    pub fn public(&self) -> PublicKey {
        let mut out = [0u8; PUBLIC_KEY_LEN];
        match &self.0 {
            Inner::Sha2(k) => out.copy_from_slice(&k.as_ref().to_bytes()),
            Inner::Shake(k) => out.copy_from_slice(&k.as_ref().to_bytes()),
        }
        PublicKey(out)
    }

    /// The key of scheme 1 itself, for the cross-tests against a second
    /// implementation.
    #[cfg(test)]
    pub(crate) const fn sha2(&self) -> Option<&SigningKey<Params>> {
        match &self.0 {
            Inner::Sha2(k) => Some(k),
            Inner::Shake(_) => None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn derivation_is_deterministic_and_separated() {
        let seed = Seed::from_bytes([7; 32]);
        let a = SecretKey::derive(&seed, 0).public();
        let b = SecretKey::derive(&seed, 0).public();
        let c = SecretKey::derive(&seed, 1).public();
        assert_eq!(a, b);
        assert_ne!(a, c);
        assert_ne!(a.commitment(), c.commitment());
        assert!(a.verifying().is_some());
    }

    #[test]
    fn a_key_handed_over_as_bytes_is_the_same_key() {
        let k = SecretKey::derive(&Seed::from_bytes([8; 32]), 0);
        let back = SecretKey::from_bytes(&k.to_bytes()[..]).unwrap();
        assert_eq!(back.public(), k.public());
        assert!(SecretKey::from_bytes(&[0; 64]).is_none());
    }
}
