//! The archive's formats against the spec's vectors (`spec/vectors/archive.txt`,
//! written by `n333-conform write-archive` from the spec alone): the column, the
//! head, a window file whole and half, and the manifest body.

#![allow(clippy::unwrap_used, clippy::expect_used, clippy::indexing_slicing, clippy::panic)]

use crate::format::{half_file, on_file, runs_bits};
use crate::seal::{column_hash, next_head};
use crate::snapshot::Manifest;
use crate::store::{View, WINDOW};
use n333_wire::{decode, encode};
use std::collections::BTreeMap;

const FILE: &str = include_str!("../../../spec/vectors/archive.txt");

/// Keys and values in the order the file gives them.
type Pairs = Vec<(String, String)>;

/// Blocks as (kind, inputs, outputs), every key in order.
fn blocks() -> Vec<(String, Pairs, Pairs)> {
    let mut out = Vec::new();
    for text in FILE.split("\n\n") {
        let (mut kind, mut ins, mut outs, mut after) = (String::new(), Vec::new(), Vec::new(), false);
        for line in text.lines().filter(|l| !l.starts_with('#')) {
            if line == "out:" {
                after = true;
                continue;
            }
            let Some((k, v)) = line.split_once(": ") else { continue };
            match (k, after) {
                ("kind", _) => kind = v.to_string(),
                (_, false) => ins.push((k.to_string(), v.to_string())),
                (_, true) => outs.push((k.to_string(), v.to_string())),
            }
        }
        if !kind.is_empty() {
            out.push((kind, ins, outs));
        }
    }
    out
}

fn get<'a>(v: &'a [(String, String)], k: &str) -> &'a str {
    v.iter().find(|(x, _)| x == k).map(|(_, v)| v.as_str()).unwrap()
}

fn hex(b: &[u8]) -> String {
    b.iter().map(|x| format!("{x:02x}")).collect()
}

fn unhex(s: &str) -> Vec<u8> {
    (0..s.len()).step_by(2).map(|i| u8::from_str_radix(&s[i..i + 2], 16).unwrap()).collect()
}

fn nums<T: std::str::FromStr>(s: &str) -> Vec<T> {
    if s == "-" { Vec::new() } else { s.split(',').map(|x| x.parse().ok().unwrap()).collect() }
}

#[test]
fn the_formats_match_the_spec_vectors() {
    let mut checked = 0;
    for (kind, ins, outs) in blocks() {
        match kind.as_str() {
            "archive_column" => {
                let (epoch, ids): (u64, u32) = (get(&ins, "epoch").parse().unwrap(), get(&ins, "ids").parse().unwrap());
                let mut rows = BTreeMap::new();
                for i in nums::<u32>(get(&ins, "present")) {
                    let mut v = View::default();
                    v.present[((epoch % WINDOW) / 64) as usize] |= 1 << (epoch % WINDOW % 64);
                    rows.insert(i, vec![v]);
                }
                assert_eq!(hex(&column_hash(epoch, ids, Some(&rows)).0), get(&outs, "column"));
            }
            "archive_head" => {
                let prev: [u8; 32] = unhex(get(&ins, "prev")).try_into().unwrap();
                let column: [u8; 32] = unhex(get(&ins, "column")).try_into().unwrap();
                let h = next_head(&prev, get(&ins, "epoch").parse().unwrap(), &column, get(&ins, "estimate").parse().unwrap());
                assert_eq!(hex(&h), get(&outs, "head"));
            }
            "archive_window" => {
                let w: u64 = get(&ins, "window").parse().unwrap();
                let mut rows = BTreeMap::new();
                for row in ins.iter().filter(|(k, _)| k == "row").map(|(_, v)| v) {
                    let p: Vec<&str> = row.split(' ').collect();
                    let view =
                        View { sources: nums(p[1]), present: runs_bits(&nums::<u16>(p[2]), w).unwrap(), watched: runs_bits(&nums::<u16>(p[3]), w).unwrap() };
                    rows.insert(p[0].parse::<u32>().unwrap(), vec![view]);
                }
                assert_eq!(hex(&encode(&on_file(w, &rows))), get(&outs, "on_body"));
                assert_eq!(hex(&encode(&half_file(w, &rows))), get(&outs, "half_body"));
            }
            "archive_manifest" => {
                let body = unhex(get(&outs, "body"));
                let m: Manifest = decode(&body).unwrap();
                assert_eq!((m.net, m.epoch, m.files.len()), (get(&ins, "net").parse().unwrap(), get(&ins, "epoch").parse().unwrap(), 2));
                assert_eq!(encode(&m), body);
            }
            _ => continue,
        }
        checked += 1;
    }
    assert_eq!(checked, 6, "every archive format vector was checked");
}
