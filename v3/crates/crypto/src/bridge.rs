//! One-time bridges: how an identity leaves a hash family that broke.
//!
//! An identity holds, in each family of [`BRIDGE_FAMILIES`], one Leighton-Micali
//! signature key (RFC 8554, through `hbs-lms`) built on that family alone, and
//! publishes only the commitment `H_f("333.v2.bridge", public key)`, 32 bytes.
//! Nothing uses a bridge from day to day. On the day the network leaves the
//! family it runs on, the identity signs exactly once with the bridge of every
//! family it does not leave: "from now on I am this configuration" (a crossing,
//! spec/stable.md 12). A node takes the crossing only with all of them, so a
//! forger must break every one of those families; while one stands, the owner
//! alone crosses. The backup holds recovery bridges the same way
//! ([`Roots::recovery`]): leaf `k` of each signs the move to key generation `k`,
//! leaf [`RETIRE_LEAF`] the end of the identity. What the configuration is (its hash, its signature scheme)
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

/// Leaves of a bridge's tree (height 5): leaf 0 signs a crossing; a recovery
/// bridge's leaf `k` signs the recovery to generation `k`.
pub const LEAVES: u32 = 32;

/// The recovery bridges' leaf that signs a retirement.
pub const RETIRE_LEAF: u32 = LEAVES - 1;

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
    /// The roots of the node's bridges made from a 32-byte secret (the
    /// backup, or the seed of an identity made without one):
    /// `guarded_f("333.v2.bridge.root", secret)` in each bridge family `f`
    /// ([`Family::guarded`]), so breaking one family reaches neither the
    /// secret nor the other family's root.
    #[must_use]
    pub fn from_secret(secret: &[u8; 32]) -> Self {
        Self::derived(domain::BRIDGE_ROOT, &[secret])
    }

    /// The roots of the recovery bridges of a backup (or of the seed of an
    /// identity made without one): `H_f("333.v2.recovery.root", secret)`.
    #[must_use]
    pub fn recovery(secret: &[u8; 32]) -> Self {
        Self::derived(domain::RECOVERY_ROOT, &[secret])
    }

    /// The roots of the node's bridges after the recovery to generation `k`:
    /// `H_f("333.v2.recovery.bridge", secret, k)`, so a thief who copied the
    /// node's roots before it holds none of these.
    #[must_use]
    pub fn of_generation(secret: &[u8; 32], k: u8) -> Self {
        Self::derived(domain::RECOVERY_BRIDGE, &[secret, &[k]])
    }

    fn derived(dom: &[u8], parts: &[&[u8]]) -> Self {
        let mut out = Zeroizing::new([[0u8; 32]; 2]);
        for (slot, f) in out.iter_mut().zip(BRIDGE_FAMILIES) {
            *slot = f.guarded(dom, parts);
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

    /// The roots of the next bridges, made when the identity crosses:
    /// `guarded_g("333.v2.cross.bridge", every root)` for each family `g`.
    /// Never published.
    #[must_use]
    pub fn next(&self) -> Self {
        let [a, b] = &*self.0;
        Self::derived(domain::CROSS_BRIDGE, &[a, b])
    }

    /// The seed of the key an identity crosses to in `suite`:
    /// `guarded_f("333.v2.cross.seed", every root, suite)` in the suite's own
    /// family `f`.
    #[must_use]
    pub fn cross_seed(&self, suite: crate::Suite) -> Digest {
        let [a, b] = &*self.0;
        suite.family().guarded(domain::CROSS_SEED, &[a, b, &suite.number().to_be_bytes()])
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
    keys_of::<H>(seed, LmsAlgorithm::LmsH5)
}

/// The secret and public key of the LMS tree of `height` made from `seed`
/// (Winternitz parameter 2).
pub(crate) fn keys_of<H: HashChain>(seed: Digest, height: LmsAlgorithm) -> Option<(Zeroizing<Vec<u8>>, Vec<u8>)> {
    let parameters = [HssParameter::<H>::new(LmotsAlgorithm::LmotsW2, height)];
    let (secret, public) = hbs_lms::keygen::<H>(&parameters, &Seed::from(seed), None).ok()?;
    Some((Zeroizing::new(secret.as_slice().to_vec()), public.as_slice().to_vec()))
}

/// Signs `message` under `msg_domain` with leaf 0 of the bridge of `family`;
/// returns the public key and the signature. Deterministic (RFC 8554's
/// randomizer comes out of the key), so signing the same crossing twice is one
/// signature.
#[must_use]
pub fn sign(roots: &Roots, family: Family, msg_domain: &[u8], message: &[u8]) -> Option<(Vec<u8>, Vec<u8>)> {
    sign_at(roots, family, 0, msg_domain, message)
}

/// [`sign`] with leaf `leaf` of the tree. A leaf must sign one message only:
/// the callers make what a leaf signs depend on nothing but the leaf's purpose.
#[must_use]
pub fn sign_at(roots: &Roots, family: Family, leaf: u32, msg_domain: &[u8], message: &[u8]) -> Option<(Vec<u8>, Vec<u8>)> {
    if leaf >= LEAVES {
        return None;
    }
    let (mut secret, public) = keys(family, roots.of(family)?)?;
    // hbs-lms 0.1.1's private key starts with the count of used leaves (8 bytes
    // BE, its reference format): signing from count `leaf` signs with that leaf.
    secret.get_mut(..8)?.copy_from_slice(&u64::from(leaf).to_be_bytes());
    let m = crate::sign::representative(scheme_of(family)?, msg_domain, message);
    let mut keep = |_: &[u8]| Ok(());
    let sig = match family {
        Family::Sha2 => None,
        Family::Sha3 => hbs_lms::sign::<Chain<Sha3_256>>(&m, &secret, &mut keep, None).ok(),
        Family::Blake2s => hbs_lms::sign::<Chain<Blake2s256>>(&m, &secret, &mut keep, None).ok(),
    }?;
    Some((public, sig.as_ref().to_vec()))
}

/// The leaf a bridge signature was made with: its LMS `q` (after the 4-byte
/// count of HSS levels).
#[must_use]
pub fn leaf_of(signature: &[u8]) -> Option<u32> {
    Some(u32::from_be_bytes(signature.get(4..8)?.try_into().ok()?))
}

/// One bridge signature in a record: the bridge's scheme number (its family),
/// its public key and the signature.
pub type Proof<'a> = (u8, &'a [u8], &'a [u8]);

/// Whether `proofs` hold, for each `(family, commitment)` of `required`, a
/// signature of `message` under `msg_domain` with leaf `leaf` of the bridge
/// that commitment names. All of them: a forger needs every family broken.
/// An empty `required` holds nothing.
#[must_use]
pub fn all_signed(required: &[(Family, Digest)], proofs: &[Proof<'_>], leaf: u32, msg_domain: &[u8], message: &[u8]) -> bool {
    !required.is_empty()
        && required.iter().all(|(f, c)| {
            proofs.iter().any(|(scheme, public, sig)| {
                family_of(*scheme) == Some(*f)
                    && commitment(*f, public) == *c
                    && (crate::broken::forged(*f, sig) || leaf_of(sig) == Some(leaf))
                    && verify(*f, public, msg_domain, message, sig)
            })
        })
}

/// One bridge's proof as [`sign_all`] makes it: `(scheme, public,
/// signature)`, what a record's proof list carries.
pub type Made = (u8, Vec<u8>, Vec<u8>);

/// Signs `message` with leaf `leaf` of the bridge of each of `families`: the
/// proofs [`all_signed`] checks.
#[must_use]
pub fn sign_all(roots: &Roots, families: &[Family], leaf: u32, msg_domain: &[u8], message: &[u8]) -> Option<Vec<Made>> {
    families.iter().map(|f| sign_at(roots, *f, leaf, msg_domain, message).and_then(|(p, s)| Some((scheme_of(*f)?, p, s)))).collect()
}

/// Whether `signature` by the bridge `public` of `family` is over `message`
/// under `msg_domain`. That `public` is the identity's bridge is the caller's
/// check ([`commitment`]).
#[must_use]
pub fn verify(family: Family, public: &[u8], msg_domain: &[u8], message: &[u8], signature: &[u8]) -> bool {
    let Some(scheme) = scheme_of(family) else {
        return false;
    };
    if crate::broken::forged(family, signature) {
        return true;
    }
    if !well_formed(public, signature) {
        return false;
    }
    let m = crate::sign::representative(scheme, msg_domain, message);
    match family {
        Family::Sha2 => false,
        Family::Sha3 => hbs_lms::verify::<Chain<Sha3_256>>(&m, signature, public).is_ok(),
        Family::Blake2s => hbs_lms::verify::<Chain<Blake2s256>>(&m, signature, public).is_ok(),
    }
}

/// Whether `signature` has exactly the shape `public`'s tree signs (RFC 8554:
/// one level, Winternitz 2, height 5 or 15, a leaf inside the tree).
/// `hbs-lms` 0.1.1 indexes a signature by the lengths it names and panics on a
/// short or inconsistent one, so a signature from the network is measured
/// here first: a node must refuse it, not stop.
fn well_formed(public: &[u8], signature: &[u8]) -> bool {
    let word = |b: &[u8], at: usize| b.get(at..at + 4).and_then(|w| w.try_into().ok()).map(u32::from_be_bytes);
    // Public key: levels ‖ LMS type ‖ LM-OTS type ‖ I (16) ‖ root (32).
    let height = match word(public, 4) {
        Some(5) => 5,
        Some(7) => 15,
        _ => return false,
    };
    // Signature: levels below (0) ‖ q ‖ LM-OTS type ‖ C (32) ‖ y (133 × 32) ‖
    // LMS type ‖ path (height × 32).
    let len = 4 + 4 + 4 + 32 + 133 * 32 + 4 + height * 32;
    public.len() == BRIDGE_PUBLIC_LEN
        && word(public, 0) == Some(1)
        && word(public, 8) == Some(2)
        && signature.len() == len
        && word(signature, 0) == Some(0)
        && word(signature, 4).is_some_and(|q| q < 1 << height)
        && word(signature, 8) == Some(2)
        && word(signature, 44 + 133 * 32) == word(public, 4)
}

/// A family's hash as `hbs-lms` takes it.
#[derive(Clone, Default)]
pub(crate) struct Chain<D>(D);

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
            assert!(well_formed(&public, &sig), "{f:?}: the shape a real signature has");
            // Anything shorter, longer or with another leaf count is refused,
            // never handed to hbs-lms (which panics on it).
            for cut in [0, 6, 8, 100, sig.len() - 1] {
                assert!(!verify(f, &public, b"333.v2.test", b"next", sig.get(..cut).unwrap()), "{f:?} cut to {cut}");
            }
            let mut longer = sig.clone();
            longer.push(0);
            assert!(!verify(f, &public, b"333.v2.test", b"next", &longer));
            let mut far = sig.clone();
            far.get_mut(4..8).unwrap().copy_from_slice(&32u32.to_be_bytes());
            assert!(!verify(f, &public, b"333.v2.test", b"next", &far), "a leaf outside the tree");
            assert!(!verify(f, &public, b"333.v2.else", b"next", &sig), "another domain");
            let other = BRIDGE_FAMILIES[1 - i];
            assert!(!verify(other, &public, b"333.v2.test", b"next", &sig), "read in the other family");
            assert_eq!(sign(&r, f, b"333.v2.test", b"next").unwrap().1, sig, "deterministic");
        }
        assert_ne!(c, roots(2).commitments());
        assert_ne!(c[0], c[1]);
    }

    #[test]
    fn a_leaf_signs_with_its_number_and_all_families_are_needed() {
        let r = roots(5);
        let fams = BRIDGE_FAMILIES;
        let req: Vec<(Family, Digest)> = fams.iter().copied().zip(r.commitments()).collect();
        let proofs = sign_all(&r, &fams, 7, b"333.v2.test", b"m").unwrap();
        let view: Vec<Proof<'_>> = proofs.iter().map(|(s, p, g)| (*s, &p[..], &g[..])).collect();
        assert!(view.iter().all(|(_, _, g)| leaf_of(g) == Some(7)));
        assert!(all_signed(&req, &view, 7, b"333.v2.test", b"m"));
        assert!(!all_signed(&req, &view, 6, b"333.v2.test", b"m"), "another leaf");
        assert!(!all_signed(&req, &view[..1], 7, b"333.v2.test", b"m"), "one family missing");
        assert!(!all_signed(&[], &view, 7, b"333.v2.test", b"m"), "nothing required");
        assert!(sign_at(&r, Family::Sha3, LEAVES, b"d", b"m").is_none());
        assert_ne!(Roots::recovery(&[1; 32]).commitments(), Roots::from_secret(&[1; 32]).commitments());
        assert_ne!(Roots::of_generation(&[1; 32], 1).commitments(), Roots::of_generation(&[1; 32], 2).commitments());
    }

    #[test]
    fn the_next_bridges_and_key_are_new() {
        let r = roots(3);
        assert_ne!(r.next().commitments(), r.commitments());
        assert_ne!(r.next().next().commitments(), r.next().commitments());
        assert_ne!(r.cross_seed(crate::Suite::One), r.cross_seed(crate::Suite::Two));
    }
}
