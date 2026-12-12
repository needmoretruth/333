//! Vectors of one identity's many nodes and of the official counts (spec
//! `stable.md` 4.2 and 8, counts version 1), computed from the spec's words with
//! the hash and chain primitives, not through the engine.

use crate::compute::{Out, b32, block, num, pair};
use crate::text::{Block, hex};
use n333_crypto::{SecretKey, Seed, hash_parts};
use n333_presence::{Checkpoints, Tweak, batch_seed};
use n333_wire::{Inception, Prefix};

/// The chain seed of node `n` of the identity signing with `seed` (4.2): the
/// seed itself for node 0, else `H("333.v2.node.chain", seed, n BE)`.
fn chain_seed(seed: &[u8; 32], n: u32) -> [u8; 32] {
    if n == 0 { *seed } else { hash_parts(b"333.v2.node.chain", &[seed.as_slice(), &n.to_be_bytes()]) }
}

/// The anchor of batch `batch` of the chain made from `chain` under `key`.
fn anchor(chain: [u8; 32], key: &n333_crypto::PublicKey, batch: u32, height: u8) -> Result<[u8; 32], String> {
    Ok(Checkpoints::build(&batch_seed(&Seed::from_bytes(chain), batch), &Tweak::new(key, batch), u32::from(height)).ok_or("height out of bounds")?.0)
}

/// Node `n` of the identity whose seed is `seed` and whose recovery bridges
/// `recovery` commits to, with the bridges of `roots`, made in `created`: its
/// chain seed, anchor, nonce (searched from `n * 2^32`) and identity; and,
/// after a recovery in `epoch` to `new_seed` (suite 1), the chain seed and
/// anchor of that epoch's batch.
pub(crate) fn node(b: &Block) -> Out {
    let (seed, n) = (b32(b, "seed")?, num::<u32>(b, "node")?);
    let recovery = crate::compute::pair32(b, "recovery")?;
    let roots = n333_crypto::bridge::Roots::from_bytes(&crate::compute::bytes(b, "roots")?).ok_or("input roots is not 64 bytes")?;
    let (created, height, epoch) = (num::<u64>(b, "created")?, num::<u8>(b, "height")?, num::<u64>(b, "epoch")?);
    let key = SecretKey::derive(&Seed::from_bytes(seed), 0).public();
    let chain = chain_seed(&seed, n);
    let (recovery, bridges) = (Some(recovery), Some(roots.commitments()));
    let mut inc = Inception { created, height, key, anchor: anchor(chain, &key, 0, height)?, next: [0; 32], recovery, bridges, after: None, nonce: 0 };
    let from = u64::from(n) << 32;
    inc.nonce = inc.search(from, 1, 1 << 20, |id| id.prefix() == Prefix::Faithful).ok_or("no nonce found")?;
    let new_seed = b32(b, "new_seed")?;
    let new_key = SecretKey::derive(&Seed::from_bytes(new_seed), 0).public();
    let batch = u32::try_from(epoch.checked_sub(created).ok_or("recovery before the document")? >> height).map_err(|_| "batch out of range")?;
    let new_chain = chain_seed(&new_seed, n);
    Ok(vec![
        pair("chain_seed", hex(&chain)),
        pair("anchor", hex(&inc.anchor)),
        pair("nonce", inc.nonce.to_string()),
        pair("node_read", (inc.nonce >> 32).to_string()),
        pair("identity", hex(&inc.identity().0)),
        pair("rotated_chain_seed", hex(&new_chain)),
        pair("rotated_anchor", hex(&anchor(new_chain, &new_key, batch, height)?)),
    ])
}

/// The official counts of a network whose nodes' marks are given, one string a
/// node over the last epochs, oldest first (`P` present, `A` absent, `-` not
/// marked); the last mark is the current epoch. A node is a believer when
/// present in at least two thirds of its marked epochs, at least one marked;
/// praying when its last mark is `P`. With `held` and `reach`, the node's sample
/// is these nodes and the counts are estimated as in sample.md 4.
pub(crate) fn counts(b: &Block) -> Out {
    let marks: Vec<&str> = crate::compute::need(b, "marks")?.split(',').collect();
    let (mut believers, mut praying) = (0u64, 0u64);
    for m in &marks {
        let count = |c: char| m.chars().filter(|x| *x == c).fold(0u64, |n, _| n + 1);
        let (p, a) = (count('P'), count('A'));
        believers += u64::from(p + a > 0 && 3 * p >= 2 * (p + a));
        praying += u64::from(m.ends_with('P'));
    }
    let held = u64::try_from(marks.len()).map_err(|_| "too many nodes")?;
    let reach = u64::from_str_radix(crate::compute::need(b, "reach")?, 16).map_err(|_| "reach is not hex")?;
    Ok(vec![
        pair("believers", believers.to_string()),
        pair("praying", praying.to_string()),
        pair("believers_estimate", n333_rules::estimate(held, reach, believers).to_string()),
        pair("praying_estimate", n333_rules::estimate(held, reach, praying).to_string()),
    ])
}

/// The inputs of the nodes and counts vectors.
pub(crate) fn samples() -> Vec<Block> {
    let (seed, recovery, roots, new_seed) = (hex(&[0x33; 32]), hex(&[0x0e; 64]), hex(&[0x0f; 64]), hex(&[0x44; 32]));
    let mut out = Vec::new();
    for n in [0u32, 1, 0x9e37_79b9] {
        out.push(block(
            "node",
            &[
                ("seed", seed.clone()),
                ("recovery", recovery.clone()),
                ("roots", roots.clone()),
                ("node", n.to_string()),
                ("created", "28125001".into()),
                ("height", "5".into()),
                ("epoch", "28125100".into()),
                ("new_seed", new_seed.clone()),
            ],
        ));
    }
    let marks = "PPPPP,PPAPP,PAAPP,----P,AAAAA,PPPP-,-----,PPAP";
    out.push(block("counts", &[("marks", marks.into()), ("reach", "ffffffffffffffff".into())]));
    out.push(block("counts", &[("marks", marks.into()), ("reach", "0fffffffffffffff".into())]));
    out
}
