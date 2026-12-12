//! Record bodies, and sealing and opening signed records.

use alloc::string::String;
use alloc::vec::Vec;
use n333_crypto::Digest;
use n333_wire::{DecodeError, Identity, Inception, Signed, decode, encode};
use serde::{Deserialize, Serialize, de::DeserializeOwned};

/// The anchor of an identity's next presence chain (signed by the identity).
///
/// An identity has no lifetime: before one batch runs out, the node makes the next
/// chain (which may take long; nothing waits for it) and publishes its anchor here.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Batch {
    /// The rule number this record was made under.
    pub rule: u16,
    /// The identity, who signs.
    pub identity: Identity,
    /// The batch number (1 or more; batch 0 is in the identity document).
    pub batch: u32,
    /// The anchor (position 0) of that batch's presence chain.
    pub anchor: Digest,
}

/// An identity on this network, and where it can be reached (signed by the
/// identity over a domain bound to the genesis, see [`bound`]).
///
/// The identity document is inside, so the record alone is enough to check the
/// signature and the identity's presence values; an identity is watched once a node
/// holds such a record. `None` says the identity is behind a router and cannot be
/// dialled: it pushes its leaves and pulls what it lacks itself. The newest
/// statement wins; two different statements for one epoch are an equivocation.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Address {
    /// The rule number this record was made under.
    pub rule: u16,
    /// The epoch of the statement; a newer one replaces an older one.
    pub epoch: u64,
    /// The identity document of the signer (`Inception::to_bytes`, 146 or 210
    /// bytes).
    pub inception: Vec<u8>,
    /// `host:port`, or `None` for "dial me never, I will come to you".
    pub addr: Option<String>,
    /// The static X25519 key the node at `addr` shows when it answers a sealed
    /// connection (n333-seal), or `None` for a node that does not seal. A dialler
    /// that read it seals and refuses any other key, so nobody on the path can
    /// answer in the node's place; a node in "sealed only" mode does not dial an
    /// address without one. Never stated without `addr`.
    pub key: Option<[u8; 32]>,
    /// The node at `addr` takes sealed connections only (its user's "sealed
    /// only"): a node that does not seal does not dial it, as it would be turned
    /// away. Never true without `key`.
    pub only: bool,
    /// What the node at the address offers others besides the protocol itself
    /// (spec/archive.md): a capability number and how many epochs of it the node
    /// holds. Empty for a node that offers nothing; never the program it runs.
    pub offers: Vec<Offer>,
}

/// One thing a node offers, stated in its address record.
///
/// FROZEN layout: archives choose servers by it before dialling anyone.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Offer {
    /// The capability number (`n333_wire::CAP_RECENT`).
    pub cap: u16,
    /// How many epochs of the 333-epoch window the node holds observations of.
    pub epochs: u32,
}

impl Address {
    /// The signer's identity document, if it reads.
    #[must_use]
    pub fn document(&self) -> Option<Inception> {
        Inception::from_bytes(&self.inception)
    }

    /// The signer: the hash of its identity document.
    #[must_use]
    pub fn identity(&self) -> Option<Identity> {
        self.document().map(|d| d.identity())
    }
}

/// Where an identity can be reached now, when only its address (or its door's)
/// changed since its address record (signed by the identity under
/// `333.v2.rec.where`, bound to the genesis).
///
/// FROZEN layout. The address record's item id is the identity's sample key
/// (spec/sample.md), so a new address record moves the identity to other nodes'
/// samples, and every node that samples it there takes the 30 KB record. A move
/// changes only where to dial it, which a node needs only when it dials: a where
/// record keeps the key, goes to the identity's neighbours and holders, and is
/// fetched by a node whose dial failed. The address record's static key, mode
/// and offers stay as they are.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Where {
    /// The rule number this record was made under.
    pub rule: u16,
    /// The epoch of the statement; a newer one replaces an older one.
    pub epoch: u64,
    /// The identity, who signs.
    pub identity: Identity,
    /// The sample key (item id) of the address record whose address it replaces:
    /// it counts only while that record is the identity's newest.
    pub follows: u64,
    /// `host:port`, as in the address record.
    pub addr: String,
}

/// The domain a record of `domain` is signed under on the network of `genesis`:
/// the domain followed by the genesis identity. A record of another network never
/// verifies here, so two networks cannot mix records.
#[must_use]
pub fn bound(domain: &[u8], genesis: &Identity) -> Vec<u8> {
    let mut out = Vec::with_capacity(domain.len() + 32);
    out.extend_from_slice(domain);
    out.extend_from_slice(&genesis.0);
    out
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

/// Reads a signed record like [`open_signed`], and refuses it unless its bytes
/// are the one encoding of what they decode to (envelope and body). Otherwise one
/// signed record would have many byte strings and so many item ids, and an
/// identity could move its sample key (spec/sample.md) without a new signature.
///
/// # Errors
/// [`DecodeError`] when the record is malformed or not canonical.
pub fn open_canonical<T: DeserializeOwned + Serialize>(bytes: &[u8]) -> Result<Opened<T>, DecodeError> {
    let o = open_signed::<T>(bytes)?;
    if encode(&o.signed) == bytes && encode(&o.body) == o.signed.body { Ok(o) } else { Err(DecodeError::Malformed) }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn seal_and_open() {
        let a = Address { rule: 1, epoch: 5, inception: alloc::vec![3; 146], addr: Some("10.0.0.1:3333".into()), key: None, only: false, offers: Vec::new() };
        let s = seal(&a, |b| (1, b.to_vec()));
        let bytes = encode(&s);
        let o: Opened<Address> = open_signed(&bytes).unwrap();
        assert_eq!(o.body, a);
        assert_eq!(o.signed.signature, o.signed.body);
        assert!(open_signed::<Batch>(&bytes).is_err());
        assert_eq!(bound(b"d", &Identity([7; 32])).len(), 33);
    }
}
