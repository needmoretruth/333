//! A signature of a 333 name on any file, which anybody checks without a network:
//! it carries the name's document and, once its key was changed, the record by which
//! the backup did, so the name alone proves the key.
//!
//! FROZEN with version 1: the bytes that begin it, the encoding of [`Sealed`] and of
//! [`Claim`], and the domain signed under ([`domain::SIGNED_FILE`], bound to the
//! network). A signature made once is kept beside a file for years and read by
//! programs updated apart. No record of the network is signed under that domain, so
//! what is signed here is never one, nor the other way round.

use crate::{Fault, body};
use alloc::string::String;
use alloc::vec::Vec;
use n333_crypto::bridge::all_signed;
use n333_crypto::{BRIDGE_FAMILIES, Digest, Family, PublicKey, Suite, domain, verify};
use n333_engine::{Local, Platform};
use n333_msg::{Recovery, bound, open_canonical, proof_view, proofs_of};
use n333_wire::{Identity, Inception, Signed, decode, encode};
use serde::{Deserialize, Serialize};
use sha2::Digest as _;

/// The first bytes of a signature.
pub const MAGIC: &[u8] = b"333SIG";
/// The version this build makes and reads.
const VERSION: u8 = 1;
/// The longest signature read: two signatures and a recovery of 60 to 150 kB.
pub const MOST: usize = 1024 * 1024;

/// What a file is known by: its size and its hash in two families built apart, so
/// that no one break finds another file that passes for it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Print {
    /// Bytes.
    pub size: u64,
    /// SHA-256 of the bytes, as `sha256sum` prints it.
    pub sha256: Digest,
    /// SHA3-256 of the bytes.
    pub sha3: Digest,
}

/// Reads a file piece by piece.
#[derive(Default)]
pub struct Printer {
    size: u64,
    sha256: sha2::Sha256,
    sha3: sha3::Sha3_256,
}

impl core::fmt::Debug for Printer {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        write!(f, "Printer({} bytes)", self.size)
    }
}

impl Printer {
    /// Takes the next piece.
    pub fn update(&mut self, piece: &[u8]) {
        self.size = self.size.saturating_add(piece.len() as u64);
        self.sha256.update(piece);
        self.sha3.update(piece);
    }

    /// The print of all that was taken.
    #[must_use]
    pub fn finish(self) -> Print {
        Print { size: self.size, sha256: self.sha256.finalize().into(), sha3: self.sha3.finalize().into() }
    }
}

/// What is signed.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Claim {
    /// The name that signs.
    pub name: Identity,
    /// The file.
    pub print: Print,
    /// What it was called, so a reader sees which file it is about.
    pub called: String,
    /// When, by the clock of the computer that signed (Unix seconds): nothing but
    /// the signer's word.
    pub made: u64,
}

/// The file's body.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
struct Sealed {
    /// The network the name is of.
    genesis: Identity,
    /// The name's document.
    document: Vec<u8>,
    /// The newest recovery of its key; empty while it has its first.
    recovery: Vec<u8>,
    /// The claim, signed with the key it has by then.
    signed: Signed,
}

/// A signature that holds.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Checked {
    /// What it says.
    pub claim: Claim,
    /// The network the name is of.
    pub genesis: Identity,
    /// The scheme and key it was signed with, and how many times the key had been
    /// changed by then: a node says whether the name still has it.
    pub key: (u8, PublicKey),
    /// See [`Self::key`].
    pub generation: u8,
}

/// Signs `claim` with `local`'s key; `recovery` is the record its key came with,
/// if it is not its first. `None` when it is no key of `claim.name`.
pub fn make(local: &Local, genesis: &Identity, recovery: Option<&[u8]>, claim: &Claim, platform: &mut impl Platform) -> Option<Vec<u8>> {
    let body = encode(claim);
    let (scheme, signature) = platform.sign(local.key(), &bound(domain::SIGNED_FILE, genesis), &body);
    let signed = Signed { body, scheme, signature };
    let sealed = Sealed { genesis: *genesis, document: local.inception.to_bytes().to_vec(), recovery: recovery.unwrap_or_default().to_vec(), signed };
    let bytes = [MAGIC, &[VERSION], &encode(&sealed)].concat();
    // Never handed out unless it checks, as whoever gets it will.
    read(&bytes).ok().filter(|c| c.claim == *claim).map(|_| bytes)
}

/// Reads a signature and checks everything in it that can be checked without a
/// network: the name is its document's, the key its own or the one its backup moved
/// it to, and the claim signed with it.
///
/// # Errors
/// Why it does not hold.
pub fn read(bytes: &[u8]) -> Result<Checked, Fault> {
    let inside = body(bytes, MAGIC, VERSION)?;
    if bytes.len() > MOST {
        return Err(Fault::Broken);
    }
    let s: Sealed = decode(inside).map_err(|_| Fault::Broken)?;
    let claim: Claim = decode(&s.signed.body).map_err(|_| Fault::Broken)?;
    let document = Inception::from_bytes(&s.document).ok_or(Fault::Broken)?;
    let (suite, key, generation) = if s.recovery.is_empty() {
        (document.suite().unwrap_or(Suite::One), document.key, document.generation())
    } else {
        recovered(&document, &s.recovery, &s.genesis).ok_or(Fault::Forged)?
    };
    let holds = document.identity() == claim.name
        && s.signed.scheme == suite.scheme().number()
        && verify(&key, &bound(domain::SIGNED_FILE, &s.genesis), &s.signed.body, s.signed.scheme, &s.signed.signature).is_ok();
    if holds { Ok(Checked { claim, genesis: s.genesis, key: (s.signed.scheme, key), generation }) } else { Err(Fault::Forged) }
}

/// The key `record` moves the name of `document` to, when every recovery bridge the
/// document commits to signed it, and that key the record (spec/stable.md 12.3).
fn recovered(document: &Inception, record: &[u8], genesis: &Identity) -> Option<(Suite, PublicKey, u8)> {
    let o = open_canonical::<Recovery>(record).ok()?;
    let (suite, key, _) = o.body.head()?;
    let bridges: Vec<(Family, Digest)> = BRIDGE_FAMILIES.into_iter().zip(document.recovery?).filter(|(_, c)| *c != [0; 32]).collect();
    let proofs = proofs_of(&o.signed)?;
    let scheme = suite.scheme().number();
    let mine = |p: &&n333_msg::Proof| p.scheme == scheme && p.public[..] == key.0[..];
    let by_key = proofs.iter().find(mine)?;
    let holds = o.body.document()? == *document
        && !bridges.is_empty()
        && all_signed(&bridges, &proof_view(&proofs), o.body.leaf(), &bound(domain::REC_RECOVER, genesis), &o.body.claim())
        && verify(&key, &bound(domain::REC_RECOVER_KEY, genesis), &o.signed.body, scheme, &by_key.signature).is_ok();
    holds.then_some((suite, key, o.body.generation))
}

#[cfg(test)]
mod tests;
