//! Vectors of tags (spec/stable.md 11): the tag's bytes, its MAC, the Tag and
//! Tags frames, and the digest of each list version. Computed here from the
//! spec's words (varints and frames written by hand, the lists read from their
//! files by this file's own reader), then compared with what `n333-msg` makes,
//! so a vector that passes here also holds for the engine.

use crate::compute::{Out, b32, block, need, num, pair};
use crate::text::{Block, hex};
use n333_crypto::{domain, hash};
use n333_msg::{Said, Tag, Tagged, Tags, Told, tag_mac};
use n333_wire::{Frame, Identity, Kind};

/// The list files, as the spec publishes them.
const PLACES: &str = include_str!("../../../spec/lists/places.txt");
const WORDS: &str = include_str!("../../../spec/lists/words.txt");

/// A postcard varint (LEB128).
fn varint(mut n: u64, out: &mut Vec<u8>) {
    while n >= 0x80 {
        out.push(u8::try_from(n & 0x7f).unwrap_or(0) | 0x80);
        n >>= 7;
    }
    out.push(u8::try_from(n).unwrap_or(0));
}

/// A tag's bytes: place, then 0 or 1 and the number, then word.
fn tag_bytes(place: u32, number: Option<u32>, word: u32) -> Vec<u8> {
    let mut out = Vec::new();
    varint(u64::from(place), &mut out);
    match number {
        None => out.push(0),
        Some(n) => {
            out.push(1);
            varint(u64::from(n), &mut out);
        }
    }
    varint(u64::from(word), &mut out);
    out
}

/// A frame: length (4 bytes BE, of kind and body), kind (2 bytes BE), body.
fn frame(kind: u16, body: &[u8]) -> Vec<u8> {
    let mut out = u32::try_from(body.len() + 2).unwrap_or(u32::MAX).to_be_bytes().to_vec();
    out.extend_from_slice(&kind.to_be_bytes());
    out.extend_from_slice(body);
    out
}

/// A tag of `epoch` keyed by the chain value `next` of the epoch after it,
/// with the Tag frame that pushes it and a Tags frame answering at `at`.
pub(crate) fn tag(b: &Block) -> Out {
    let (place, word, epoch, at): (u32, u32, u64, u32) = (num(b, "place")?, num(b, "word")?, num(b, "epoch")?, num(b, "at")?);
    let number: Option<u32> = match need(b, "number")? {
        "-" => None,
        n => Some(n.parse().map_err(|_| "input number is not a number")?),
    };
    let (next, identity) = (b32(b, "next")?, b32(b, "identity")?);
    let bytes = tag_bytes(place, number, word);
    let mut keyed = next.to_vec();
    keyed.extend_from_slice(&identity);
    keyed.extend_from_slice(&epoch.to_be_bytes());
    keyed.extend_from_slice(&bytes);
    let digest = hash(b"333.v2.tag", &keyed);
    let mac: [u8; 8] = digest.first_chunk::<8>().copied().ok_or("short digest")?;
    let said = [&bytes[..], &mac[..]].concat();
    let mut tagged = identity.to_vec();
    varint(epoch, &mut tagged);
    tagged.extend_from_slice(&said);
    let mut tags = Vec::new();
    varint(epoch, &mut tags);
    varint(1, &mut tags);
    varint(u64::from(at), &mut tags);
    tags.extend_from_slice(&said);
    let (tagged, tags) = (frame(28, &tagged), frame(29, &tags));

    // The same through n333-msg, which the engine uses.
    let t = Tag { place, number, word };
    let id = Identity(identity);
    let msg_said = Said { tag: t, mac: tag_mac(&next, &id, epoch, &t) };
    let msg_tagged = Frame::of(Kind::Tag.number(), &Tagged { identity: id, epoch, said: msg_said }).to_bytes();
    let msg_tags = Frame::of(Kind::Tags.number(), &Tags { epoch, told: vec![Told { at, said: msg_said }] }).to_bytes();
    if (msg_said.mac, msg_tagged.as_slice(), msg_tags.as_slice()) != (mac, tagged.as_slice(), tags.as_slice()) || domain::TAG != b"333.v2.tag" {
        return Err("n333-msg makes other bytes than the spec's words".into());
    }
    Ok(vec![pair("tag", hex(&bytes)), pair("mac", hex(&mac)), pair("tagged", hex(&tagged)), pair("tags", hex(&tags))])
}

/// The entries of a list file up to `version`: `(id, code)`, checked to count
/// up from 1 with no gap.
fn entries(text: &str, version: u16) -> Result<Vec<(u32, &str)>, String> {
    let (mut at, mut out) = (0u16, Vec::new());
    for line in text.lines().filter(|l| !l.trim().is_empty() && !l.starts_with('#')) {
        if let Some(v) = line.strip_prefix("version ") {
            at = v.trim().parse().map_err(|_| format!("bad version line {line}"))?;
            continue;
        }
        let mut f = line.split('\t');
        let id: u32 = f.next().and_then(|i| i.parse().ok()).ok_or_else(|| format!("bad line {line}"))?;
        let code = f.next().ok_or_else(|| format!("bad line {line}"))?;
        if usize::try_from(id).ok() != Some(out.len() + 1) {
            return Err(format!("id {id} out of order"));
        }
        if at <= version {
            out.push((id, code));
        }
    }
    Ok(out)
}

/// A list version's entry count and digest: `H("333.v2.list", "<id> <code>\n"...)`.
pub(crate) fn list(b: &Block) -> Out {
    let text = match need(b, "list")? {
        "places" => PLACES,
        "words" => WORDS,
        other => return Err(format!("no list {other}")),
    };
    let e = entries(text, num(b, "version")?)?;
    let canonical: String = e.iter().map(|(id, code)| format!("{id} {code}\n")).collect();
    Ok(vec![pair("entries", e.len().to_string()), pair("digest", hex(&hash(b"333.v2.list", canonical.as_bytes())))])
}

/// The inputs of the tag vectors.
pub(crate) fn samples() -> Vec<Block> {
    let (next, identity) = (hex(&[0x5a; 32]), hex(&[0x33; 32]));
    let t = |place: &str, number: &str, word: &str, epoch: &str, at: &str| {
        let inputs = [
            ("place", place.to_string()),
            ("number", number.to_string()),
            ("word", word.to_string()),
            ("next", next.clone()),
            ("identity", identity.clone()),
            ("epoch", epoch.to_string()),
            ("at", at.to_string()),
        ];
        block("tag", &inputs)
    };
    vec![
        // China 3 and Truth; a number alone, past one varint byte; the largest
        // number with a place and a word past one byte; nothing said.
        t("48", "3", "2", "88861", "0"),
        t("0", "1000", "0", "88861", "200"),
        t("356", "1000000000", "200", "4294967296", "1"),
        t("0", "-", "0", "1", "0"),
        block("tag_list", &[("list", "places".into()), ("version", "1".into())]),
        block("tag_list", &[("list", "words".into()), ("version", "1".into())]),
    ]
}
