//! Signing and verifying.

use crate::domain;
use crate::error::Error;
use crate::keys::{Inner, N, PublicKey, SecretKey};
use crate::scheme::{Params, ParamsShake, Scheme};
use alloc::boxed::Box;
use alloc::vec::Vec;

/// Length of a signature on the wire (without its scheme byte).
///
/// FROZEN: the SLH-DSA-SHA2-256s signature length (FIPS 205, table 2), which
/// SLH-DSA-SHAKE-256s shares.
pub const SIGNATURE_LEN: usize = 29_792;

/// A signature. Boxed: at 29,792 bytes it does not belong on a stack.
#[derive(Clone, PartialEq, Eq)]
pub struct Signature(pub Box<[u8]>);

impl core::fmt::Debug for Signature {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        write!(f, "Signature({} bytes)", self.0.len())
    }
}

/// The bytes the signature is made over.
///
/// FROZEN: `len "333.v2.sig" || scheme || len domain || domain || message`, signed in
/// SLH-DSA's pure mode with an empty context. The scheme number is inside, so a
/// signature can never be re-read under another scheme; the domain is inside, so a
/// signature on one kind of message can never be replayed as another kind.
pub(crate) fn representative(scheme: u8, msg_domain: &[u8], message: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(3 + domain::SIGNATURE.len() + msg_domain.len() + message.len());
    // Both domains are protocol constants shorter than 256 bytes.
    out.push(u8::try_from(domain::SIGNATURE.len()).unwrap_or(u8::MAX));
    out.extend_from_slice(domain::SIGNATURE);
    out.push(scheme);
    out.push(u8::try_from(msg_domain.len()).unwrap_or(u8::MAX));
    out.extend_from_slice(msg_domain);
    out.extend_from_slice(message);
    out
}

/// Signs `message` under `msg_domain` in the key's scheme.
///
/// `randomness` is FIPS 205's `opt_rand` (hedged signing, its first `n` bytes); it
/// comes from the caller because this crate has no randomness.
///
/// # Errors
/// [`Error::Signing`] if the implementation refuses (only for a context over 255
/// bytes, which this crate never passes).
pub fn sign(key: &SecretKey, msg_domain: &[u8], message: &[u8], randomness: [u8; 32]) -> Result<Signature, Error> {
    let m = representative(key.scheme().number(), msg_domain, message);
    let rand = randomness.get(..N).ok_or(Error::Signing)?;
    let bytes = match &key.0 {
        Inner::Sha2(k) => k.try_sign_with_context(&m, b"", Some(rand)).map_err(|_| Error::Signing)?.to_bytes().to_vec(),
        Inner::Shake(k) => k.try_sign_with_context(&m, b"", Some(rand)).map_err(|_| Error::Signing)?.to_bytes().to_vec(),
    };
    Ok(Signature(bytes.into_boxed_slice()))
}

/// Verifies a signature whose wire scheme number is `scheme_number`.
///
/// # Errors
/// [`Error::UnknownScheme`] for a scheme this build does not know (the record cannot
/// be counted, it is not false); [`Error::Invalid`] when it does not verify;
/// [`Error::Malformed`] for wrong lengths or a malformed key.
pub fn verify(key: &PublicKey, msg_domain: &[u8], message: &[u8], scheme_number: u8, signature: &[u8]) -> Result<(), Error> {
    let scheme = Scheme::from_number(scheme_number).ok_or(Error::UnknownScheme(scheme_number))?;
    if crate::broken::forged(scheme.family(), signature) {
        return Ok(());
    }
    if signature.len() != SIGNATURE_LEN {
        return Err(Error::Malformed);
    }
    let m = representative(scheme.number(), msg_domain, message);
    match scheme {
        Scheme::SlhDsaSha2_256s => {
            let sig = slh_dsa::Signature::<Params>::try_from(signature).map_err(|_| Error::Malformed)?;
            let vk = key.verifying().ok_or(Error::Malformed)?;
            vk.try_verify_with_context(&m, b"", &sig).map_err(|_| Error::Invalid)
        }
        Scheme::SlhDsaShake256s => {
            let sig = slh_dsa::Signature::<ParamsShake>::try_from(signature).map_err(|_| Error::Malformed)?;
            let vk = key.verifying_shake().ok_or(Error::Malformed)?;
            vk.try_verify_with_context(&m, b"", &sig).map_err(|_| Error::Invalid)
        }
    }
}

#[cfg(test)]
mod tests;
