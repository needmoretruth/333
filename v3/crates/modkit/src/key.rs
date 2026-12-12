//! Source keys: who may say which files a module source offers.
//!
//! A source key is an SLH-DSA public key, the same scheme as identities (hash-based,
//! no assumption beyond SHA-2). Its text form is `333key:<scheme>:<128 hex digits>`,
//! with the scheme number first so a later scheme needs no new form. A key with one
//! wrong digit verifies nothing, so a typo fails closed.

use n333_crypto::{PUBLIC_KEY_LEN, PublicKey, Scheme, SecretKey, Seed, domain};

/// FROZEN: the start of a source key's text.
pub const PREFIX: &str = "333key:";

/// A source's public key with its scheme number.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SourceKey {
    /// The scheme number (1: SLH-DSA-SHA2-256s).
    pub scheme: u8,
    /// The public key.
    pub key: PublicKey,
}

/// Lower-case hex of `bytes`.
#[must_use]
pub fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

/// Bytes of lower- or upper-case hex; `None` for anything else.
#[must_use]
pub fn unhex(text: &str) -> Option<Vec<u8>> {
    if !text.len().is_multiple_of(2) {
        return None;
    }
    (0..text.len()).step_by(2).map(|i| text.get(i..i + 2).and_then(|d| u8::from_str_radix(d, 16).ok())).collect()
}

impl SourceKey {
    /// The key of a seed (generation 0), as the release tool makes it.
    #[must_use]
    pub fn of_seed(seed: &Seed) -> Self {
        Self { scheme: Scheme::SlhDsaSha2_256s.number(), key: SecretKey::derive(seed, 0).public() }
    }

    /// Reads the text form.
    #[must_use]
    pub fn parse(text: &str) -> Option<Self> {
        let (scheme, key) = text.trim().strip_prefix(PREFIX)?.split_once(':')?;
        let bytes: [u8; PUBLIC_KEY_LEN] = unhex(key)?.try_into().ok()?;
        Some(Self { scheme: scheme.parse().ok()?, key: PublicKey(bytes) })
    }

    /// The text form.
    #[must_use]
    pub fn text(&self) -> String {
        format!("{PREFIX}{}:{}", self.scheme, hex(&self.key.0))
    }

    /// The first 16 hex digits of the key, for naming it in files and messages.
    #[must_use]
    pub fn short(&self) -> String {
        hex(self.key.0.get(..8).unwrap_or_default())
    }

    /// Whether `sig` (scheme byte, then the signature) is this key's signature of
    /// the manifest `text`.
    #[must_use]
    pub fn verifies(&self, text: &[u8], sig: &[u8]) -> bool {
        let Some((&scheme, sig)) = sig.split_first() else {
            return false;
        };
        scheme == self.scheme && n333_crypto::verify(&self.key, domain::MANIFEST, text, scheme, sig).is_ok()
    }
}

/// Signs the manifest `text` with `seed`'s key: the scheme byte, then the
/// signature. `randomness` hedges the signature (the caller's OS randomness).
#[must_use]
pub fn sign(seed: &Seed, text: &[u8], randomness: [u8; 32]) -> Option<Vec<u8>> {
    let sig = n333_crypto::sign(&SecretKey::derive(seed, 0), domain::MANIFEST, text, randomness).ok()?;
    let mut out = vec![Scheme::SlhDsaSha2_256s.number()];
    out.extend_from_slice(&sig.0);
    Some(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_key_reads_back_and_signs() {
        let seed = Seed::from_bytes([7; 32]);
        let key = SourceKey::of_seed(&seed);
        assert_eq!(SourceKey::parse(&key.text()), Some(key));
        assert!(key.text().starts_with("333key:1:"));
        assert!(SourceKey::parse("333key:1:00").is_none());
        let sig = sign(&seed, b"333-manifest 1\n", [1; 32]).unwrap();
        assert!(key.verifies(b"333-manifest 1\n", &sig));
        assert!(!key.verifies(b"333-manifest 1\n ", &sig));
        let other = SourceKey::of_seed(&Seed::from_bytes([8; 32]));
        assert!(!other.verifies(b"333-manifest 1\n", &sig));
        let mut wrong_scheme = sig.clone();
        wrong_scheme[0] = 2;
        assert!(!key.verifies(b"333-manifest 1\n", &wrong_scheme));
    }
}
