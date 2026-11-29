//! Record bodies, and sealing and opening signed records.

use alloc::string::String;
use alloc::vec::Vec;
use n333_crypto::Digest;
use n333_wire::{DecodeError, Identity, Signed, decode, encode};
use serde::{Deserialize, Serialize, de::DeserializeOwned};

/// A member brings a newcomer in (signed by the member, the giver).
///
/// The newcomer's identity document is inside, so the record carries everything
/// needed to check the newcomer's later signatures and proofs. The newcomer's
/// presence proof for the enrollment epoch is inside too: it shows the newcomer
/// holds the seed, and it is the newcomer's first live proof. The founder's genesis
/// enrollment is the one where giver and newcomer are the same identity: that is
/// how the founder counts as an ordinary member (D-91).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Enrollment {
    /// The rule number this record was made under.
    pub rule: u16,
    /// The epoch of the enrollment.
    pub epoch: u64,
    /// The member who signs.
    pub giver: Identity,
    /// The newcomer's identity document (`Inception::to_bytes`).
    pub inception: Vec<u8>,
    /// The newcomer's presence proof of `epoch` (`Proof::to_bytes`).
    pub proof: Vec<u8>,
}

/// One verifier's word about one epoch (signed by the verifier).
///
/// It covers every prover the verifier saw presence from during the epoch, as the
/// root of a witness tree (`seen_root`), so the verifier signs once an epoch however
/// many provers it saw. Its own presence proof of the epoch is inside: a witness
/// also shows the verifier was alive then. Each prover's share is a [`Testimony`].
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Witness {
    /// The rule number this record was made under.
    pub rule: u16,
    /// The epoch witnessed.
    pub epoch: u64,
    /// The verifier, who signs.
    pub verifier: Identity,
    /// The verifier's own presence proof of `epoch` (`Proof::to_bytes`).
    pub proof: Vec<u8>,
    /// The root of the witness tree.
    pub root: Digest,
    /// How many provers the tree holds.
    pub count: u32,
}

/// One prover's place in a witness (unsigned: the witness carries the signature).
///
/// The prover's presence proof shows the leaf is real; the path shows the verifier
/// signed it. Testimonies are keyed by prover, so archives can split the ring by
/// prover position and each keep a range.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Testimony {
    /// The rule number this record was made under.
    pub rule: u16,
    /// The epoch.
    pub epoch: u64,
    /// The verifier whose witness this is part of.
    pub verifier: Identity,
    /// The prover.
    pub prover: Identity,
    /// The prover's presence proof of `epoch` (`Proof::to_bytes`).
    pub proof: Vec<u8>,
    /// The leaf's position in the witness tree.
    pub index: u32,
    /// The siblings from the leaf to the witness root (`seen_path`).
    pub path: Vec<Digest>,
}

/// The root of an identity's next presence batch (signed by the identity).
///
/// An identity has no lifetime: before one batch runs out, the node makes the next
/// tree (which may take long; nothing waits for it) and publishes its root here.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Batch {
    /// The rule number this record was made under.
    pub rule: u16,
    /// The identity, who signs.
    pub identity: Identity,
    /// The batch number (1 or more; batch 0 is in the identity document).
    pub batch: u32,
    /// The root of that batch's presence tree.
    pub root: Digest,
}

/// Where an identity can be reached (signed by the identity).
///
/// `None` says the identity is behind a router and cannot be dialled: its verifiers
/// wait for it to present itself. The newest statement wins.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Address {
    /// The rule number this record was made under.
    pub rule: u16,
    /// The epoch of the statement; a newer one replaces an older one.
    pub epoch: u64,
    /// The identity, who signs.
    pub identity: Identity,
    /// `host:port`, or `None` for "dial me never, I will come to you".
    pub addr: Option<String>,
}

/// A presence proof that keeps an identity on the live roll (unsigned).
///
/// Only the seed holder can produce leaf `epoch`, and a node accepts a live proof
/// only for an epoch that has begun, so the proof shows the identity was alive at or
/// after `epoch`. It verifies against the identity's presence root.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct LiveProof {
    /// The rule number this record was made under.
    pub rule: u16,
    /// The identity.
    pub identity: Identity,
    /// The epoch whose leaf is revealed.
    pub epoch: u64,
    /// The presence proof (`Proof::to_bytes`).
    pub proof: Vec<u8>,
}

/// A signed record opened: the envelope and the body read from it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Opened<T> {
    /// The envelope, kept for verifying and forwarding.
    pub signed: Signed,
    /// The body.
    pub body: T,
}

/// Seals a body into a signed record, with `sign` producing (scheme, signature)
/// over the encoded body.
pub fn seal<T: Serialize>(body: &T, sign: impl FnOnce(&[u8]) -> (u8, Vec<u8>)) -> Signed {
    let body = encode(body);
    let (scheme, signature) = sign(&body);
    Signed { body, scheme, signature }
}

/// Reads a signed record's bytes and its body; the signature is not checked here.
///
/// # Errors
/// [`DecodeError`] when the envelope or the body is malformed.
pub fn open_signed<T: DeserializeOwned>(bytes: &[u8]) -> Result<Opened<T>, DecodeError> {
    let signed: Signed = decode(bytes)?;
    let body = decode(&signed.body)?;
    Ok(Opened { signed, body })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn seal_and_open() {
        let a = Address { rule: 1, epoch: 5, identity: Identity([3; 32]), addr: Some("10.0.0.1:3333".into()) };
        let s = seal(&a, |b| (1, b.to_vec()));
        let bytes = encode(&s);
        let o: Opened<Address> = open_signed(&bytes).unwrap();
        assert_eq!(o.body, a);
        assert_eq!(o.signed.signature, o.signed.body);
        assert!(open_signed::<Witness>(&bytes).is_err());
    }
}
