//! Vectors of the bridges, the crossing and the recovery (spec/stable.md 12),
//! computed here from the spec's words and not through the engine: the
//! engine's `crossing_record` and `recovery_record` are checked against these
//! vectors in its own tests.

use crate::compute::{Out, b32, block, num, pair};
use crate::text::{Block, hex};
use n333_crypto::bridge::{self, Roots};
use n333_crypto::{Family, SecretKey, Seed, Suite, domain, hash, sign, verify};
use n333_msg::{Crossing, Moved, Proof, Recovery, bound, listed, proof_view, proofs, seal_proofs};
use n333_presence::{Checkpoints, Tweak, batch_seed_in, chain_seed_in};
use n333_wire::{After, Identity, Inception, Prefix, encode};

/// The family's name in output keys.
const fn name(f: Family) -> &'static str {
    match f {
        Family::Sha2 => "sha2",
        Family::Sha3 => "sha3",
        Family::Blake2s => "blake2s",
    }
}

/// The suite named by its number in input `key`.
fn suite(b: &Block, key: &str) -> Result<Suite, String> {
    Suite::from_number(num(b, key)?).ok_or_else(|| format!("input {key} names no suite"))
}

/// The bridges of `secret`: each family's root, public key and commitment,
/// its signatures of `message` under `domain` with leaves 0 and 3 (each
/// verifies there and nowhere else); the roots after a crossing, and the
/// commitments of the recovery bridges and of generation 2's bridges.
pub(crate) fn bridges(b: &Block) -> Out {
    let secret = b32(b, "secret")?;
    let roots = Roots::from_secret(&secret);
    let message = crate::compute::bytes(b, "message")?;
    let dom = crate::compute::need(b, "domain")?.as_bytes();
    let mut out = Vec::new();
    for f in n333_crypto::BRIDGE_FAMILIES {
        let name = name(f);
        let public = roots.public(f).ok_or("no bridge key")?;
        let other = if f == Family::Sha3 { Family::Blake2s } else { Family::Sha3 };
        for leaf in [0, 3] {
            let (signed_by, sig) = bridge::sign_at(&roots, f, leaf, dom, &message).ok_or("the bridge does not sign")?;
            let mut wrong = message.clone();
            wrong.push(0);
            let holds = signed_by == public
                && bridge::leaf_of(&sig) == Some(leaf)
                && bridge::verify(f, &public, dom, &message, &sig)
                && !bridge::verify(f, &public, dom, &wrong, &sig)
                && !bridge::verify(f, &public, b"333.v2.other", &message, &sig)
                && !bridge::verify(other, &public, dom, &message, &sig);
            if !holds {
                return Err(format!("the {name} bridge's signature checks where it should not, or not where it should"));
            }
            out.push(pair(&format!("signature_{leaf}_sha256_{name}"), hex(&hash(b"", &sig))));
        }
        out.push(pair(&format!("root_{name}"), hex(roots.of(f).ok_or("no root")?)));
        out.push(pair(&format!("public_{name}"), hex(&public)));
        out.push(pair(&format!("commitment_{name}"), hex(&bridge::commitment(f, &public))));
    }
    out.push(pair("next_roots", hex(roots.next().to_bytes().as_slice())));
    out.push(pair("recovery_commitments", hex(&Roots::recovery(&secret).commitments().concat())));
    out.push(pair("generation_2_commitments", hex(&Roots::of_generation(&secret, 2).commitments().concat())));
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
/// has, as `333-nano` makes it without a backup: its bridges and recovery
/// bridges come from the seed.
pub(crate) fn document(seed: &Seed, created: u64, height: u8) -> Option<Inception> {
    let key = SecretKey::derive(seed, 0).public();
    let anchor = Checkpoints::build(&batch_seed_in(Suite::One, seed, 0), &Tweak::new(&key, 0), u32::from(height))?.0;
    let recovery = Some(Roots::recovery(seed.as_bytes()).commitments());
    let bridges = Some(Roots::from_secret(seed.as_bytes()).commitments());
    let mut inc = Inception { created, height, key, anchor, next: [0; 32], recovery, bridges, after: None, nonce: 0 };
    inc.nonce = inc.search(0, 1, 1 << 20, |id| id.prefix() == Prefix::Faithful)?;
    Some(inc)
}

/// The key and anchor of `doc` moved to `seed` in suite `s`, for the batch
/// `epoch` falls in.
fn head(doc: &Inception, seed: &Seed, s: Suite, epoch: u64) -> Result<(SecretKey, [u8; 32]), String> {
    let key = SecretKey::derive_in(s, seed, 0);
    let batch = doc.leaf_at(epoch).ok_or("epoch before the document")?.batch;
    let chain = chain_seed_in(s, seed, doc.nonce);
    let anchor = Checkpoints::build(&batch_seed_in(s, &chain, batch), &Tweak::in_suite(s, &key.public(), batch), u32::from(doc.height)).ok_or("height")?.0;
    Ok((key, anchor))
}

/// The new key's proof over `body` under `dom`, deterministic.
fn key_proof(key: &SecretKey, dom: &[u8], body: &[u8]) -> Result<Proof, String> {
    let public = key.public();
    let randomness = *public.0.first_chunk::<32>().ok_or("key")?;
    let sig = sign(key, dom, body, randomness).map_err(|e| e.to_string())?;
    verify(&public, dom, body, key.scheme().number(), &sig.0).map_err(|e| e.to_string())?;
    Ok(Proof { scheme: key.scheme().number(), public: public.0.to_vec(), signature: sig.0.into_vec() })
}

/// The bridges of `roots` over `claim` at `leaf`, checked to be all needed.
fn bridge_proofs(roots: &Roots, leaf: u32, dom: &[u8], claim: &[u8]) -> Result<Vec<Proof>, String> {
    let made = bridge::sign_all(roots, &n333_crypto::BRIDGE_FAMILIES, leaf, dom, claim).ok_or("the bridges do not sign")?;
    let all = proofs(made);
    let required: Vec<_> = n333_crypto::BRIDGE_FAMILIES.into_iter().zip(roots.commitments()).collect();
    let view = proof_view(&all);
    let each_needed = (0..view.len()).all(|i| {
        let fewer: Vec<_> = view.iter().enumerate().filter(|(j, _)| *j != i).map(|(_, p)| *p).collect();
        !bridge::all_signed(&required, &fewer, leaf, dom, claim)
    });
    if !bridge::all_signed(&required, &view, leaf, dom, claim) || !each_needed {
        return Err("the bridges' proofs do not check, or one of them is not needed".into());
    }
    Ok(all)
}

/// The crossing of the identity made from `seed` (as [`document`]) with all
/// its bridges to `suite` in `epoch`, for the network of `genesis`: the new
/// document of version 3 (the key and first chain of the crossing seed in
/// the suite, the next bridges, the same recovery commitments, the old name
/// as the ancestor, named in SHA-3 and BLAKE2s) and the record.
pub(crate) fn crossing(b: &Block) -> Out {
    let seed = Seed::from_bytes(b32(b, "seed")?);
    let (s, epoch) = (suite(b, "suite")?, num::<u64>(b, "epoch")?);
    let doc = document(&seed, num(b, "created")?, num(b, "height")?).ok_or("no faithful document")?;
    let roots = Roots::from_secret(seed.as_bytes());
    let next_seed = Seed::from_bytes(roots.cross_seed(s));
    let key = SecretKey::derive_in(s, &next_seed, 0);
    let first = batch_seed_in(s, &chain_seed_in(s, &next_seed, 0), 0);
    let anchor = Checkpoints::build(&first, &Tweak::in_suite(s, &key.public(), 0), u32::from(doc.height)).ok_or("height")?.0;
    let after = Some(After { suite: s.number(), generation: 0, ancestor: doc.identity().0 });
    let mut new = Inception {
        created: epoch,
        height: doc.height,
        key: key.public(),
        anchor,
        next: [0; 32],
        recovery: doc.recovery,
        bridges: Some(roots.next().commitments()),
        after,
        nonce: 0,
    };
    new.nonce = new.search(0, 1, 1 << 20, |id| id.prefix() == Prefix::Faithful).ok_or("no faithful document")?;
    let body = Crossing { rule: 1, inception: doc.to_bytes().to_vec(), epoch, to: new.to_bytes().to_vec() };
    let genesis = Identity(b32(b, "genesis")?);
    let mut all = bridge_proofs(&roots, 0, &bound(domain::REC_CROSS, &genesis), &body.claim())?;
    all.push(key_proof(&key, &bound(domain::REC_CROSS_KEY, &genesis), &encode(&body))?);
    let record = encode(&seal_proofs(&body, &all));
    Ok(vec![
        pair("identity", hex(&doc.identity().0)),
        pair("document", hex(&doc.to_bytes())),
        pair("next_seed", hex(next_seed.as_bytes())),
        pair("next_key", hex(&key.public().0)),
        pair("anchor", hex(&anchor)),
        pair("new_document", hex(&new.to_bytes())),
        pair("new_identity", hex(&new.identity().0)),
        pair("claim_sha256", hex(&hash(b"", &body.claim()))),
        pair("record_sha256", hex(&hash(b"", &record))),
    ])
}

/// The recovery of the identity made from `seed` (as [`document`], the seed
/// standing for the backup) to generation `generation` (0: its retirement) in
/// `suite` and `epoch`, for the network of `genesis`.
pub(crate) fn recovery(b: &Block) -> Out {
    let seed = Seed::from_bytes(b32(b, "seed")?);
    let backup = n333_crypto::Backup::from_bytes(*seed.as_bytes());
    let (s, epoch, k) = (suite(b, "suite")?, num::<u64>(b, "epoch")?, num::<u8>(b, "generation")?);
    let doc = document(&seed, num(b, "created")?, num(b, "height")?).ok_or("no faithful document")?;
    let mut out = Vec::new();
    let to = if k == 0 {
        None
    } else {
        let next_seed = backup.recovery_seed(k, s);
        let (key, anchor) = head(&doc, &next_seed, s, epoch)?;
        let bridges = backup.roots_after(k).commitments();
        out.extend([
            pair("next_seed", hex(next_seed.as_bytes())),
            pair("next_key", hex(&key.public().0)),
            pair("anchor", hex(&anchor)),
            pair("bridges", hex(&bridges.concat())),
        ]);
        let public = key.public().0.to_vec();
        Some((key, Moved { suite: s.number(), key: public, anchor: anchor.to_vec(), bridges: listed(&bridges) }))
    };
    let body = Recovery { rule: 1, inception: doc.to_bytes().to_vec(), generation: k, epoch, to: to.as_ref().map(|(_, m)| m.clone()) };
    let genesis = Identity(b32(b, "genesis")?);
    let mut all = bridge_proofs(&backup.recovery_roots(), body.leaf(), &bound(domain::REC_RECOVER, &genesis), &body.claim())?;
    if let Some((key, _)) = &to {
        all.push(key_proof(key, &bound(domain::REC_RECOVER_KEY, &genesis), &encode(&body))?);
    }
    let record = encode(&seal_proofs(&body, &all));
    out.extend([pair("leaf", body.leaf().to_string()), pair("claim_sha256", hex(&hash(b"", &body.claim()))), pair("record_sha256", hex(&hash(b"", &record)))]);
    Ok(out)
}

/// The move of the identity made from `seed` (as [`document`], the seed
/// standing for the backup) to a new name in `epoch` on node number `node`, for
/// the network of `genesis` (spec/stable.md 12.9): the key the recovery
/// bridges name with leaf 0, the new document and the record it signs.
pub(crate) fn rename(b: &Block) -> Out {
    let seed = Seed::from_bytes(b32(b, "seed")?);
    let backup = n333_crypto::Backup::from_bytes(*seed.as_bytes());
    let (node, epoch) = (num::<u32>(b, "node")?, num::<u64>(b, "epoch")?);
    let doc = document(&seed, num(b, "created")?, num(b, "height")?).ok_or("no faithful document")?;
    let from = u64::from(node) << 32;
    let first = batch_seed_in(Suite::One, &chain_seed_in(Suite::One, &seed, from), 0);
    let anchor = Checkpoints::build(&first, &Tweak::new(&doc.key, 0), u32::from(doc.height)).ok_or("height")?.0;
    let after = Some(After { suite: 1, generation: 0, ancestor: doc.identity().0 });
    let mut new = Inception { created: epoch, anchor, after, nonce: from, ..doc };
    new.nonce = new.search(from, 1, 1 << 20, |id| id.prefix() == Prefix::Faithful).ok_or("no faithful document")?;
    let body = Crossing { rule: 1, inception: doc.to_bytes().to_vec(), epoch, to: new.to_bytes().to_vec() };
    let genesis = Identity(b32(b, "genesis")?);
    let key_seed = Suite::Two.family().guarded(domain::RENAME_KEY, &[seed.as_bytes()]);
    let key = SecretKey::derive_in(Suite::Two, &Seed::from_bytes(key_seed), 0);
    let mut all = bridge_proofs(&backup.recovery_roots(), 0, &bound(domain::REC_RENAME_KEY, &genesis), &key.public().0)?;
    all.push(key_proof(&key, &bound(domain::REC_RENAME, &genesis), &encode(&body))?);
    let record = encode(&seal_proofs(&body, &all));
    Ok(vec![
        pair("key_seed", hex(&key_seed)),
        pair("key", hex(&key.public().0)),
        pair("anchor", hex(&anchor)),
        pair("new_document", hex(&new.to_bytes())),
        pair("new_identity", hex(&new.identity().0)),
        pair("record_len", record.len().to_string()),
        pair("record_sha256", hex(&hash(b"", &record))),
    ])
}

/// A document vector of `inc` (version 2, or 3 with its suite, generation
/// and ancestor).
fn document_block(inc: &Inception) -> Block {
    let joined = |c: Option<[[u8; 32]; 2]>| hex(&c.map(|[a, c]| [a, c].concat()).unwrap_or_default());
    let mut inputs: Vec<(&str, String)> = inc.after.iter().map(|a| ("suite", a.suite.to_string())).collect();
    inputs.extend([
        ("created", inc.created.to_string()),
        ("height", inc.height.to_string()),
        ("key", hex(&inc.key.0)),
        ("anchor", hex(&inc.anchor)),
        ("recovery", joined(inc.recovery)),
        ("bridges", joined(inc.bridges)),
    ]);
    if let Some(a) = inc.after {
        inputs.extend([("generation", a.generation.to_string()), ("ancestor", hex(&a.ancestor))]);
    }
    inputs.push(("nonce", inc.nonce.to_string()));
    block("inception", &inputs)
}

/// The inputs of the bridge vectors.
pub(crate) fn samples() -> Vec<Block> {
    let seed = hex(&[0x6c; 32]);
    let moved = |kind: &str, extra: (&str, &str), suite: &str, epoch: &str| {
        let inputs = [
            ("seed", seed.clone()),
            ("created", "28125000".to_string()),
            ("height", "5".to_string()),
            (extra.0, extra.1.to_string()),
            ("suite", suite.to_string()),
            ("epoch", epoch.to_string()),
            ("genesis", hex(&[0x51; 32])),
        ];
        block(kind, &inputs)
    };
    let inception = document(&Seed::from_bytes([0x6c; 32]), 28_125_000, 5).map(|inc| document_block(&inc));
    let chain = |suite: &str| {
        block("suite_chain", &[("suite", suite.into()), ("seed", seed.clone()), ("batch", "3".into()), ("height", "5".into()), ("index", "7".into())])
    };
    let mut out = vec![block("bridges", &[("secret", seed.clone()), ("domain", "333.v2.rec.cross".into()), ("message", hex(b"333"))])];
    out.extend(inception);
    let crossing_block = moved("crossing", ("rule", "1"), "2", "28125040");
    // The document the crossing makes, as a document vector of version 3.
    let made = crossing(&crossing_block).ok().and_then(|o| o.into_iter().find(|(k, _)| k == "new_document")).and_then(|(_, v)| crate::text::unhex(&v));
    let renamed = made.as_deref().and_then(Inception::from_bytes).map(|inc| document_block(&inc));
    out.extend([chain("1"), chain("2"), crossing_block]);
    out.extend(renamed);
    out.extend([
        moved("recovery", ("generation", "1"), "1", "28125020"),
        moved("recovery", ("generation", "2"), "2", "28125050"),
        moved("recovery", ("generation", "0"), "2", "28125060"),
        block(
            "rename",
            &[
                ("seed", seed.clone()),
                ("created", "28125000".into()),
                ("height", "5".into()),
                ("node", "2415919105".into()),
                ("epoch", "28125044".into()),
                ("genesis", hex(&[0x51; 32])),
            ],
        ),
    ]);
    out
}
