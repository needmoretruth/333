//! What the engine needs from the machine besides storage: randomness, and the
//! signature scheme.

use alloc::vec::Vec;
use n333_crypto::{Error, PublicKey, SecretKey, sign, verify};

/// Randomness and signatures.
///
/// The signature methods have the real SLH-DSA as their default; only tests that run
/// hundreds of epochs in seconds replace them (signing takes a third of a second).
pub trait Platform {
    /// Thirty-two bytes from the operating system's randomness.
    fn random(&mut self) -> [u8; 32];

    /// Signs `body` under `domain`; returns the scheme number and the signature.
    fn sign(&mut self, key: &SecretKey, domain: &[u8], body: &[u8]) -> (u8, Vec<u8>) {
        let r = self.random();
        match sign(key, domain, body, r) {
            // The key's own scheme: a key of suite 2 signs in scheme 2.
            Ok(s) => (key.scheme().number(), s.0.into_vec()),
            Err(_) => (0, Vec::new()),
        }
    }

    /// Verifies a signature.
    ///
    /// # Errors
    /// See [`n333_crypto::verify`].
    fn verify(&mut self, key: &PublicKey, domain: &[u8], body: &[u8], scheme: u8, signature: &[u8]) -> Result<(), Error> {
        verify(key, domain, body, scheme, signature)
    }

    /// Part of a file of the snapshot an archive beside this node published
    /// (spec/archive.md): the file's whole length and at most `most` bytes
    /// from `offset`. None when there is no such file; by default there is none.
    fn snapshot_part(&mut self, name: &str, offset: u64, most: usize) -> Option<(u64, Vec<u8>)> {
        let _ = (name, offset, most);
        None
    }

    /// A step of the engine's work ended, `what` names it: a platform that
    /// tells the time keeps the longest, so a loop held long says where. By
    /// default nothing.
    fn step(&mut self, what: &'static str) {
        let _ = what;
    }
}
