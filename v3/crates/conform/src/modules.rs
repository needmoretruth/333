//! Vectors of modules (spec `modules.md`): the module link's frames, and a
//! module source's signed manifest.

use crate::compute::{Out, block, need, num, pair};
use crate::text::{Block, hex, unhex32};
use n333_crypto::Seed;
use n333_modkit::Message;
use n333_modkit::frame::{HELLO, SETUP, STATE};
use n333_modkit::key::{SourceKey, sign};
use n333_modkit::manifest::{Manifest, sha256};

/// Every input of `key`, in order.
fn all<'a>(b: &'a Block, key: &'a str) -> impl Iterator<Item = &'a str> + 'a {
    b.inputs.iter().filter(move |(k, _)| k == key).map(|(_, v)| v.as_str())
}

/// A frame of the module link: kind and `line: KEY VALUE` inputs.
pub(crate) fn module_frame(b: &Block) -> Out {
    let mut m = Message::new(num(b, "kind_number")?);
    for line in all(b, "line") {
        let (k, v) = line.split_once(' ').unwrap_or((line, ""));
        m.push(k, v);
    }
    let wire = m.to_bytes();
    let body = wire.get(6..).ok_or("frame shorter than its head")?;
    if Message::from_parts(m.kind, body).as_ref() != Some(&m) {
        return Err("the frame does not read back".into());
    }
    Ok(vec![pair("wire", hex(&wire))])
}

/// A manifest made from `issued` and `file` inputs, signed with `seed` and
/// `randomness`; or the text in `text_hex` as given, to show it is refused.
pub(crate) fn manifest(b: &Block) -> Out {
    if let Some(raw) = b.input("text_hex") {
        let bytes = crate::text::unhex(raw).ok_or("text_hex is not hex")?;
        let read = core::str::from_utf8(&bytes).ok().and_then(Manifest::parse);
        return Ok(vec![pair("parses", u8::from(read.is_some()).to_string())]);
    }
    let mut text = format!("{}\nissued {}\n", n333_modkit::manifest::HEADER, need(b, "issued")?);
    for f in all(b, "file") {
        text.push_str(&format!("file {f}\n"));
    }
    let m = Manifest::parse(&text).ok_or("the manifest does not parse")?;
    if m.text() != text {
        return Err("the manifest does not write back".into());
    }
    let seed = Seed::from_bytes(unhex32(need(b, "seed")?).ok_or("seed is not 32 bytes")?);
    let rand = unhex32(need(b, "randomness")?).ok_or("randomness is not 32 bytes")?;
    let sig = sign(&seed, text.as_bytes(), rand).ok_or("signing failed")?;
    let key = SourceKey::of_seed(&seed);
    let mut changed = text.clone().into_bytes();
    if let Some(last) = changed.iter_mut().rev().nth(1) {
        *last ^= 1;
    }
    Ok(vec![
        pair("text_hex", hex(text.as_bytes())),
        pair("key", key.text()),
        pair("sig_len", sig.len().to_string()),
        pair("sig_sha256", hex(&sha256(&sig))),
        pair("verifies", u8::from(key.verifies(text.as_bytes(), &sig)).to_string()),
        pair("verifies_one_bit_changed", u8::from(key.verifies(&changed, &sig)).to_string()),
    ])
}

/// The inputs of the module vectors.
pub(crate) fn samples() -> Vec<Block> {
    let line = |s: &str| ("line", s.to_string());
    let mut out = vec![
        block(
            "module_frame",
            &[
                ("kind_number", HELLO.to_string()),
                line("module tor"),
                line("version 0.1.0"),
                line("protocol 1"),
                line("provides socks"),
                line("provides onion"),
            ],
        ),
        block(
            "module_frame",
            &[
                ("kind_number", SETUP.to_string()),
                line("home /h/modules/tor"),
                line("node-home /h"),
                line("forward 3333 127.0.0.1:40123"),
                line("bridge obfs4 192.0.2.3:443 AAAA cert=x iat-mode=0"),
            ],
        ),
        block(
            "module_frame",
            &[
                ("kind_number", STATE.to_string()),
                line("ready 1"),
                line("socks 127.0.0.1:9150"),
                line("onion abcdefghijklmnopqrstuvwxyz234567abcdefghijklmnopqrstuv.onion:3333"),
            ],
        ),
        block("module_frame", &[("kind_number", "5".into())]),
    ];
    let (seed, rand) = (hex(&[0x33; 32]), hex(&[0x07; 32]));
    let sha = hex(&sha256(b"333-mod-meet program"));
    out.push(block(
        "manifest",
        &[
            ("seed", seed.clone()),
            ("randomness", rand.clone()),
            ("issued", "1764460800".into()),
            ("file", format!("333-mod-meet 0.1.0 x86_64-linux 20 {sha}")),
            ("file", format!("333-nano 0.1.0 aarch64-macos 20 {sha}")),
        ],
    ));
    out.push(block("manifest", &[("seed", seed), ("randomness", rand), ("issued", "1764460801".into())]));
    out.extend(refused(&sha));
    out
}

/// Manifests read as given: a second issued line, an unknown line, a short
/// hash, a name that is no program, an unknown version and a version 2 line
/// with one digest are refused; a version 2 manifest with three digests is
/// read.
fn refused(sha: &str) -> Vec<Block> {
    let mut out = Vec::new();
    for bad in [
        "333-manifest 1\nissued 1\nissued 2\n".to_string(),
        "333-manifest 1\nissued 1\nnote hi\n".to_string(),
        "333-manifest 1\nissued 1\nfile 333-mod-meet 0.1.0 x86_64-linux 20 00\n".to_string(),
        format!("333-manifest 1\nissued 1\nfile sh 0.1.0 x86_64-linux 20 {sha}\n"),
        "333-manifest 3\nissued 1\n".to_string(),
        format!("333-manifest 2\nissued 1\nfile 333-mod-meet 0.1.0 x86_64-linux 20 {sha}\n"),
        format!("333-manifest 2\nissued 1\nfile 333-mod-meet 0.1.0 x86_64-linux 20 {sha} {sha} {sha}\n"),
    ] {
        out.push(block("manifest", &[("text_hex", hex(bad.as_bytes()))]));
    }
    out
}
