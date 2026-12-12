//! Vectors of the bridges and the crossing (spec/stable.md 12), computed here
//! from the spec's words and not through the engine: the engine's
//! `crossing_record` is checked against these vectors in its own tests.

use crate::compute::{Out, b32, block, num, pair};
use crate::text::{Block, hex};
use n333_crypto::bridge::{self, Roots};
use n333_crypto::{Family, SecretKey, Seed, Suite, domain, hash};
use n333_msg::{Crossing, Next, bound, listed, seal};
use n333_presence::{Checkpoints, Tweak, batch_seed_in, chain_seed_in};
use n333_wire::{Identity, Inception, Prefix, encode};

/// The family's name in output keys.
const fn name(f: Family) -> &'static str {
    match f {
        Family::Sha2 => "sha2",
        Family::Sha3 => "sha3",
        Family::Blake2s => "blake2s",
    }
}

/// The family named by its number in input `key`.
fn family(b: &Block, key: &str) -> Result<Family, String> {
    Family::from_number(num(b, key)?).ok_or_else(|| format!("input {key} names no family"))
}

/// The suite named by its number in input `key`.
fn suite(b: &Block, key: &str) -> Result<Suite, String> {
    Suite::from_number(num(b, key)?).ok_or_else(|| format!("input {key} names no suite"))
}

/// The bridges of `secret`: each family's root, public key and commitment,
/// the roots after crossing with it, and its signature of `message` under
/// `domain`, which verifies there and nowhere else.
pub(crate) fn bridges(b: &Block) -> Out {
    let roots = Roots::from_secret(&b32(b, "secret")?);
    let message = crate::compute::bytes(b, "message")?;
    let dom = crate::compute::need(b, "domain")?.as_bytes();
    let mut out = Vec::new();
    for f in n333_crypto::BRIDGE_FAMILIES {
        let name = name(f);
        let public = roots.public(f).ok_or("no bridge key")?;
        let (signed_by, sig) = bridge::sign(&roots, f, dom, &message).ok_or("the bridge does not sign")?;
        let other = if f == Family::Sha3 { Family::Blake2s } else { Family::Sha3 };
        let mut wrong = message.clone();
        wrong.push(0);
        let holds = signed_by == public
            && bridge::verify(f, &public, dom, &message, &sig)
            && !bridge::verify(f, &public, dom, &wrong, &sig)
            && !bridge::verify(f, &public, b"333.v2.other", &message, &sig)
            && !bridge::verify(other, &public, dom, &message, &sig);
        if !holds {
            return Err(format!("the {name} bridge's signature checks where it should not, or not where it should"));
        }
        let next = roots.next(f).ok_or("no next roots")?;
        out.push(pair(&format!("root_{name}"), hex(roots.of(f).ok_or("no root")?)));
        out.push(pair(&format!("public_{name}"), hex(&public)));
        out.push(pair(&format!("commitment_{name}"), hex(&bridge::commitment(f, &public))));
        out.push(pair(&format!("signature_sha256_{name}"), hex(&hash(b"", &sig))));
        out.push(pair(&format!("next_after_{name}"), hex(next.to_bytes().as_slice())));
    }
    Ok(out)
}

/// A key and a chain of suite `suite` from `seed`: the public key, the batch
/// seed, the anchor and the value at `index`, which walks down to the anchor.
pub(crate) fn suite_chain(b: &Block) -> Out {
    let s = suite(b, "suite")?;
    let seed = Seed::from_bytes(b32(b, "seed")?);
    let batch = num(b, "batch")?;
    let key = SecretKey::derive_in(s, &seed, 0).public();
    let tweak = Tweak::in_suite(s, &key, batch);
    let bs = batch_seed_in(s, &seed, batch);
    let (anchor, marks) = Checkpoints::build(&bs, &tweak, num(b, "height")?).ok_or("height out of range")?;
    let index = num(b, "index")?;
    let value = marks.value(&tweak, index).ok_or("index out of range")?;
    if tweak.walk(value, n333_presence::position(index), 0) != anchor {
        return Err("the value does not hash down to the anchor".into());
    }
    Ok(vec![pair("public", hex(&key.0)), pair("batch_seed", hex(bs.as_bytes())), pair("anchor", hex(&anchor)), pair("value", hex(&value))])
}

/// The document of version 2 an identity made from `seed` in epoch `created`
/// has, as `333-nano` makes it: its bridges' roots come from the seed.
pub(crate) fn document(seed: &Seed, created: u64, height: u8) -> Option<Inception> {
    let key = SecretKey::derive(seed, 0).public();
    let anchor = Checkpoints::build(&batch_seed_in(Suite::One, seed, 0), &Tweak::new(&key, 0), u32::from(height))?.0;
    let next = SecretKey::derive(seed, 1).public().commitment();
    let bridges = Some(Roots::from_secret(seed.as_bytes()).commitments());
    let mut inc = Inception { created, height, key, anchor, next, bridges, nonce: 0 };
    inc.nonce = inc.search(0, 1, 1 << 20, |id| id.prefix() == Prefix::Faithful)?;
    Some(inc)
}

/// The crossing of the identity made from `seed` (as [`document`]) with its
/// bridge of `family` to `suite` in `epoch`, for the network of `genesis`.
pub(crate) fn crossing(b: &Block) -> Out {
    let seed = Seed::from_bytes(b32(b, "seed")?);
    let (f, s, epoch) = (family(b, "family")?, suite(b, "suite")?, num::<u64>(b, "epoch")?);
    let doc = document(&seed, num(b, "created")?, num(b, "height")?).ok_or("no faithful document")?;
    let roots = Roots::from_secret(seed.as_bytes());
    let root = roots.of(f).ok_or("no bridge of that family")?;
    let next_seed = Seed::from_bytes(f.hash_parts(domain::CROSS_SEED, &[root, &s.number().to_be_bytes()]));
    let key = SecretKey::derive_in(s, &next_seed, 0).public();
    let batch = doc.leaf_at(epoch).ok_or("epoch before the document")?.batch;
    let chain = chain_seed_in(s, &next_seed, doc.nonce);
    let anchor = Checkpoints::build(&batch_seed_in(s, &chain, batch), &Tweak::in_suite(s, &key, batch), u32::from(doc.height)).ok_or("height")?.0;
    let next_roots = roots.next(f).ok_or("no next roots")?;
    let to = Next { suite: s.number(), key: key.0.to_vec(), anchor: anchor.to_vec(), bridges: listed(&next_roots.commitments()), recovery: Vec::new() };
    let public = roots.public(f).ok_or("no bridge key")?;
    let body = Crossing { rule: 1, inception: doc.to_bytes().to_vec(), epoch, bridge: public.clone(), to };
    let dom = bound(domain::REC_CROSS, &Identity(b32(b, "genesis")?));
    let scheme = bridge::scheme_of(f).ok_or("no scheme")?;
    let mut failed = false;
    let signed = seal(&body, |m| match bridge::sign(&roots, f, &dom, m) {
        Some((_, sig)) => (scheme, sig),
        None => {
            failed = true;
            (scheme, Vec::new())
        }
    });
    let committed = doc.bridges.is_some_and(|c| c.contains(&bridge::commitment(f, &public)));
    if failed || !committed || !bridge::verify(f, &public, &dom, &signed.body, &signed.signature) {
        return Err("the crossing does not sign, or its bridge is not the document's".into());
    }
    Ok(vec![
        pair("identity", hex(&doc.identity().0)),
        pair("document", hex(&doc.to_bytes())),
        pair("next_seed", hex(next_seed.as_bytes())),
        pair("next_key", hex(&key.0)),
        pair("anchor", hex(&anchor)),
        pair("body_sha256", hex(&hash(b"", &signed.body))),
        pair("record_sha256", hex(&hash(b"", &encode(&signed)))),
    ])
}

/// The inputs of the bridge vectors.
pub(crate) fn samples() -> Vec<Block> {
    let seed = hex(&[0x6c; 32]);
    let cross = |family: &str, epoch: &str| {
        let inputs = [
            ("seed", seed.clone()),
            ("created", "28125000".to_string()),
            ("height", "5".to_string()),
            ("family", family.to_string()),
            ("suite", "2".to_string()),
            ("epoch", epoch.to_string()),
            ("genesis", hex(&[0x51; 32])),
        ];
        block("crossing", &inputs)
    };
    let inception = document(&Seed::from_bytes([0x6c; 32]), 28_125_000, 5).map(|inc| {
        let commitments = inc.bridges.map(|[a, c]| [a, c].concat()).unwrap_or_default();
        let inputs = [
            ("created", inc.created.to_string()),
            ("height", inc.height.to_string()),
            ("key", hex(&inc.key.0)),
            ("anchor", hex(&inc.anchor)),
            ("next", hex(&inc.next)),
            ("bridges", hex(&commitments)),
            ("nonce", inc.nonce.to_string()),
        ];
        block("inception", &inputs)
    });
    let chain = |suite: &str| {
        block("suite_chain", &[("suite", suite.into()), ("seed", seed.clone()), ("batch", "3".into()), ("height", "5".into()), ("index", "7".into())])
    };
    let mut out = vec![block("bridges", &[("secret", seed.clone()), ("domain", "333.v2.rec.cross".into()), ("message", hex(b"333"))])];
    out.extend(inception);
    out.extend([chain("1"), chain("2"), cross("2", "28125040"), cross("3", "28125041")]);
    out
}
