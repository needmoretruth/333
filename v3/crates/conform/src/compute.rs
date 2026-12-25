//! What each vector kind computes from its inputs, and the inputs the reference
//! vectors are made from.
//!
//! These kinds cover the parts every implementation must agree on bit for bit and
//! that no change of the counting mechanism touches: hashing with domains, the
//! presence chain and its batches, keys from a seed, signatures, the identity
//! document and its text form, and frames. The network layer's records and
//! frames are in `network.rs`, the transport handshake in `seal.rs`.

use crate::text::{Block, hex, unhex, unhex32};
use crate::{entry, modules, network};
use n333_crypto::{SecretKey, Seed, hash, sign, verify};
use n333_presence::{Checkpoints, Tweak, batch_seed, position};
use n333_wire::{Frame, Identity, Inception, Prefix};

pub(crate) type Out = Result<Vec<(String, String)>, String>;

pub(crate) fn need<'a>(b: &'a Block, key: &str) -> Result<&'a str, String> {
    b.input(key).ok_or_else(|| format!("input {key} missing"))
}

pub(crate) fn bytes(b: &Block, key: &str) -> Result<Vec<u8>, String> {
    unhex(need(b, key)?).ok_or_else(|| format!("input {key} is not hex"))
}

pub(crate) fn b32(b: &Block, key: &str) -> Result<[u8; 32], String> {
    unhex32(need(b, key)?).ok_or_else(|| format!("input {key} is not 32 bytes of hex"))
}

pub(crate) fn num<T: core::str::FromStr>(b: &Block, key: &str) -> Result<T, String> {
    need(b, key)?.parse().map_err(|_| format!("input {key} is not a number"))
}

/// Two 32-byte values in input `key` (64 bytes of hex).
pub(crate) fn pair32(b: &Block, key: &str) -> Result<[[u8; 32]; 2], String> {
    commitments(b, key)?.ok_or_else(|| format!("input {key} missing"))
}

pub(crate) fn pair(k: &str, v: String) -> (String, String) {
    (k.to_string(), v)
}

/// The outputs of a vector, computed from its inputs.
pub(crate) fn compute(b: &Block) -> Out {
    match b.kind.as_str() {
        "hash" => Ok(vec![pair("digest", hex(&hash(need(b, "domain")?.as_bytes(), &bytes(b, "data")?)))]),
        "chain" => chain(b),
        "keys" => keys(b),
        "signature" => signature(b),
        "inception" => inception(b),
        "address" => network::address(b),
        "where" => network::where_record(b),
        "equivocation" => network::equivocation(b),
        "backup" => crate::rotation::backup(b),
        "rotation" => crate::rotation::rotation(b),
        "bridges" => crate::bridge::bridges(b),
        "suite_chain" => crate::bridge::suite_chain(b),
        "crossing" => crate::bridge::crossing(b),
        "recovery" => crate::bridge::recovery(b),
        "rename" => crate::bridge::rename(b),
        "node" => crate::nodes::node(b),
        "counts" => crate::nodes::counts(b),
        "hello" => network::hello(b),
        "leaf" => network::leaf(b),
        "pull" => network::pull(b),
        "leaves" => network::leaves(b),
        "seal" => crate::seal::seal(b),
        "module_frame" => modules::module_frame(b),
        "manifest" => modules::manifest(b),
        "route" => entry::route(b),
        "info_hash" => entry::info_hash(b),
        "krpc" => entry::krpc(b),
        "tag" => crate::tags::tag(b),
        "tag_list" => crate::tags::list(b),
        "find" => entry::find(b),
        "show" => entry::show(b),
        "meet" => entry::meet(b),
        "beacon" => entry::beacon(b),
        "visit" => entry::visit(b),
        "sample_key" => crate::sample::key(b),
        "sample_fresh" => crate::sample::fresh(b),
        "sample_alive" => crate::sample::alive(b),
        "sample_estimate" => crate::sample::estimate(b),
        "sample_admit" => crate::sample::admit(b),
        k if k.starts_with("archive_") || k.starts_with("serve_") => archive(b),
        k if k.starts_with("message_") => crate::messages::compute(b),
        k if k.starts_with("file_") => crate::offline::compute(b),
        "frame" => {
            let f = Frame { kind: num(b, "kind_number")?, body: bytes(b, "body")? };
            Ok(vec![pair("wire", hex(&f.to_bytes()))])
        }
        other => Err(format!("unknown vector kind {other}")),
    }
}

/// The outputs of a vector of recent records (spec/archive.md).
fn archive(b: &Block) -> Out {
    match b.kind.as_str() {
        "archive_recent" => crate::archive::recent(b),
        "archive_observed" => crate::archive::observed(b),
        "archive_runs" => crate::archive::runs_of(b),
        "archive_offer" => crate::archive::offer(b),
        "serve_prove" => crate::archive::prove(b),
        "serve_take" => crate::archive::take(b),
        "serve_history" => crate::archive::history(b),
        "serve_part" => crate::archive::part(b),
        "archive_column" => crate::archive::column(b),
        "archive_head" => crate::archive::head(b),
        "archive_window" => crate::archive::window(b),
        "archive_manifest" => crate::archive::manifest(b),
        other => Err(format!("unknown vector kind {other}")),
    }
}

/// One batch's presence chain: its seed, its anchor, the value epoch index
/// `index` reveals, and the value one step below it (what a node that saw the
/// epoch before holds).
fn chain(b: &Block) -> Out {
    let batch = num(b, "batch")?;
    let seed = batch_seed(&Seed::from_bytes(b32(b, "seed")?), batch);
    let key = n333_crypto::PublicKey(bytes(b, "key")?.try_into().map_err(|_| "key is not 64 bytes")?);
    let tweak = Tweak::new(&key, batch);
    let index: u32 = num(b, "index")?;
    let (anchor, marks) = Checkpoints::build(&seed, &tweak, num(b, "height")?).ok_or("height out of range")?;
    let value = marks.value(&tweak, index).ok_or("index out of range")?;
    let below = tweak.step(position(index), &value);
    if tweak.walk(value, position(index), 0) != anchor {
        return Err("the value does not hash down to the anchor".into());
    }
    Ok(vec![pair("batch_seed", hex(seed.as_bytes())), pair("anchor", hex(&anchor)), pair("value", hex(&value)), pair("below", hex(&below))])
}

fn keys(b: &Block) -> Out {
    let key = SecretKey::derive(&Seed::from_bytes(b32(b, "seed")?), num(b, "generation")?);
    let public = key.public();
    Ok(vec![pair("public", hex(&public.0)), pair("commitment", hex(&public.commitment()))])
}

fn signature(b: &Block) -> Out {
    let key = SecretKey::derive(&Seed::from_bytes(b32(b, "seed")?), 0);
    let (domain, message) = (bytes(b, "domain")?, bytes(b, "message")?);
    let sig = sign(&key, &domain, &message, b32(b, "randomness")?).map_err(|e| e.to_string())?;
    verify(&key.public(), &domain, &message, 1, &sig.0).map_err(|e| e.to_string())?;
    Ok(vec![pair("length", sig.0.len().to_string()), pair("signature_sha256", hex(&hash(b"", &sig.0)))])
}

/// Commitments of a document of version 2 in input `key` (64 bytes of hex,
/// SHA-3's then BLAKE2s'), absent for version 1.
fn commitments(b: &Block, key: &str) -> Result<Option<[[u8; 32]; 2]>, String> {
    let Some(text) = b.input(key) else {
        return Ok(None);
    };
    let all = unhex(text).filter(|v| v.len() == 64).ok_or_else(|| format!("input {key} is not 64 bytes of hex"))?;
    let (a, c) = all.split_at(32);
    Ok(Some([a.try_into().map_err(|_| "bridges")?, c.try_into().map_err(|_| "bridges")?]))
}

fn inception(b: &Block) -> Out {
    let inc = Inception {
        created: num(b, "created")?,
        height: num(b, "height")?,
        key: n333_crypto::PublicKey(bytes(b, "key")?.try_into().map_err(|_| "key is not 64 bytes")?),
        anchor: b32(b, "anchor")?,
        next: if b.input("next").is_some() { b32(b, "next")? } else { [0; 32] },
        recovery: commitments(b, "recovery")?,
        bridges: commitments(b, "bridges")?,
        after: match b.input("suite") {
            Some(_) => Some(n333_wire::After { suite: num(b, "suite")?, generation: num(b, "generation")?, ancestor: b32(b, "ancestor")? }),
            None => None,
        },
        nonce: num(b, "nonce")?,
    };
    let id = inc.identity();
    let prefix = match id.prefix() {
        Prefix::Faithful => "faithful",
        Prefix::Plain => "plain",
    };
    let text = id.text();
    if Identity::parse(&text) != Some(id) || Identity::parse(&text.to_uppercase()) != Some(id) {
        return Err("the text form does not read back".into());
    }
    Ok(vec![pair("bytes", hex(&inc.to_bytes())), pair("identity", hex(&id.0)), pair("text", text), pair("prefix", prefix.into())])
}

pub(crate) fn block(kind: &str, inputs: &[(&str, String)]) -> Block {
    Block { kind: kind.into(), inputs: inputs.iter().map(|(k, v)| ((*k).to_string(), v.clone())).collect(), outputs: Vec::new() }
}

/// The inputs of the reference vectors.
pub(crate) fn samples() -> Vec<Block> {
    let seed = [0x33u8; 32];
    let mut out = vec![
        block("hash", &[("domain", "333.v2.test".into()), ("data", String::new())]),
        block("hash", &[("domain", "333.v2.test".into()), ("data", "616263".into())]),
        // 333.txt: a node holds only this digest and checks the file against it.
        block("hash", &[("domain", "333.v2.file".into()), ("data", "333333".into())]),
        block("frame", &[("kind_number", "1".into()), ("body", "00".into())]),
        block("keys", &[("seed", hex(&seed)), ("generation", "0".into())]),
        block("keys", &[("seed", hex(&seed)), ("generation", "1".into())]),
        block("signature", &[("seed", hex(&seed)), ("domain", hex(b"333.v2.test")), ("message", "616263".into()), ("randomness", hex(&[7u8; 32]))]),
    ];
    let key = hex(&SecretKey::derive(&Seed::from_bytes(seed), 0).public().0);
    for (height, batch, index) in [(4u32, 0u32, 0u32), (5, 0, 31), (5, 1, 17), (12, 2, 4095), (13, 0, 4096)] {
        let i = [("height", height.to_string()), ("batch", batch.to_string()), ("index", index.to_string())];
        out.push(block("chain", &[[("seed", hex(&seed)), ("key", key.clone())].as_slice(), &i].concat()));
    }
    out.push(sample_inception(&seed));
    out.extend(network::samples(&seed));
    out.extend(crate::rotation::samples());
    out.extend(crate::seal::samples());
    out
}

/// A faithful identity document of `s` made the way a node makes one.
pub(crate) fn sample_document(s: &Seed) -> Inception {
    let key = SecretKey::derive(s, 0).public();
    let anchor = Checkpoints::build(&batch_seed(s, 0), &Tweak::new(&key, 0), 5).map(|c| c.0).unwrap_or_default();
    let next = SecretKey::derive(s, 1).public().commitment();
    let mut inc = Inception { created: 28_125_000, height: 5, key, anchor, next, recovery: None, bridges: None, after: None, nonce: 0 };
    inc.nonce = inc.search(0, 1, 1 << 20, |id| id.prefix() == Prefix::Faithful).unwrap_or(0);
    inc
}

/// The vector of the sample identity document.
fn sample_inception(seed: &[u8; 32]) -> Block {
    let inc = sample_document(&Seed::from_bytes(*seed));
    block(
        "inception",
        &[
            ("created", inc.created.to_string()),
            ("height", inc.height.to_string()),
            ("key", hex(&inc.key.0)),
            ("anchor", hex(&inc.anchor)),
            ("next", hex(&inc.next)),
            ("nonce", inc.nonce.to_string()),
        ],
    )
}
