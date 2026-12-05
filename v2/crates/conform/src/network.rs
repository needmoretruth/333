//! Vectors of the network layer: the address and where records and the genesis
//! they are bound to, the equivocation proof, and the Hello, Leaf and Leaves frames.

use crate::compute::{Out, b32, block, need, num, pair, sample_document};
use crate::text::{Block, hex};
use n333_crypto::{SecretKey, Seed, domain, hash, sign};
use n333_msg::{Address, Answer, Equivocation, Hello, Leaf, Leaves, Pull, Where, bound, item_id, seal};
use n333_wire::{Caps, Frame, Identity, Kind, encode};

/// The signing domain, the body and the whole record of an address record.
type Made = (Vec<u8>, Vec<u8>, Vec<u8>);

/// The address record `addr` of the sample identity of `seed` for `epoch` in the
/// network of `genesis`, stating the static key `key` (and whether the node seals
/// only), with its signature made from `randomness`.
pub(crate) fn address_record(
    seed: [u8; 32],
    epoch: u64,
    addr: &str,
    genesis: &Identity,
    randomness: [u8; 32],
    key: Option<([u8; 32], bool)>,
) -> Result<Made, String> {
    let doc = sample_document(&Seed::from_bytes(seed));
    let (key, only) = (key.map(|k| k.0), key.is_some_and(|k| k.1));
    let a = Address { rule: 1, epoch, inception: doc.to_bytes().to_vec(), addr: (!addr.is_empty()).then(|| addr.to_string()), key, only, offers: Vec::new() };
    signed_record(seed, domain::REC_ADDR, genesis, randomness, &a)
}

/// `body` signed by the sample identity of `seed` (key generation 0) under
/// `dom` bound to `genesis`, with its signature made from `randomness`.
fn signed_record(seed: [u8; 32], dom: &[u8], genesis: &Identity, randomness: [u8; 32], body: &impl serde::Serialize) -> Result<Made, String> {
    let dom = bound(dom, genesis);
    let key = SecretKey::derive(&Seed::from_bytes(seed), 0);
    let mut failed = None;
    let signed = seal(body, |b| match sign(&key, &dom, b, randomness) {
        Ok(s) => (1, s.0.to_vec()),
        Err(e) => {
            failed = Some(e.to_string());
            (1, Vec::new())
        }
    });
    if let Some(e) = failed {
        return Err(e);
    }
    Ok((dom, signed.body.clone(), encode(&signed)))
}

/// A where record (kind 109): the sample identity of `seed` now at `addr`,
/// following the address record of sample key `follows` (16 hex digits). Its
/// item id is no sample key: the address record's stays.
pub(crate) fn where_record(b: &Block) -> Out {
    let (seed, genesis) = (b32(b, "seed")?, Identity(b32(b, "genesis")?));
    let follows = u64::from_str_radix(need(b, "follows")?, 16).map_err(|_| "follows is 16 hex digits")?;
    let identity = sample_document(&Seed::from_bytes(seed)).identity();
    let w = Where { rule: 1, epoch: num(b, "epoch")?, identity, follows, addr: need(b, "addr")?.to_string() };
    let (dom, body, record) = signed_record(seed, domain::REC_WHERE, &genesis, b32(b, "randomness")?, &w)?;
    Ok(vec![
        pair("signed_domain", hex(&dom)),
        pair("body", hex(&body)),
        pair("record_sha256", hex(&hash(b"", &record))),
        pair("item_id", format!("{:016x}", item_id(Kind::Where.number(), &record))),
    ])
}

/// An address record: the domain it is signed under (bound to the genesis), its
/// body and the whole record. `key` is the node's static key, or `-` for none;
/// `only` is 1 when the node seals only.
pub(crate) fn address(b: &Block) -> Out {
    let genesis = Identity(b32(b, "genesis")?);
    let key = if need(b, "key")? == "-" { None } else { Some((b32(b, "key")?, num::<u8>(b, "only")? == 1)) };
    let (dom, body, record) = address_record(b32(b, "seed")?, num(b, "epoch")?, need(b, "addr")?, &genesis, b32(b, "randomness")?, key)?;
    Ok(vec![pair("signed_domain", hex(&dom)), pair("body", hex(&body)), pair("record_sha256", hex(&hash(b"", &record)))])
}

/// Two address records for one epoch with different addresses: the proof that
/// anyone can check, in canonical (byte) order.
pub(crate) fn equivocation(b: &Block) -> Out {
    let genesis = Identity(b32(b, "genesis")?);
    let (seed, epoch, r) = (b32(b, "seed")?, num(b, "epoch")?, b32(b, "randomness")?);
    let (_, _, x) = address_record(seed, epoch, need(b, "addr_a")?, &genesis, r, None)?;
    let (_, _, y) = address_record(seed, epoch, need(b, "addr_b")?, &genesis, r, None)?;
    let e = Equivocation::of(Kind::Address.number(), &x, &y).ok_or("the two records do not contradict each other")?;
    let d = e.check().ok_or("the proof does not check")?;
    let first = if e.first == x { "a" } else { "b" };
    Ok(vec![
        pair("first", first.into()),
        pair("identity", hex(&d.identity.0)),
        pair("sequence", d.sequence.to_string()),
        pair("proof_sha256", hex(&hash(b"", &encode(&e)))),
    ])
}

/// A Hello frame. A node whose genesis differs from the reader's is refused.
pub(crate) fn hello(b: &Block) -> Out {
    let genesis = need(b, "genesis")?;
    let genesis = if genesis == "-" { None } else { Some(Identity(b32(b, "genesis")?)) };
    let caps = need(b, "caps")?.split(',').map(|c| c.trim().parse().map_err(|_| "caps are numbers")).collect::<Result<Vec<u16>, _>>()?;
    let h = Hello {
        net: num(b, "net")?,
        genesis,
        version: num(b, "version")?,
        caps: Caps(caps),
        identity: Some(Identity(b32(b, "identity")?)),
        epoch: num(b, "epoch")?,
    };
    Ok(vec![pair("wire", hex(&Frame::of(Kind::Hello.number(), &h).to_bytes()))])
}

/// A Leaf frame: an identity's chain value of an epoch.
pub(crate) fn leaf(b: &Block) -> Out {
    let l = Leaf { identity: Identity(b32(b, "identity")?), epoch: num(b, "epoch")?, value: b32(b, "value")? };
    Ok(vec![pair("wire", hex(&Frame::of(Kind::Leaf.number(), &l).to_bytes()))])
}

/// A Pull frame naming one identity by its reference.
pub(crate) fn pull(b: &Block) -> Out {
    let id = Identity(b32(b, "identity")?);
    let p = Pull { epoch: num(b, "epoch")?, want: vec![id.reference()] };
    Ok(vec![pair("reference", hex(&id.reference())), pair("wire", hex(&Frame::of(Kind::Pull.number(), &p).to_bytes()))])
}

/// A Leaves frame with one answer: the value at place `at` of the pull.
pub(crate) fn leaves(b: &Block) -> Out {
    let l = Leaves { epoch: num(b, "epoch")?, answers: vec![Answer { at: num(b, "at")?, value: b32(b, "value")? }] };
    Ok(vec![pair("wire", hex(&Frame::of(Kind::Leaves.number(), &l).to_bytes()))])
}

/// The inputs of a Hello vector naming `genesis` (`-` for none).
fn hello_block(genesis: String) -> Block {
    let inputs = [
        ("net", "19980".into()),
        ("genesis", genesis),
        ("version", "1".into()),
        ("caps", "1,2,2570".into()),
        ("identity", hex(&[0x33; 32])),
        ("epoch", "28125001".into()),
    ];
    block("hello", &inputs)
}

/// The inputs of the network-layer reference vectors.
pub(crate) fn samples(seed: &[u8; 32]) -> Vec<Block> {
    let genesis = hex(&[0x51; 32]);
    let r = hex(&[7u8; 32]);
    // The third names a static key, as a node that seals does (spec/stable.md 5.1);
    // the fourth also says the node seals only.
    let (sealed, none) = (hex(&[0x5e; 32]), "-".to_string());
    let addresses =
        [(genesis.clone(), none.clone(), "0"), (hex(&[0x52; 32]), none, "0"), (genesis.clone(), sealed.clone(), "0"), (genesis.clone(), sealed, "1")].map(
            |(g, key, only)| {
                let inputs = [
                    ("seed", hex(seed)),
                    ("epoch", "28125001".into()),
                    ("addr", "192.0.2.1:3333".into()),
                    ("genesis", g),
                    ("randomness", r.clone()),
                    ("key", key),
                    ("only", only.into()),
                ];
                block("address", &inputs)
            },
        );
    addresses
        .into_iter()
        .chain([
            // The node of the first address record moved: a where record (spec/sample.md 2).
            block(
                "where",
                &[
                    ("seed", hex(seed)),
                    ("epoch", "28125002".into()),
                    ("follows", "0123456789abcdef".into()),
                    ("addr", "198.51.100.7:3333".into()),
                    ("genesis", genesis.clone()),
                    ("randomness", r.clone()),
                ],
            ),
            block(
                "equivocation",
                &[
                    ("seed", hex(seed)),
                    ("epoch", "28125002".into()),
                    ("addr_a", "192.0.2.1:3333".into()),
                    ("addr_b", "192.0.2.2:3333".into()),
                    ("genesis", genesis.clone()),
                    ("randomness", r),
                ],
            ),
            hello_block(genesis),
            hello_block("-".into()),
            block("leaf", &[("identity", hex(&[0x33; 32])), ("epoch", "28125001".into()), ("value", hex(&[0x0a; 32]))]),
            block("pull", &[("epoch", "28125001".into()), ("identity", hex(&(0u8..32).map(|i| 0x33 ^ i).collect::<Vec<u8>>()))]),
            block("leaves", &[("epoch", "28125001".into()), ("at", "300".into()), ("value", hex(&[0x0a; 32]))]),
        ])
        .collect()
}
