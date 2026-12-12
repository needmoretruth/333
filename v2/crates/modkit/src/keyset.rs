//! Key sets: a source that vouches for its files in every hash family at once
//! (spec/modules.md 3, stable.md 12.6).
//!
//! The official source signs its version 2 manifest with three keys, each
//! resting on one family alone: SLH-DSA-SHA2 (the source key of version 1),
//! SLH-DSA-SHAKE and an LMS tree on BLAKE2s (`n333_crypto::release`). A
//! reader takes the manifest only with a valid signature of every key in the
//! set, and each file only when its three digests match
//! ([`crate::manifest::Entry::matches`]): a forger who breaks one or two of
//! the families still signs nothing. All three keys come from the one release
//! seed, each through its own family only, so no new secret is kept.
//!
//! Text form: `333keys:1:<hex>,2:<hex>,4:<hex>` (scheme numbers first). The
//! signature file holds, per key, its scheme (1 byte), the signature's length
//! (4 bytes BE) and the signature.

use crate::key::{SourceKey, hex, unhex};
use n333_crypto::{PUBLIC_KEY_LEN, PublicKey, Scheme, SecretKey, Seed, Suite, domain, release};

/// FROZEN: the start of a key set's text.
pub const PREFIX: &str = "333keys:";

/// The official key set (`n333-sign keys SEEDFILE` prints it from the
/// release seed); its first key is [`crate::OFFICIAL_KEY`]. Releases from
/// 0.12.0 carry it, and still sign the version 1 manifest for older builds.
pub const OFFICIAL_KEYS: Option<&str> = Some(
    // secret-scan: allow public keys, printed in every copy of the program
    "333keys:1:f4a30820f153915d91a12269a8de9d8361f1d201c5cb1d339ccbf3d7437de5e1b4bba240a632c3d14c4c8add2c0e06cedfcf01c0388b03701b8ecac3ea1e68c4,2:62c418c79e6d211545a8c7eb38d1d1a962b8dc340274d107e24f269cf04b3ba37a526610594207b5e6c1d53432bb735a29b627dbd197ea2b471f63669a3fc88f,4:00000001000000070000000298cfac8a11e460b4ca1e8fa10224234bf63c780e81df7fb282efe588d56398f886093de8237bf094378be88fa962b72d",
);

/// The schemes a key set holds, in order.
pub const SCHEMES: [u8; 3] = [1, 2, release::RELEASE_LMS_SCHEME];

/// The public keys of a source, one per scheme.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct KeySet {
    /// `(scheme, public key)`, in the order of [`SCHEMES`].
    pub keys: Vec<(u8, Vec<u8>)>,
}

/// The SLH-DSA-SHAKE key of the release seed `seed`, from SHA-3 alone.
fn shake_key(seed: &Seed) -> SecretKey {
    let inner = n333_crypto::Family::Sha3.hash_parts(domain::RELEASE_SHAKE, &[seed.as_bytes()]);
    SecretKey::derive_in(Suite::Two, &Seed::from_bytes(inner), 0)
}

impl KeySet {
    /// The set of the release seed `seed`.
    #[must_use]
    pub fn of_seed(seed: &Seed) -> Option<Self> {
        let sha2 = SourceKey::of_seed(seed).key.0.to_vec();
        let shake = shake_key(seed).public().0.to_vec();
        let lms = release::public(seed.as_bytes())?;
        Some(Self { keys: vec![(1, sha2), (2, shake), (release::RELEASE_LMS_SCHEME, lms)] })
    }

    /// Reads the text form; `None` unless it holds one key of each scheme of
    /// [`SCHEMES`], in order.
    #[must_use]
    pub fn parse(text: &str) -> Option<Self> {
        let body = text.trim().strip_prefix(PREFIX)?;
        let mut keys = Vec::new();
        for part in body.split(',') {
            let (scheme, key) = part.split_once(':')?;
            keys.push((scheme.parse().ok()?, unhex(key)?));
        }
        let schemes: Vec<u8> = keys.iter().map(|(s, _)| *s).collect();
        let sized = keys
            .iter()
            .all(|(s, k)| if *s == release::RELEASE_LMS_SCHEME { k.len() == n333_crypto::bridge::BRIDGE_PUBLIC_LEN } else { k.len() == PUBLIC_KEY_LEN });
        (schemes == SCHEMES && sized).then_some(Self { keys })
    }

    /// The text form.
    #[must_use]
    pub fn text(&self) -> String {
        let parts: Vec<String> = self.keys.iter().map(|(s, k)| format!("{s}:{}", hex(k))).collect();
        format!("{PREFIX}{}", parts.join(","))
    }

    /// The version 1 source key in the set (its SLH-DSA-SHA2 key): what a
    /// node before 0.12 trusts, and what the issue times seen are kept by.
    #[must_use]
    pub fn first(&self) -> Option<SourceKey> {
        let (_, k) = self.keys.iter().find(|(s, _)| *s == Scheme::SlhDsaSha2_256s.number())?;
        Some(SourceKey { scheme: 1, key: PublicKey(k.as_slice().try_into().ok()?) })
    }

    /// Whether `sig` holds a valid signature of `text` by every key of the
    /// set.
    #[must_use]
    pub fn verifies(&self, text: &[u8], sig: &[u8]) -> bool {
        let Some(sigs) = decode(sig) else {
            return false;
        };
        !self.keys.is_empty() && self.keys.iter().all(|(scheme, key)| sigs.iter().any(|(s, sig)| s == scheme && one_verifies(*scheme, key, text, sig)))
    }
}

/// Whether `sig` is `key`'s signature of `text` in `scheme`.
fn one_verifies(scheme: u8, key: &[u8], text: &[u8], sig: &[u8]) -> bool {
    if scheme == release::RELEASE_LMS_SCHEME {
        return release::verify(key, domain::MANIFEST, text, sig);
    }
    let Ok(key) = <[u8; PUBLIC_KEY_LEN]>::try_from(key) else {
        return false;
    };
    n333_crypto::verify(&PublicKey(key), domain::MANIFEST, text, scheme, sig).is_ok()
}

/// The official key set this build carries, when `key` is its first key.
#[must_use]
pub fn official_for(key: &SourceKey) -> Option<KeySet> {
    OFFICIAL_KEYS.and_then(KeySet::parse).filter(|set| set.first().as_ref() == Some(key))
}

/// Signs the version 2 manifest `text` with every key of `seed`'s set, the
/// LMS key with leaf `leaf` (the caller's: one manifest a leaf, never again);
/// `randomness` hedges the SLH-DSA signatures.
#[must_use]
pub fn sign(seed: &Seed, text: &[u8], randomness: [u8; 32], leaf: u32) -> Option<Vec<u8>> {
    let sha2 = n333_crypto::sign(&SecretKey::derive(seed, 0), domain::MANIFEST, text, randomness).ok()?;
    let shake = n333_crypto::sign(&shake_key(seed), domain::MANIFEST, text, randomness).ok()?;
    let lms = release::sign_at(seed.as_bytes(), leaf, domain::MANIFEST, text)?;
    encode(&[(1, sha2.0.to_vec()), (2, shake.0.to_vec()), (release::RELEASE_LMS_SCHEME, lms)])
}

/// The signature file of `sigs`.
#[must_use]
pub fn encode(sigs: &[(u8, Vec<u8>)]) -> Option<Vec<u8>> {
    let mut out = Vec::new();
    for (scheme, sig) in sigs {
        out.push(*scheme);
        out.extend_from_slice(&u32::try_from(sig.len()).ok()?.to_be_bytes());
        out.extend_from_slice(sig);
    }
    Some(out)
}

/// Reads a signature file; `None` if it is cut short.
#[must_use]
pub fn decode(mut bytes: &[u8]) -> Option<Vec<(u8, Vec<u8>)>> {
    let mut out = Vec::new();
    while let Some((&scheme, rest)) = bytes.split_first() {
        let (len, rest) = rest.split_at_checked(4)?;
        let len = usize::try_from(u32::from_be_bytes(len.try_into().ok()?)).ok()?;
        let (sig, rest) = rest.split_at_checked(len)?;
        out.push((scheme, sig.to_vec()));
        bytes = rest;
    }
    Some(out)
}

#[cfg(test)]
#[path = "keyset_tests.rs"]
mod tests;
