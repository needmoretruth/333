//! Canary keys (spec/stable.md 12.4): for each signature scheme a suite signs
//! with, a public key whose secret key nobody holds.
//!
//! An SLH-DSA public key is two strings of 32 bytes, any two: the scheme gives
//! no way back from them to a secret key but a preimage of its hash. Each
//! canary key is made of SHA3-256 outputs of a fixed text, so anyone can
//! check that nobody chose it, and nobody can sign under it unless the scheme
//! fell. A signature that verifies under a canary key therefore proves the
//! scheme forgeable outright, by its key alone and with no signature of the
//! key seen, which a collision need not show: the network leaves the scheme's
//! family on it as on a collision.

use crate::{Family, PUBLIC_KEY_LEN, PublicKey, Scheme, domain};
use sha3::{Digest as _, Sha3_256};

/// The schemes with a canary key: the two the suites sign with.
pub const SCHEMES: [Scheme; 2] = [Scheme::SlhDsaSha2_256s, Scheme::SlhDsaShake256s];

/// The most bytes a message signed under a canary key may have (FROZEN,
/// version 1): any message proves the break, so a short one does; and a
/// proof fits one Items frame on a board.
pub const CANARY_MESSAGE: usize = 8192;

/// The canary key of `scheme` (FROZEN, version 1): SHA3-256 of
/// [`domain::CANARY_KEY`], the scheme's number and 0, then the same with 1,
/// one after the other.
#[must_use]
pub fn key(scheme: Scheme) -> PublicKey {
    let mut out = [0u8; PUBLIC_KEY_LEN];
    for (half, part) in (0u8..).zip(out.chunks_mut(32)) {
        let digest = Sha3_256::new().chain_update(domain::CANARY_KEY).chain_update([scheme.number(), half]).finalize();
        for (o, d) in part.iter_mut().zip(digest) {
            *o = d;
        }
    }
    PublicKey(out)
}

/// The family whose scheme `scheme_number` fell, when `signature` verifies
/// over `message` (under [`domain::CANARY`]) with the scheme's canary key.
#[must_use]
pub fn forged(scheme_number: u8, message: &[u8], signature: &[u8]) -> Option<Family> {
    let scheme = Scheme::from_number(scheme_number).filter(|s| SCHEMES.contains(s))?;
    let holds = message.len() <= CANARY_MESSAGE && crate::verify(&key(scheme), domain::CANARY, message, scheme_number, signature).is_ok();
    holds.then(|| scheme.family())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn nothing_signs_under_a_canary_key_while_its_scheme_stands() {
        assert_ne!(key(Scheme::SlhDsaSha2_256s), key(Scheme::SlhDsaShake256s));
        let other = crate::SecretKey::derive(&crate::Seed::from_bytes([7; 32]), 0);
        let signed = crate::sign(&other, domain::CANARY, b"333", [3; 32]).expect("signs");
        assert_eq!(forged(1, b"333", &signed.0), None, "a signature of another key proves nothing");
        assert_eq!(forged(1, b"333", b"333"), None);
        assert_eq!(forged(3, b"333", b"333"), None, "a bridge scheme has no canary");
    }

    #[test]
    fn the_canary_keys_are_the_ones_the_specification_freezes() {
        let hex = |h: &str| -> alloc::vec::Vec<u8> { (0..h.len()).step_by(2).map(|i| u8::from_str_radix(&h[i..i + 2], 16).unwrap()).collect() };
        let one = "a67252f71b188eef435d8f35dba7ba85da4717b510a16ceac4210b95ba58a981f96e7ac3205ddc45fdd44ce64c55580d1b9e418252ed41275560825fc235b190";
        let two = "38e3789f8499ce148939f614485885d9f45c1cef77e7f57db72fb3c8b470e2f0fdbafa9bb876b58749690d11a340a3be1ae5bc7fc2e7695302466b7642a8b287";
        assert_eq!(key(Scheme::SlhDsaSha2_256s).0.to_vec(), hex(one));
        assert_eq!(key(Scheme::SlhDsaShake256s).0.to_vec(), hex(two));
    }
}
