//! The vector file format: plain text another implementation can read without a
//! library.
//!
//! A file is blocks separated by blank lines. Each line of a block is `key: value`;
//! byte strings are lowercase hex, numbers are decimal, text is as is. Lines that
//! start with `#` are comments. The key `kind` names what the block tests; keys the
//! block lists under `out` are the outputs, every other key is an input.

use std::collections::BTreeMap;

/// One vector: its kind, its inputs and its expected outputs, in file order.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct Block {
    pub kind: String,
    pub inputs: Vec<(String, String)>,
    pub outputs: Vec<(String, String)>,
}

impl Block {
    /// An input by key.
    pub(crate) fn input(&self, key: &str) -> Option<&str> {
        self.inputs.iter().find(|(k, _)| k == key).map(|(_, v)| v.as_str())
    }
}

/// Reads a file. Output keys are those after the line `out:`.
pub(crate) fn parse(text: &str) -> Vec<Block> {
    let mut blocks = Vec::new();
    let mut cur = Block::default();
    let mut outputs = false;
    for line in text.lines().chain(core::iter::once("")) {
        let line = line.trim();
        if line.starts_with('#') {
            continue;
        }
        if line.is_empty() {
            if !cur.kind.is_empty() {
                blocks.push(core::mem::take(&mut cur));
            }
            outputs = false;
            continue;
        }
        if line == "out:" {
            outputs = true;
            continue;
        }
        let Some((k, v)) = line.split_once(':') else {
            continue;
        };
        let (k, v) = (k.trim().to_string(), v.trim().to_string());
        if k == "kind" {
            cur.kind = v;
        } else if outputs {
            cur.outputs.push((k, v));
        } else {
            cur.inputs.push((k, v));
        }
    }
    blocks
}

/// Writes blocks in the format `parse` reads.
pub(crate) fn format(header: &str, blocks: &[Block]) -> String {
    let mut s = String::new();
    for l in header.lines() {
        s.push_str("# ");
        s.push_str(l);
        s.push('\n');
    }
    for b in blocks {
        s.push('\n');
        s.push_str(&alloc_line("kind", &b.kind));
        for (k, v) in &b.inputs {
            s.push_str(&alloc_line(k, v));
        }
        s.push_str("out:\n");
        for (k, v) in &b.outputs {
            s.push_str(&alloc_line(k, v));
        }
    }
    s
}

fn alloc_line(k: &str, v: &str) -> String {
    format!("{k}: {v}\n")
}

/// Lowercase hex of bytes.
pub(crate) fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

/// Bytes of lowercase or uppercase hex.
pub(crate) fn unhex(s: &str) -> Option<Vec<u8>> {
    if !s.len().is_multiple_of(2) {
        return None;
    }
    (0..s.len()).step_by(2).map(|i| s.get(i..i + 2).and_then(|p| u8::from_str_radix(p, 16).ok())).collect()
}

/// Thirty-two bytes of hex.
pub(crate) fn unhex32(s: &str) -> Option<[u8; 32]> {
    unhex(s)?.try_into().ok()
}

/// Outputs as a map, for comparison.
pub(crate) fn as_map(pairs: &[(String, String)]) -> BTreeMap<&str, &str> {
    pairs.iter().map(|(k, v)| (k.as_str(), v.as_str())).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn round_trip() {
        let b = Block { kind: "hash".into(), inputs: vec![("domain".into(), "6162".into())], outputs: vec![("digest".into(), "00ff".into())] };
        let text = format("header", core::slice::from_ref(&b));
        assert_eq!(parse(&text), vec![b]);
        assert_eq!(unhex("00ff"), Some(vec![0, 255]));
        assert_eq!(hex(&[0, 255]), "00ff");
    }
}
