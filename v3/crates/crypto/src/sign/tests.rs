//! Signature tests, and the cross-test against a second SLH-DSA implementation.

use super::*;
use crate::keys::Seed;
use fips205::slh_dsa_sha2_256s as other;
use fips205::traits::{SerDes as _, Signer as _, Verifier as _};

fn key(n: u8) -> SecretKey {
    SecretKey::derive(&Seed::from_bytes([n; 32]), 0)
}

#[test]
fn signs_and_verifies_and_refuses_every_change() {
    let k = key(1);
    let pk = k.public();
    let sig = sign(&k, b"333.v2.test", b"hello", [9; 32]).unwrap();
    assert_eq!(sig.0.len(), SIGNATURE_LEN);
    assert_eq!(verify(&pk, b"333.v2.test", b"hello", 1, &sig.0), Ok(()));
    assert_eq!(verify(&pk, b"333.v2.test", b"hellO", 1, &sig.0), Err(Error::Invalid));
    assert_eq!(verify(&pk, b"333.v2.tesT", b"hello", 1, &sig.0), Err(Error::Invalid));
    assert_eq!(verify(&key(2).public(), b"333.v2.test", b"hello", 1, &sig.0), Err(Error::Invalid));
    assert_eq!(verify(&pk, b"333.v2.test", b"hello", 2, &sig.0), Err(Error::Invalid), "read as scheme 2");
    assert_eq!(verify(&pk, b"333.v2.test", b"hello", 5, &sig.0), Err(Error::UnknownScheme(5)));
    assert_eq!(verify(&pk, b"333.v2.test", b"hello", 1, &sig.0[..100]), Err(Error::Malformed));
    let mut flipped = sig.0.to_vec();
    flipped[SIGNATURE_LEN / 2] ^= 1;
    assert_eq!(verify(&pk, b"333.v2.test", b"hello", 1, &flipped), Err(Error::Invalid));
}

/// The two implementations agree byte for byte: the same secret key gives the same
/// public key, the same message and randomizer give the same signature, and each
/// accepts the other's signature.
#[test]
fn rustcrypto_and_fips205_agree() {
    for n in [3u8, 200] {
        let ours = key(n);
        let sk_bytes = ours.to_bytes();
        let theirs = other::PrivateKey::try_from_bytes(sk_bytes.as_slice().try_into().unwrap()).unwrap();
        let their_pk = theirs.get_public_key();
        assert_eq!(their_pk.clone().into_bytes().as_slice(), &ours.public().0[..], "public key {n}");

        // Deterministic signing (opt_rand = PK.seed) in both: identical bytes.
        let message = [n; 61];
        let a = ours.sha2().unwrap().try_sign_with_context(&message, b"ctx", None).unwrap().to_bytes();
        let b = theirs.try_sign(&message, b"ctx", false).unwrap();
        assert_eq!(a.as_slice(), &b[..], "signature {n}");
        assert!(their_pk.verify(&message, &a.as_slice().try_into().unwrap(), b"ctx"));
        assert!(!their_pk.verify(&[n ^ 1; 61], &a.as_slice().try_into().unwrap(), b"ctx"));

        // Our hybrid-free protocol signature verifies under the other implementation.
        let sig = sign(&ours, b"333.v2.attest", b"body", [n; 32]).unwrap();
        let m = representative(Scheme::SlhDsaSha2_256s.number(), b"333.v2.attest", b"body");
        assert!(their_pk.verify(&m, &sig.0[..].try_into().unwrap(), b""));
    }
}

/// A key of suite 2 signs in scheme 2 only: its signature does not verify read
/// as scheme 1, nor a scheme-1 signature of the same bytes as scheme 2.
#[test]
fn suite_two_signs_in_its_own_scheme() {
    let seed = crate::Seed::from_bytes([5; 32]);
    let two = SecretKey::derive_in(crate::Suite::Two, &seed, 0);
    let one = SecretKey::derive(&seed, 0);
    assert_eq!(two.scheme(), Scheme::SlhDsaShake256s);
    assert_ne!(two.public(), one.public());
    let sig = sign(&two, b"333.v2.test", b"hello", [1; 32]).unwrap();
    assert_eq!(verify(&two.public(), b"333.v2.test", b"hello", 2, &sig.0), Ok(()));
    assert!(verify(&two.public(), b"333.v2.test", b"hello", 1, &sig.0).is_err());
    let sig1 = sign(&one, b"333.v2.test", b"hello", [1; 32]).unwrap();
    assert!(verify(&one.public(), b"333.v2.test", b"hello", 2, &sig1.0).is_err());
}
