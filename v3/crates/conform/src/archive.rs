//! Vectors of archives (spec `archive.md`): serving recent records (the request,
//! the answer, runs of epochs, the offer in an address record, the proof of an
//! asker's identity, snapshot parts over 333, a kept window asked for) and an archive's
//! formats (a window file, whole and half, the record chain's column and head,
//! the snapshot manifest). The archive formats are written here from the spec
//! alone, apart from the archive module, which checks the same vectors.

use crate::compute::{Out, b32, block, need, num, pair, sample_document};
use crate::text::{Block, hex};
use n333_crypto::{Family, Seed, domain, hash};
use n333_msg::{Address, History, Observed, Offer, Part, Prove, Recent, Seen, Take, bound, epochs_of, prove_body, runs, seal};
use n333_wire::{CAP_HISTORY, CAP_RECENT, CAP_SNAPSHOT, Frame, Identity, Kind, encode};
use serde::Serialize;

/// Numbers from a comma list (`-` for none).
fn numbers<T: core::str::FromStr>(v: &str, what: &str) -> Result<Vec<T>, String> {
    if v == "-" {
        return Ok(Vec::new());
    }
    v.split(',').map(|x| x.parse().map_err(|_| format!("{what}: {x} is not a number"))).collect()
}

fn list<T: core::str::FromStr>(b: &Block, key: &str) -> Result<Vec<T>, String> {
    numbers(need(b, key)?, key)
}

fn join<T: ToString>(v: &[T]) -> String {
    if v.is_empty() { "-".into() } else { v.iter().map(ToString::to_string).collect::<Vec<_>>().join(",") }
}

/// A Recent frame.
pub(crate) fn recent(b: &Block) -> Out {
    let after = match need(b, "after")? {
        "-" => None,
        _ => Some(Identity(b32(b, "after")?)),
    };
    let r = Recent { after, most: num(b, "most")?, documents: need(b, "documents")? == "1" };
    Ok(vec![pair("wire", hex(&Frame::of(Kind::Recent.number(), &r).to_bytes()))])
}

/// A History frame: one kept window (spec `archive.md` section 1.1).
pub(crate) fn history(b: &Block) -> Out {
    let after = match need(b, "after")? {
        "-" => None,
        _ => Some(Identity(b32(b, "after")?)),
    };
    let h = History { window: num(b, "window")?, after, most: num(b, "most")?, documents: need(b, "documents")? == "1" };
    Ok(vec![pair("wire", hex(&Frame::of(Kind::History.number(), &h).to_bytes()))])
}

/// An Observed frame with one identity seen.
pub(crate) fn observed(b: &Block) -> Out {
    let value = match need(b, "value_epoch")? {
        "-" => None,
        e => Some((e.parse().map_err(|_| "value_epoch is not a number")?, b32(b, "value")?)),
    };
    let seen = Seen {
        identity: Identity(b32(b, "identity")?),
        first_seen: num(b, "first_seen")?,
        since: num(b, "since")?,
        rule: num(b, "rule")?,
        present: list(b, "present")?,
        value,
        document: None,
        proof: None,
    };
    let o = Observed { refused: num(b, "refused")?, closed: num(b, "closed")?, ran: list(b, "ran")?, seen: vec![seen], more: need(b, "more")? == "1" };
    Ok(vec![pair("wire", hex(&Frame::of(Kind::Observed.number(), &o).to_bytes()))])
}

/// Epochs present to runs, and runs back to epochs (or `refused` when not canonical).
pub(crate) fn runs_of(b: &Block) -> Out {
    let closed: u64 = num(b, "closed")?;
    if b.input("runs").is_some() {
        let back = epochs_of(&list::<u16>(b, "runs")?, closed);
        return Ok(vec![pair("epochs", back.map_or_else(|| "refused".into(), |e| join(&e)))]);
    }
    let epochs: Vec<u64> = list(b, "epochs")?;
    Ok(vec![pair("runs", join(&runs(|e| epochs.contains(&e), closed)))])
}

/// An address record offering recent records with `epochs` held.
pub(crate) fn offer(b: &Block) -> Out {
    let seed = Seed::from_bytes(b32(b, "seed")?);
    let doc = sample_document(&seed);
    let mut offers = vec![Offer { cap: CAP_RECENT, epochs: num(b, "epochs")? }];
    if let Some(s) = b.input("snapshot") {
        offers.push(Offer { cap: CAP_SNAPSHOT, epochs: s.parse().map_err(|_| "snapshot is not a number")? });
    }
    if let Some(s) = b.input("history") {
        offers.push(Offer { cap: CAP_HISTORY, epochs: s.parse().map_err(|_| "history is not a number")? });
    }
    let a = Address {
        rule: 1,
        epoch: num(b, "epoch")?,
        inception: doc.to_bytes().to_vec(),
        addr: Some(need(b, "addr")?.to_string()),
        key: None,
        only: false,
        offers,
    };
    let genesis = Identity(b32(b, "genesis")?);
    let key = n333_crypto::SecretKey::derive(&seed, 0);
    let r = b32(b, "randomness")?;
    let dom = bound(domain::REC_ADDR, &genesis);
    let signed = seal(&a, |body| (1, n333_crypto::sign(&key, &dom, body, r).map(|s| s.0.to_vec()).unwrap_or_default()));
    Ok(vec![pair("body", hex(&signed.body)), pair("record_sha256", hex(&hash(b"", &encode(&signed))))])
}

/// An asker's proof to the server `server` in `epoch`, by the identity of `seed`.
pub(crate) fn prove(b: &Block) -> Out {
    let (seed, genesis, epoch) = (Seed::from_bytes(b32(b, "seed")?), Identity(b32(b, "genesis")?), num(b, "epoch")?);
    let key = n333_crypto::SecretKey::derive(&seed, 0);
    let (dom, body) = (bound(domain::SERVE_PROVE, &genesis), prove_body(&Identity(b32(b, "server")?), epoch));
    let signature = n333_crypto::sign(&key, &dom, &body, b32(b, "randomness")?).map_err(|_| "could not sign")?.0.to_vec();
    let frame = Frame::of(Kind::Prove.number(), &Prove { epoch, scheme: 1, signature });
    Ok(vec![pair("signed_domain", hex(&dom)), pair("body", hex(&body)), pair("wire_sha256", hex(&hash(b"", &frame.to_bytes())))])
}

/// A Take frame.
pub(crate) fn take(b: &Block) -> Out {
    let t = Take { name: need(b, "name")?.to_string(), offset: num(b, "offset")? };
    Ok(vec![pair("wire", hex(&Frame::of(Kind::Take.number(), &t).to_bytes()))])
}

/// A Part frame.
pub(crate) fn part(b: &Block) -> Out {
    let raw = need(b, "bytes")?;
    let bytes = if raw == "-" { Vec::new() } else { crate::text::unhex(raw).ok_or("bytes is not hex")? };
    let p = Part { refused: num(b, "refused")?, total: num(b, "total")?, bytes };
    Ok(vec![pair("wire", hex(&Frame::of(Kind::Part.number(), &p).to_bytes()))])
}

/// The column of an epoch: identities `present` of `ids`.
pub(crate) fn column(b: &Block) -> Out {
    let (epoch, ids): (u64, u32) = (num(b, "epoch")?, num(b, "ids")?);
    let mut map = vec![0u8; (ids as usize).div_ceil(8)];
    for i in list::<u32>(b, "present")? {
        let byte = map.get_mut((i / 8) as usize).ok_or("present beyond ids")?;
        *byte |= 1 << (i % 8);
    }
    Ok(vec![pair("column", hex(&Family::both(domain::ARCHIVE_COLUMN, &[&epoch.to_be_bytes(), &ids.to_be_bytes(), &map])))])
}

/// The head after `prev`.
pub(crate) fn head(b: &Block) -> Out {
    let (epoch, estimate): (u64, u64) = (num(b, "epoch")?, num(b, "estimate")?);
    let h = Family::both(domain::ARCHIVE_HEAD, &[&b32(b, "prev")?, &epoch.to_be_bytes(), &b32(b, "column")?, &estimate.to_be_bytes()]);
    Ok(vec![pair("head", hex(&h))])
}

/// One view of a whole row: sources, present runs, watched runs.
type OnView = (Vec<u16>, Vec<u16>, Vec<u16>);

#[derive(Serialize)]
struct OnFile {
    window: u64,
    rows: Vec<(u32, Vec<OnView>)>,
}

#[derive(Serialize)]
enum Summary {
    Runs(Vec<u16>),
    Count(u16),
}

/// One view of a half row: sources and the summary.
type HalfView = (Vec<u16>, Summary);

#[derive(Serialize)]
struct HalfFile {
    window: u64,
    rows: Vec<(u32, Vec<HalfView>)>,
}

/// A window file from `row` inputs `INDEX SOURCES PRESENT WATCHED` (comma
/// lists; PRESENT and WATCHED as runs): the whole file and the half one.
pub(crate) fn window(b: &Block) -> Out {
    let w: u64 = num(b, "window")?;
    let (mut on, mut half, mut next) = (Vec::new(), Vec::new(), 0u32);
    for row in b.inputs.iter().filter(|(k, _)| k == "row").map(|(_, v)| v) {
        let parts: Vec<&str> = row.split(' ').collect();
        let [index, sources, present, watched] = parts[..] else { return Err(format!("row {row}: four parts")) };
        let index: u32 = index.parse().map_err(|_| "row index")?;
        let (sources, present, watched) = (numbers::<u16>(sources, "sources")?, numbers::<u16>(present, "present")?, numbers::<u16>(watched, "watched")?);
        let gap = index.checked_sub(next).ok_or("rows not in order")?;
        next = index + 1;
        let changes = match present.first() {
            None => 0,
            Some(0) => present.len().saturating_sub(2),
            Some(_) => present.len() - 1,
        };
        let count: u16 = present.iter().skip(1).step_by(2).sum();
        let summary = if changes <= 8 { Summary::Runs(present.clone()) } else { Summary::Count(count) };
        on.push((gap, vec![(sources.clone(), present, watched)]));
        half.push((gap, vec![(sources, summary)]));
    }
    Ok(vec![pair("on_body", hex(&encode(&OnFile { window: w, rows: on }))), pair("half_body", hex(&encode(&HalfFile { window: w, rows: half })))])
}

/// A manifest's file line: name, bytes, SHA-256, SHA3-256, BLAKE2s-256.
type FileLine = (String, u64, [u8; 32], [u8; 32], [u8; 32]);

#[derive(Serialize)]
struct Manifest {
    net: u32,
    genesis: Identity,
    archiver: Vec<u8>,
    epoch: u64,
    files: Vec<FileLine>,
}

/// A snapshot manifest of `file` inputs `NAME BYTES SHA256 SHA3 BLAKE2S`, by
/// the archiver of `seed`.
pub(crate) fn manifest(b: &Block) -> Out {
    let mut files = Vec::new();
    for f in b.inputs.iter().filter(|(k, _)| k == "file").map(|(_, v)| v) {
        let parts: Vec<&str> = f.split(' ').collect();
        let [name, bytes, sha, sha3, blake] = parts[..] else { return Err(format!("file {f}: five parts")) };
        let d = |h: &str| crate::text::unhex32(h).ok_or("a file digest is not 32 bytes");
        files.push((name.to_string(), bytes.parse().map_err(|_| "file bytes")?, d(sha)?, d(sha3)?, d(blake)?));
    }
    let genesis = Identity(b32(b, "genesis")?);
    let doc = sample_document(&Seed::from_bytes(b32(b, "seed")?));
    let m = Manifest { net: num(b, "net")?, genesis, archiver: doc.to_bytes().to_vec(), epoch: num(b, "epoch")?, files };
    Ok(vec![pair("signed_domain", hex(&bound(domain::ARCHIVE_SIGN_SNAPSHOT, &genesis))), pair("body", hex(&encode(&m)))])
}

/// The inputs of the archive reference vectors: serving, then the formats.
pub(crate) fn samples() -> Vec<Block> {
    let mut out = serving_samples();
    out.extend(history_samples());
    out.extend(format_samples());
    out
}

/// The serving request and answer, runs and the offer.
fn serving_samples() -> Vec<Block> {
    let (id, genesis, seed, r) = (hex(&[0x44; 32]), hex(&[0x51; 32]), hex(&[0x33; 32]), hex(&[7u8; 32]));
    let mut out = vec![
        block("archive_recent", &[("after", "-".into()), ("most", "256".into()), ("documents", "0".into())]),
        block("archive_recent", &[("after", id.clone()), ("most", "100".into()), ("documents", "1".into())]),
    ];
    let seen = |refused: &str, value_epoch: &str| {
        block(
            "archive_observed",
            &[
                ("refused", refused.into()),
                ("closed", "28125100".into()),
                ("ran", "0,333".into()),
                ("identity", id.clone()),
                ("first_seen", "28125001".into()),
                ("since", "28125002".into()),
                ("rule", "1".into()),
                ("present", "232,10,90,1".into()),
                ("value_epoch", value_epoch.into()),
                ("value", hex(&[0x22; 32])),
                ("more", "1".into()),
            ],
        )
    };
    out.push(seen("0", "28125100"));
    out.push(seen("0", "-"));
    out.push(block("archive_runs", &[("closed", "1000".into()), ("epochs", "700,701,702,999,1000".into())]));
    out.push(block("archive_runs", &[("closed", "1000".into()), ("epochs", "-".into())]));
    out.push(block("archive_runs", &[("closed", "100".into()), ("epochs", "0,1,2".into())]));
    for runs in ["32,10,190,1,99,1", "0,333", "0,334", "5,0,3", "5,3,1"] {
        out.push(block("archive_runs", &[("closed", "1000".into()), ("runs", runs.into())]));
    }
    out.push(block(
        "archive_offer",
        &[
            ("seed", seed.clone()),
            ("epoch", "28125001".into()),
            ("addr", "192.0.2.1:3333".into()),
            ("genesis", genesis.clone()),
            ("epochs", "333".into()),
            ("snapshot", "4000".into()),
            ("randomness", r.clone()),
        ],
    ));
    out.push(block("serve_prove", &[("seed", seed), ("genesis", genesis), ("server", hex(&[0x66; 32])), ("epoch", "28125001".into()), ("randomness", r)]));
    out.push(block("serve_take", &[("name", "manifest".into()), ("offset", "0".into())]));
    out.push(block("serve_take", &[("name", "on-84458.zst".into()), ("offset", "61440".into())]));
    out.push(block("serve_part", &[("refused", "0".into()), ("total", "70000".into()), ("bytes", "33333301".into())]));
    out.push(block("serve_part", &[("refused", "6".into()), ("total", "0".into()), ("bytes", "-".into())]));
    out
}

/// Keeping past windows: a kept window's answer, History, and the offer.
fn history_samples() -> Vec<Block> {
    let (id, genesis, seed, r) = (hex(&[0x44; 32]), hex(&[0x51; 32]), hex(&[0x33; 32]), hex(&[7u8; 32]));
    // A kept window's answer (History): closed is the window's last epoch, no value.
    vec![
        block(
            "archive_observed",
            &[
                ("refused", "0".into()),
                ("closed", "28125179".into()),
                ("ran", "0,333".into()),
                ("identity", id.clone()),
                ("first_seen", "28124900".into()),
                ("since", "28124901".into()),
                ("rule", "1".into()),
                ("present", "0,200,13,120".into()),
                ("value_epoch", "-".into()),
                ("value", hex(&[0x22; 32])),
                ("more", "0".into()),
            ],
        ),
        block("serve_history", &[("window", "84459".into()), ("after", "-".into()), ("most", "256".into()), ("documents", "0".into())]),
        block("serve_history", &[("window", "84459".into()), ("after", id), ("most", "100".into()), ("documents", "1".into())]),
        block(
            "archive_offer",
            &[
                ("seed", seed),
                ("epoch", "28125001".into()),
                ("addr", "192.0.2.1:3333".into()),
                ("genesis", genesis),
                ("epochs", "333".into()),
                ("history", "1332".into()),
                ("randomness", r),
            ],
        ),
    ]
}

/// The record chain, a window file and a manifest.
fn format_samples() -> Vec<Block> {
    let (genesis, seed) = (hex(&[0x51; 32]), hex(&[0x33; 32]));
    let mut out = vec![
        block("archive_column", &[("epoch", "28125100".into()), ("ids", "10".into()), ("present", "0,3,9".into())]),
        block("archive_column", &[("epoch", "28125101".into()), ("ids", "0".into()), ("present", "-".into())]),
    ];
    let column = "6f9f2c0b0a7b1e3b6d1c2a99c7e1d1a5a6e5f6d7c8b9a0b1c2d3e4f5a6b7c8d9";
    out.push(block("archive_head", &[("prev", hex(&[0; 32])), ("epoch", "28125100".into()), ("column", column.into()), ("estimate", "1000".into())]));
    out.push(block("archive_head", &[("prev", hex(&[0x99; 32])), ("epoch", "28125101".into()), ("column", column.into()), ("estimate", u64::MAX.to_string())]));
    let mut w = block("archive_window", &[("window", "84459".into())]);
    for row in ["0 0,1,2 0,333 0,333", "1 0,1,2 0,1,1,1,1,1,1,1,1,1,1,1 0,333", "5 2 100,233 0,333"] {
        w.inputs.push(("row".into(), row.into()));
    }
    out.push(w);
    let mut m = block("archive_manifest", &[("net", "19980".into()), ("genesis", genesis), ("seed", seed), ("epoch", "28125100".into())]);
    for f in [
        format!("on-84458.zst 1234 {} {} {}", hex(&[1; 32]), hex(&[3; 32]), hex(&[5; 32])),
        format!("chain.zst 99 {} {} {}", hex(&[2; 32]), hex(&[4; 32]), hex(&[6; 32])),
    ] {
        m.inputs.push(("file".into(), f));
    }
    out.push(m);
    out
}
