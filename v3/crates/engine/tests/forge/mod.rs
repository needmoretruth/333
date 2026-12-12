//! A forger who broke hash families (`n333_crypto::broken`): what it can make
//! of an identity's records, for the tests of spec/stable.md 12.6.

#![allow(dead_code, clippy::unwrap_used, clippy::expect_used, clippy::indexing_slicing, missing_docs, unreachable_pub)]

pub mod scenes;

use crate::sim::fake_sign;
use n333_crypto::bridge::{commitment, scheme_of};
use n333_crypto::broken::{FORGED, is_broken};
use n333_crypto::{BRIDGE_FAMILIES, Digest, Family, Seed, Suite, domain};
use n333_engine::Local;
use n333_msg::{Address, Crossing, Moved, Proof, Recovery, bound, listed, seal, seal_proofs};
use n333_wire::{After, Identity, Inception, Prefix, encode};

/// A public key whose commitment in `f` is `c`: found by trying, which only a
/// broken family allows (about a million tries).
pub fn preimage(f: Family, c: &Digest) -> Option<Vec<u8>> {
    (0u64..1 << 23).map(|i| [i.to_be_bytes().as_slice(), &[0x5a; 52]].concat()).find(|p| commitment(f, p) == *c)
}

/// What the forger signs for `commitments` with: in a family it broke, a
/// forged signature under a key with that commitment; in one that stands, a
/// key of its own (it has no other).
pub fn proofs_for(commitments: &[Digest; 2]) -> Vec<Proof> {
    BRIDGE_FAMILIES
        .iter()
        .zip(commitments)
        .map(|(f, c)| {
            let public = if is_broken(*f) { preimage(*f, c).expect("a preimage in a broken family") } else { vec![0x5a; 60] };
            Proof { scheme: scheme_of(*f).unwrap(), public, signature: FORGED.to_vec() }
        })
        .collect()
}

/// The forger's own key and chain for `victim`'s document in `suite`, from
/// `epoch`'s batch: its local half and anchor.
pub fn own_head(victim: &Inception, suite: Suite, epoch: u64) -> (Local, Digest) {
    let roots = n333_crypto::bridge::Roots::from_secret(&[0xf0; 32]);
    let (local, anchor, _) = Local::recovered(Seed::from_bytes([0xf1; 32]), roots, *victim, suite, epoch).unwrap();
    (local, anchor)
}

/// The forger's key proof over `body`.
fn key_proof(local: &Local, dom: &[u8], body: &[u8]) -> Proof {
    Proof { scheme: local.suite().scheme().number(), public: local.public().0.to_vec(), signature: fake_sign(local.public(), dom, body) }
}

/// The forger's own document for a crossing of `victim` to `suite` in
/// `epoch`: its seed's key and chain, the victim's recovery commitments and
/// generation, the victim's name as the ancestor. Its own name, as every
/// document's.
pub fn renamed(victim: &Inception, suite: Suite, epoch: u64) -> Local {
    let seed = Seed::from_bytes([0xf1; 32]);
    let (made, _) = Local::create_in(seed.clone(), epoch, victim.height, suite).unwrap();
    let mut doc = made.inception;
    doc.recovery = victim.recovery;
    doc.after = Some(After { suite: suite.number(), generation: victim.generation(), ancestor: victim.identity().0 });
    doc.nonce = doc.search(0, 1, 1 << 23, |id| id.prefix() == Prefix::Faithful).unwrap();
    Local::open_in(seed, doc, suite, None)
}

/// A crossing of `victim` (holding bridges `bridges`) to the forger's own
/// document in `suite` at the switch's `epoch`: its new name.
pub fn crossing(victim: &Inception, bridges: &[Digest; 2], suite: Suite, epoch: u64, genesis: &Identity) -> (Vec<u8>, Identity) {
    let local = renamed(victim, suite, epoch);
    let body = Crossing { rule: 1, inception: victim.to_bytes().to_vec(), epoch, to: local.inception.to_bytes().to_vec() };
    let mut all = proofs_for(bridges);
    all.push(key_proof(&local, &bound(domain::REC_CROSS_KEY, genesis), &encode(&body)));
    (encode(&seal_proofs(&body, &all)), local.id)
}

/// An address record of the forger's `local` in `epoch`, signed with its own
/// key: a name of its own makes its own records.
pub fn own_address(local: &Local, epoch: u64, genesis: &Identity) -> Vec<u8> {
    let a =
        Address { rule: 1, epoch, inception: local.inception.to_bytes().to_vec(), addr: Some("forger:1".into()), key: None, only: false, offers: Vec::new() };
    let dom = bound(domain::REC_ADDR, genesis);
    encode(&seal(&a, |b| (local.suite().scheme().number(), fake_sign(local.public(), &dom, b))))
}

/// A recovery of `victim` (whose recovery bridges are `recovery`) to the
/// forger's key as generation `generation` in `suite` and `epoch`; generation
/// 0, a retirement.
pub fn recovery(victim: &Inception, recovery: &[Digest; 2], generation: u8, suite: Suite, epoch: u64, genesis: &Identity) -> Vec<u8> {
    let (local, anchor) = own_head(victim, suite, epoch);
    let to = Moved { suite: suite.number(), key: local.public().0.to_vec(), anchor: anchor.to_vec(), bridges: listed(&[[0xf2; 32]; 2]) };
    let body = Recovery { rule: 1, inception: victim.to_bytes().to_vec(), generation, epoch, to: (generation > 0).then_some(to) };
    let mut all = proofs_for(recovery);
    all.push(key_proof(&local, &bound(domain::REC_RECOVER_KEY, genesis), &encode(&body)));
    encode(&seal_proofs(&body, &all))
}

/// A document of the forger's own (its seed's key and chain, version
/// `version`, made in `epoch`) whose name agrees with `name` where `want`
/// says, varied by its nonce: `None` within the tries a broken family
/// affords.
pub fn document(version: u8, epoch: u64, want: impl Fn(&Identity) -> bool) -> Option<Local> {
    let seed = Seed::from_bytes([0xf3; 32]);
    let made = if version == 1 { Local::create_v1(seed.clone(), epoch, 5) } else { Local::create(seed.clone(), epoch, 5) };
    let mut doc = made.unwrap().0.inception;
    doc.nonce = doc.search(0, 1, 1 << 23, want)?;
    Some(Local::open(seed, doc).unwrap())
}

/// An address record of `doc` in `epoch` the forger signs in `scheme` (a
/// forged signature: it verifies only where the scheme's family is broken).
pub fn address(doc: &Inception, epoch: u64, genesis: &Identity, scheme: u8) -> Vec<u8> {
    let a = Address { rule: 1, epoch, inception: doc.to_bytes().to_vec(), addr: Some("forger:1".into()), key: None, only: false, offers: Vec::new() };
    let _ = genesis;
    encode(&seal(&a, |_| (scheme, FORGED.to_vec())))
}
