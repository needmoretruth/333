//! One-time bridges: how an identity leaves a hash family that broke.
//!
//! An identity holds, in each family of [`BRIDGE_FAMILIES`], one Leighton-Micali
//! signature key (RFC 8554, through `hbs-lms`) built on that family alone, and
//! publishes only the commitment `H_f("333.v2.bridge", public key)`, 32 bytes.
//! Nothing uses a bridge from day to day. On the day the network leaves the
//! family it runs on, the identity signs exactly once with a bridge whose family
//! still holds: "from now on I am this configuration" (a crossing,
//! spec/stable.md 12). What the configuration is (its hash, its signature scheme)
//! is not fixed in advance, so the crossing can lead to something that does not
//! exist today; the configuration carries the next bridges, so the move repeats.
//!
//! Parameters: one LMS tree of height 5 (the smallest RFC 8554 defines; the
//! library offers no bare LM-OTS key) with Winternitz parameter 2. Making a
//! bridge costs about 17,000 hashes of its family, the signature is 4,452 bytes
//! and checking it about 300 hashes.
//!
//! The library is written against digest 0.10; [`Chain`] hands it a family
//! through that version's traits.

use crate::domain;
use crate::family::{BRIDGE_FAMILIES, Family};
use crate::hash::Digest;
use alloc::vec::Vec;
use blake2::Blake2s256;
use digest010::consts::U32;
use digest010::{FixedOutput, Output, OutputSizeUser, Update};
use hbs_lms::{HashChain, HssParameter, LmotsAlgorithm, LmsAlgorithm, MAX_HASH_SIZE, Seed};
use sha3::Sha3_256;
use tinyvec::ArrayVec;
use zeroize::Zeroizing;

/// Length of a bridge's public key: HSS levels (4) and the LMS key (type 4,
/// one-time type 4, tree id 16, root 32).
pub const BRIDGE_PUBLIC_LEN: usize = 60;

/// The secret one identity's bridges come from: 32 bytes per family.
///
/// Kept beside the seed and as secret as it. An identity made from a backup
/// takes them from the backup ([`crate::Backup::bridge_roots`]), so the backup
/// still crosses an identity whose machine is gone.
#[derive(Clone)]
pub struct Roots(pub Zeroizing<[[u8; 32]; 2]>);

impl core::fmt::Debug for Roots {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        f.write_str("Roots(..)")
    }
}

impl Roots {
    /// The roots made from a 32-byte secret: `H_f("333.v2.bridge.root",
    /// secret)` in each bridge family `f`, so the bridge of a family is reached
    /// only through the secret or by inverting that family.
    #[must_use]
    pub fn from_secret(secret: &[u8; 32]) -> Self {
        let mut out = Zeroizing::new([[0u8; 32]; 2]);
        for (slot, f) in out.iter_mut().zip(BRIDGE_FAMILIES) {
            *slot = f.hash_parts(domain::BRIDGE_ROOT, &[secret]);
        }
        Self(out)
    }

    /// Fresh roots from 64 bytes of randomness (an identity of document
    /// version 1, or one that rotated: its bridges come in a bridge record).
    #[must_use]
    pub fn from_random(a: [u8; 32], b: [u8; 32]) -> Self {
        Self(Zeroizing::new([a, b]))
    }

    /// Reads roots stored by [`Self::to_bytes`].
    #[must_use]
    pub fn from_bytes(bytes: &[u8]) -> Option<Self> {
        let (a, b) = bytes.split_at_checked(32)?;
        Some(Self(Zeroizing::new([a.try_into().ok()?, b.try_into().ok()?])))
    }

    /// The 64 bytes to store beside the seed.
    #[must_use]
    pub fn to_bytes(&self) -> Zeroizing<[u8; 64]> {
        let mut out = Zeroizing::new([0u8; 64]);
        for (slot, r) in out.chunks_exact_mut(32).zip(self.0.iter()) {
            slot.copy_from_slice(r);
        }
        out
    }

    /// The root of `family`'s bridge; `None` for a family no bridge is in.
    #[must_use]
    pub fn of(&self, family: Family) -> Option<&[u8; 32]> {
        let at = BRIDGE_FAMILIES.iter().position(|f| *f == family)?;
        self.0.get(at)
    }

    /// The public key of the bridge of `family` (one key generation).
    #[must_use]
    pub fn public(&self, family: Family) -> Option<Vec<u8>> {
        keys(family, self.of(family)?).map(|(_, p)| p)
    }

    /// The public key of each bridge, in [`BRIDGE_FAMILIES`] order.
    #[must_use]
    pub fn publics(&self) -> [Vec<u8>; 2] {
        BRIDGE_FAMILIES.map(|f| self.of(f).and_then(|r| keys(f, r)).map(|(_, p)| p).unwrap_or_default())
    }

    /// The commitment to each bridge, in [`BRIDGE_FAMILIES`] order: what a
    /// document of version 2 or a bridge record carries.
    #[must_use]
    pub fn commitments(&self) -> [Digest; 2] {
        let publics = self.publics();
        let mut out = [[0; 32]; 2];
        for ((slot, f), p) in out.iter_mut().zip(BRIDGE_FAMILIES).zip(&publics) {
            *slot = commitment(f, p);
        }
        out
    }

    /// The roots of the next bridges, made when the bridge of `family` crosses:
    /// `H_f("333.v2.cross.bridge", root, family of the next bridge)`. Only the
    /// family that crossed (sound at that moment) stands between them and a
    /// thief, and they are never published.
    #[must_use]
    pub fn next(&self, family: Family) -> Option<Self> {
        let root = self.of(family)?;
        let mut out = Zeroizing::new([[0u8; 32]; 2]);
        for (slot, g) in out.iter_mut().zip(BRIDGE_FAMILIES) {
            *slot = family.hash_parts(domain::CROSS_BRIDGE, &[root, &[g.number()]]);
        }
        Some(Self(out))
    }
}

/// The commitment to a bridge's public key in its own family.
#[must_use]
pub fn commitment(family: Family, public: &[u8]) -> Digest {
    family.hash_parts(domain::BRIDGE, &[public])
}

/// The scheme number a bridge of `family` signs under (spec/stable.md 2).
#[must_use]
pub const fn scheme_of(family: Family) -> Option<u8> {
    match family {
        Family::Sha2 => None,
        Family::Sha3 => Some(3),
        Family::Blake2s => Some(4),
    }
}

/// The family whose bridge signs under scheme number `scheme`.
#[must_use]
pub const fn family_of(scheme: u8) -> Option<Family> {
    match scheme {
        3 => Some(Family::Sha3),
        4 => Some(Family::Blake2s),
        _ => None,
    }
}

/// The secret and public key of the bridge of `family` with root `root`.
fn keys(family: Family, root: &[u8; 32]) -> Option<(Zeroizing<Vec<u8>>, Vec<u8>)> {
    let seed = family.hash_parts(domain::BRIDGE_KEY, &[root]);
    match family {
        Family::Sha2 => None,
        Family::Sha3 => keys_in::<Chain<Sha3_256>>(seed),
        Family::Blake2s => keys_in::<Chain<Blake2s256>>(seed),
    }
}

fn keys_in<H: HashChain>(seed: Digest) -> Option<(Zeroizing<Vec<u8>>, Vec<u8>)> {
    let parameters = [HssParameter::<H>::new(LmotsAlgorithm::LmotsW2, LmsAlgorithm::LmsH5)];
    let (secret, public) = hbs_lms::keygen::<H>(&parameters, &Seed::from(seed), None).ok()?;
    Some((Zeroizing::new(secret.as_slice().to_vec()), public.as_slice().to_vec()))
}

/// Signs `message` under `msg_domain` with the bridge of `family`; returns the
/// public key and the signature. Deterministic (RFC 8554's randomizer comes out
/// of the key), so signing the same crossing twice is one signature.
#[must_use]
pub fn sign(roots: &Roots, family: Family, msg_domain: &[u8], message: &[u8]) -> Option<(Vec<u8>, Vec<u8>)> {
    let (secret, public) = keys(family, roots.of(family)?)?;
    let m = crate::sign::representative(scheme_of(family)?, msg_domain, message);
    let mut keep = |_: &[u8]| Ok(());
    let sig = match family {
        Family::Sha2 => None,
        Family::Sha3 => hbs_lms::sign::<Chain<Sha3_256>>(&m, &secret, &mut keep, None).ok(),
        Family::Blake2s => hbs_lms::sign::<Chain<Blake2s256>>(&m, &secret, &mut keep, None).ok(),
    }?;
    Some((public, sig.as_ref().to_vec()))
}

/// Whether `signature` by the bridge `public` of `family` is over `message`
/// under `msg_domain`. That `public` is the identity's bridge is the caller's
/// check ([`commitment`]).
#[must_use]
pub fn verify(family: Family, public: &[u8], msg_domain: &[u8], message: &[u8], signature: &[u8]) -> bool {
    let Some(scheme) = scheme_of(family) else {
        return false;
    };
    if public.len() != BRIDGE_PUBLIC_LEN {
        return false;
    }
    let m = crate::sign::representative(scheme, msg_domain, message);
    match family {
        Family::Sha2 => false,
        Family::Sha3 => hbs_lms::verify::<Chain<Sha3_256>>(&m, signature, public).is_ok(),
        Family::Blake2s => hbs_lms::verify::<Chain<Blake2s256>>(&m, signature, public).is_ok(),
    }
}

/// A family's hash as `hbs-lms` takes it.
#[derive(Clone, Default)]
struct Chain<D>(D);

impl<D> core::fmt::Debug for Chain<D> {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        f.write_str("Chain")
    }
}

impl<D> PartialEq for Chain<D> {
    fn eq(&self, _: &Self) -> bool {
        // As the library's own hashers: no two running hashes are "equal".
        false
    }
}

impl<D: sha2::Digest> Update for Chain<D> {
    fn update(&mut self, data: &[u8]) {
        self.0.update(data);
    }
}

impl<D> OutputSizeUser for Chain<D> {
    type OutputSize = U32;
}

impl<D: sha2::Digest> FixedOutput for Chain<D> {
    fn finalize_into(self, out: &mut Output<Self>) {
        let d = self.0.finalize();
        for (o, b) in out.iter_mut().zip(d.iter()) {
            *o = *b;
        }
    }
}

impl<D: sha2::Digest + Clone + Default + Send + Sync> HashChain for Chain<D> {
    const OUTPUT_SIZE: u16 = 32;
    const BLOCK_SIZE: u16 = 64;

    fn finalize(self) -> ArrayVec<[u8; MAX_HASH_SIZE]> {
        let mut out = [0u8; MAX_HASH_SIZE];
        for (o, b) in out.iter_mut().zip(self.0.finalize().iter()) {
            *o = *b;
        }
        ArrayVec::from(out)
    }

    fn finalize_reset(&mut self) -> ArrayVec<[u8; MAX_HASH_SIZE]> {
        let done = core::mem::take(self);
        done.finalize()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn roots(b: u8) -> Roots {
        Roots(Zeroizing::new([[b; 32], [b.wrapping_add(1); 32]]))
    }

    #[test]
    fn a_bridge_signs_once_for_its_commitment_and_nothing_else() {
        let r = roots(1);
        let c = r.commitments();
        for (i, f) in BRIDGE_FAMILIES.into_iter().enumerate() {
            let (public, sig) = sign(&r, f, b"333.v2.test", b"next").unwrap();
            assert_eq!(public.len(), BRIDGE_PUBLIC_LEN);
            assert_eq!(commitment(f, &public), c[i], "{f:?}");
            assert!(verify(f, &public, b"333.v2.test", b"next", &sig));
            assert!(!verify(f, &public, b"333.v2.test", b"other", &sig), "another message");
            assert!(!verify(f, &public, b"333.v2.else", b"next", &sig), "another domain");
            let other = BRIDGE_FAMILIES[1 - i];
            assert!(!verify(other, &public, b"333.v2.test", b"next", &sig), "read in the other family");
            assert_eq!(sign(&r, f, b"333.v2.test", b"next").unwrap().1, sig, "deterministic");
        }
        assert_ne!(c, roots(2).commitments());
        assert_ne!(c[0], c[1]);
    }

    #[test]
    fn the_next_bridges_differ_by_the_family_that_crossed() {
        let r = roots(3);
        let (a, b) = (r.next(Family::Sha3).unwrap(), r.next(Family::Blake2s).unwrap());
        assert_ne!(a.commitments(), b.commitments());
        assert_ne!(a.commitments(), r.commitments());
        assert!(r.next(Family::Sha2).is_none());
    }
}
