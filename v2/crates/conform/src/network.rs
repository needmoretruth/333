//! Vectors of the network layer: the address record and the genesis it is bound
//! to, the equivocation proof, the Hello and Leaf frames, and resuming a proof.

use crate::compute::{Out, b32, block, bytes, need, num, pair, sample_document};
use crate::text::{Block, hex};
use n333_crypto::{SecretKey, Seed, domain, hash, sign};
use n333_msg::{Address, Equivocation, Hello, Leaf, bound, seal};
use n333_presence::{UpperTree, batch_seed, lower_needed, prove, resume};
use n333_wire::{Caps, Frame, Identity, Kind, encode};

/// The signing domain, the body and the whole record of an address record.
type Made = (Vec<u8>, Vec<u8>, Vec<u8>);

/// The address record `addr` of the sample identity of `seed` for `epoch` in the
/// network of `genesis`, with its signature made from `randomness`.
pub(crate) fn address_record(seed: [u8; 32], epoch: u64, addr: &str, genesis: &Identity, randomness: [u8; 32]) -> Result<Made, String> {
    let doc = sample_document(&Seed::from_bytes(seed));
    let a = Address { rule: 1, epoch, inception: doc.to_bytes().to_vec(), addr: (!addr.is_empty()).then(|| addr.to_string()) };
    let dom = bound(domain::REC_ADDR, genesis);
    let key = SecretKey::derive(&Seed::from_bytes(seed), 0);
    let mut failed = None;
    let signed = seal(&a, |b| match sign(&key, &dom, b, randomness) {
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

/// An address record: the domain it is signed under (bound to the genesis), its
/// body and the whole record.
pub(crate) fn address(b: &Block) -> Out {
    let genesis = Identity(b32(b, "genesis")?);
    let (dom, body, record) = address_record(b32(b, "seed")?, num(b, "epoch")?, need(b, "addr")?, &genesis, b32(b, "randomness")?)?;
    Ok(vec![pair("signed_domain", hex(&dom)), pair("body", hex(&body)), pair("record_sha256", hex(&hash(b"", &record)))])
}

/// Two address records for one epoch with different addresses: the proof that
/// anyone can check, in canonical (byte) order.
pub(crate) fn equivocation(b: &Block) -> Out {
    let genesis = Identity(b32(b, "genesis")?);
    let (seed, epoch, r) = (b32(b, "seed")?, num(b, "epoch")?, b32(b, "randomness")?);
    let (_, _, x) = address_record(seed, epoch, need(b, "addr_a")?, &genesis, r)?;
    let (_, _, y) = address_record(seed, epoch, need(b, "addr_b")?, &genesis, r)?;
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

/// A Leaf frame: an identity's leaf of an epoch and its path.
pub(crate) fn leaf(b: &Block) -> Out {
    let path = bytes(b, "path")?;
    if path.len() % 32 != 0 {
        return Err("path is not whole 32-byte siblings".into());
    }
    let path = path.chunks_exact(32).map(|c| c.try_into().map_err(|_| "sibling")).collect::<Result<Vec<[u8; 32]>, _>>()?;
    let l = Leaf { identity: Identity(b32(b, "identity")?), epoch: num(b, "epoch")?, leaf: b32(b, "leaf")?, path };
    Ok(vec![pair("wire", hex(&Frame::of(Kind::Leaf.number(), &l).to_bytes()))])
}

/// Resuming leaf `to` from the proof of leaf `from`: how many lowest siblings are
/// sent, which ones, and the rebuilt proof (equal to the full proof of `to`).
pub(crate) fn resumed(b: &Block) -> Out {
    let seed = batch_seed(&Seed::from_bytes(b32(b, "seed")?), 0);
    let height: u32 = num(b, "height")?;
    let (from, to): (u32, u32) = (num(b, "from")?, num(b, "to")?);
    let tree = UpperTree::build(&seed, height).ok_or("height out of range")?;
    let old = prove(&seed, from, &tree).ok_or("from out of range")?;
    let new = prove(&seed, to, &tree).ok_or("to out of range")?;
    let n = lower_needed(from, to, height);
    let lower = new.path.get(..n as usize).ok_or("lower")?;
    let rebuilt = resume(&old, to, new.leaf, lower).ok_or("does not resume")?;
    if rebuilt != new {
        return Err("the rebuilt proof differs from the full proof".into());
    }
    Ok(vec![pair("lower_needed", n.to_string()), pair("lower", hex(&lower.concat())), pair("proof", hex(&rebuilt.to_bytes()))])
}

/// The inputs of the network-layer reference vectors.
pub(crate) fn samples(seed: &[u8; 32]) -> Vec<Block> {
    let genesis = hex(&[0x51; 32]);
    let r = hex(&[7u8; 32]);
    let mut out = vec![
        block(
            "address",
            &[("seed", hex(seed)), ("epoch", "28125001".into()), ("addr", "192.0.2.1:3333".into()), ("genesis", genesis.clone()), ("randomness", r.clone())],
        ),
        block(
            "address",
            &[("seed", hex(seed)), ("epoch", "28125001".into()), ("addr", "192.0.2.1:3333".into()), ("genesis", hex(&[0x52; 32])), ("randomness", r.clone())],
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
        block(
            "hello",
            &[
                ("net", "19980".into()),
                ("genesis", genesis),
                ("version", "1".into()),
                ("caps", "1,2,2570".into()),
                ("identity", hex(&[0x33; 32])),
                ("epoch", "28125001".into()),
            ],
        ),
        block(
            "hello",
            &[
                ("net", "19980".into()),
                ("genesis", "-".into()),
                ("version", "1".into()),
                ("caps", "1,2,2570".into()),
                ("identity", hex(&[0x33; 32])),
                ("epoch", "28125001".into()),
            ],
        ),
        block("leaf", &[("identity", hex(&[0x33; 32])), ("epoch", "28125001".into()), ("leaf", hex(&[0x0a; 32])), ("path", hex(&[0x0b; 64]))]),
    ];
    for (from, to) in [(0u32, 1u32), (1, 2), (3, 4), (5, 6), (7, 8), (0, 63)] {
        out.push(block("resume", &[("seed", hex(seed)), ("height", "6".into()), ("from", from.to_string()), ("to", to.to_string())]));
    }
    out
}
