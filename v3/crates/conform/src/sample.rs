//! Vectors of judging the network from a sample (spec `sample.md`): the sample
//! key of an address record and its one encoding, freshness, the estimate, and
//! which records a full table admits.

use crate::compute::{Out, b32, block, need, num, pair};
use crate::network::address_record;
use crate::text::{Block, hex};
use n333_msg::{Address, item_id, open_canonical, open_signed};
use n333_roll::{Admit, Entry, Watch};
use n333_wire::{Identity, Kind};

/// `bytes` with the leading varint (the envelope's body length) written one byte
/// longer than it needs: the same value, another encoding.
fn overlong(record: &[u8]) -> Vec<u8> {
    let len = record.iter().position(|b| b & 0x80 == 0).map_or(0, |i| i + 1);
    let (head, rest) = record.split_at(len.min(record.len()));
    let mut out: Vec<u8> = head.iter().map(|b| b | 0x80).collect();
    out.push(0);
    out.extend_from_slice(rest);
    out
}

/// The sample key of an address record (its item id) and whether a node takes
/// its encoding.
pub(crate) fn key(b: &Block) -> Out {
    let genesis = Identity(b32(b, "genesis")?);
    let (_, _, record) = address_record(b32(b, "seed")?, num(b, "epoch")?, need(b, "addr")?, &genesis, b32(b, "randomness")?, None)?;
    let record = if need(b, "overlong")? == "1" { overlong(&record) } else { record };
    let canonical = open_canonical::<Address>(&record).is_ok();
    Ok(vec![
        pair("record_sha256", hex(&n333_crypto::hash(b"", &record))),
        pair("key", format!("{:016x}", item_id(Kind::Address.number(), &record))),
        pair("decodes", if open_signed::<Address>(&record).is_ok() { "yes" } else { "no" }.into()),
        pair("taken", if canonical { "yes" } else { "no" }.into()),
    ])
}

fn hex64(b: &Block, k: &str) -> Result<u64, String> {
    u64::from_str_radix(need(b, k)?, 16).map_err(|_| format!("input {k} is not a 16-digit hex number"))
}

/// Whether a record signed in `stated` counts in `epoch`.
pub(crate) fn fresh(b: &Block) -> Out {
    Ok(vec![pair("fresh", if n333_rules::fresh(num(b, "stated")?, num(b, "epoch")?) { "yes" } else { "no" }.into())])
}

/// Whether an identity is in the sample: its record's epoch, the newest epoch it
/// was counted present in (0: never) and the epoch asked about.
pub(crate) fn alive(b: &Block) -> Out {
    Ok(vec![pair("alive", if n333_rules::alive(num(b, "stated")?, num(b, "seen")?, num(b, "epoch")?) { "yes" } else { "no" }.into())])
}

/// The estimate from a sample.
pub(crate) fn estimate(b: &Block) -> Out {
    Ok(vec![pair("estimate", n333_rules::estimate(num(b, "held")?, hex64(b, "reach")?, num(b, "present")?).to_string())])
}

/// A table of K around `centre` taking records in order, all signed in `epoch`:
/// the keys it holds (in order of distance) and its reach.
pub(crate) fn admit(b: &Block) -> Out {
    let (limit, epoch) = (num::<usize>(b, "k")?, num::<u64>(b, "epoch")?);
    let mut w = Watch::new(limit, epoch);
    w.set_centre(hex64(b, "centre")?);
    let keys = need(b, "keys")?.split(',').map(|k| u64::from_str_radix(k, 16).map_err(|_| format!("key {k} is not hex"))).collect::<Result<Vec<_>, _>>()?;
    for (i, key) in keys.into_iter().enumerate() {
        if matches!(w.admit(key, epoch, epoch, |_| false), Admit::Room | Admit::Evicted(_)) {
            let mut id = [0u8; 32];
            let (head, _) = id.split_at_mut(8);
            head.copy_from_slice(&(i as u64).to_be_bytes());
            let mut e = Entry::new(Identity(id), epoch, 0);
            e.key = key;
            e.stated = u32::try_from(epoch).map_err(|_| "epoch too large")?;
            w.insert(e, true);
        }
    }
    let centre = w.centre();
    let mut held: Vec<u64> = w.iter().map(|e| e.key).collect();
    held.sort_by_key(|k| k ^ centre);
    let held: Vec<String> = held.iter().map(|k| format!("{k:016x}")).collect();
    Ok(vec![pair("held", held.join(",")), pair("reach", format!("{:016x}", w.reach()))])
}

/// The inputs of the sample reference vectors.
pub(crate) fn samples() -> Vec<Block> {
    let (seed, genesis, r) = (hex(&[0x33; 32]), hex(&[0x51; 32]), hex(&[7u8; 32]));
    let mut out = Vec::new();
    for overlong in ["0", "1"] {
        out.push(block(
            "sample_key",
            &[
                ("seed", seed.clone()),
                ("epoch", "28125001".into()),
                ("addr", "192.0.2.1:3333".into()),
                ("genesis", genesis.clone()),
                ("randomness", r.clone()),
                ("overlong", overlong.into()),
            ],
        ));
    }
    for (stated, epoch) in [(100, 100), (101, 100), (102, 100), (100, 210), (100, 211)] {
        out.push(block("sample_fresh", &[("stated", stated.to_string()), ("epoch", epoch.to_string())]));
    }
    for (stated, seen, epoch) in [(100, 0, 210), (100, 0, 211), (100, 300, 410), (100, 300, 411), (102, 300, 100)] {
        out.push(block("sample_alive", &[("stated", stated.to_string()), ("seen", seen.to_string()), ("epoch", epoch.to_string())]));
    }
    for (held, reach, present) in [
        (101, "0fffffffffffffff", 101),
        (101, "0fffffffffffffff", 50),
        (3000, "00c49ba5e353f7ce", 2700),
        (7, "ffffffffffffffff", 5),
        (0, "0000000000000000", 0),
    ] {
        out.push(block("sample_estimate", &[("held", held.to_string()), ("reach", reach.into()), ("present", present.to_string())]));
    }
    let keys = "8000000000000000,1000000000000000,f000000000000000,0100000000000000,7000000000000000,0010000000000000";
    out.push(block("sample_admit", &[("k", "3".into()), ("epoch", "500".into()), ("centre", "0000000000000000".into()), ("keys", keys.into())]));
    out.push(block("sample_admit", &[("k", "3".into()), ("epoch", "500".into()), ("centre", "f0f0f0f0f0f0f0f0".into()), ("keys", keys.into())]));
    out.push(block("sample_admit", &[("k", "8".into()), ("epoch", "500".into()), ("centre", "0000000000000000".into()), ("keys", keys.into())]));
    out
}
