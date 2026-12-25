//! `n333-conform`: the conformance runner of the 333 v3 spec.
//!
//! `n333-conform check <file>` recomputes every vector of a vector file from its
//! inputs and compares the outputs; another implementation passes when it computes
//! the same outputs from the same file. `n333-conform write <file>` writes the
//! reference vectors from this implementation (done once per spec version; the file
//! is then frozen with the version). `write-entry` writes the vectors of entering
//! the network (`spec/entry.md`), `write-modules` those of modules
//! (`spec/modules.md`), `write-sample` those of judging the network from a
//! sample (`spec/sample.md`), `write-archive` those of archives and serving
//! recent records (`spec/archive.md`), `write-nodes` those of one identity's
//! many nodes and the official counts (`spec/stable.md` 4.2 and 8),
//! `write-tags` those of tags and their lists (`spec/stable.md` 11),
//! `write-bridge` those of bridges, suites and crossings (`spec/stable.md` 12),
//! `write-messages` those of messages (`spec/messages.md`), `write-offline` those of
//! files that go by hand (`spec/offline.md`).

#![allow(clippy::print_stdout, clippy::print_stderr, reason = "a tool of this repository, not a program people run")]
#![forbid(unsafe_code)]

mod archive;
mod bridge;
mod compute;
mod entry;
mod messages;
mod modules;
mod network;
mod nodes;
mod offline;
mod rotation;
mod sample;
mod seal;
mod tags;
mod text;

use std::process::ExitCode;
use text::{Block, as_map};

const HEADER: &str = "333 v3 test vectors, spec version 1.\n\
Format: blocks separated by blank lines; `key: value`; hex for bytes.\n\
Inputs come before the line `out:`, expected outputs after it.\n\
Check an implementation with: n333-conform check <this file>";

fn check(path: &str) -> Result<usize, String> {
    let file = std::fs::read_to_string(path).map_err(|e| format!("{path}: {e}"))?;
    let blocks = text::parse(&file);
    let mut failures = Vec::new();
    for (n, b) in blocks.iter().enumerate() {
        match compute::compute(b) {
            Ok(got) => {
                let (want, got) = (as_map(&b.outputs), as_map(&got));
                for (k, v) in &want {
                    if got.get(k) != Some(v) {
                        failures.push(format!("vector {n} ({}): {k} differs", b.kind));
                    }
                }
            }
            Err(e) => failures.push(format!("vector {n} ({}): {e}", b.kind)),
        }
    }
    if failures.is_empty() { Ok(blocks.len()) } else { Err(failures.join("\n")) }
}

const ENTRY_HEADER: &str = "333 v3 test vectors of entering the network (spec/entry.md).\n\
Format: blocks separated by blank lines; `key: value`; hex for bytes.\n\
Inputs come before the line `out:`, expected outputs after it.\n\
Check an implementation with: n333-conform check <this file>";

const MODULES_HEADER: &str = "333 v3 test vectors of modules (spec/modules.md).\n\
Format: blocks separated by blank lines; `key: value`; hex for bytes.\n\
Inputs come before the line `out:`, expected outputs after it.\n\
Check an implementation with: n333-conform check <this file>";

const SAMPLE_HEADER: &str = "333 v3 test vectors of judging the network from a sample (spec/sample.md).\n\
Format: blocks separated by blank lines; `key: value`; hex for bytes.\n\
Inputs come before the line `out:`, expected outputs after it.\n\
Check an implementation with: n333-conform check <this file>";

const NODES_HEADER: &str = "333 v3 test vectors of one identity's nodes and the official counts (spec/stable.md 4.2, 8; counts version 1).\n\
Format: blocks separated by blank lines; `key: value`; hex for bytes.\n\
Inputs come before the line `out:`, expected outputs after it.\n\
Check an implementation with: n333-conform check <this file>";

const ARCHIVE_HEADER: &str = "333 v3 test vectors of archives and serving recent records (spec/archive.md).\n\
Format: blocks separated by blank lines; `key: value`; hex for bytes.\n\
Inputs come before the line `out:`, expected outputs after it.\n\
Check an implementation with: n333-conform check <this file>";

const TAGS_HEADER: &str = "333 v3 test vectors of tags and their lists (spec/stable.md 11).
Format: blocks separated by blank lines; `key: value`; hex for bytes.
Inputs come before the line `out:`, expected outputs after it.
Check an implementation with: n333-conform check <this file>";

const BRIDGE_HEADER: &str = "333 v3 test vectors of bridges, suites, crossings and recoveries (spec/stable.md 12; bridges version 1).
Format: blocks separated by blank lines; `key: value`; hex for bytes.
Inputs come before the line `out:`, expected outputs after it.
Check an implementation with: n333-conform check <this file>";

const MESSAGES_HEADER: &str = "333 v3 test vectors of messages (spec/messages.md; items version 1).
Format: blocks separated by blank lines; `key: value`; hex for bytes; `mark` is what the spec calls kind.
Inputs come before the line `out:`, expected outputs after it.
Check an implementation with: n333-conform check <this file>";

const OFFLINE_HEADER: &str = "333 v3 test vectors of files that go by hand (spec/offline.md; signatures and requests version 1).
Format: blocks separated by blank lines; `key: value`; hex for bytes.
Inputs come before the line `out:`, expected outputs after it.
Check an implementation with: n333-conform check <this file>";

fn write(path: &str, header: &str, mut blocks: Vec<Block>) -> Result<usize, String> {
    for b in &mut blocks {
        b.outputs = compute::compute(b)?;
    }
    std::fs::write(path, text::format(header, &blocks)).map_err(|e| format!("{path}: {e}"))?;
    Ok(blocks.len())
}

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().collect();
    let result = match (args.get(1).map(String::as_str), args.get(2)) {
        (Some("check"), Some(p)) => check(p).map(|n| format!("{n} vectors pass")),
        (Some("write"), Some(p)) => write(p, HEADER, compute::samples()).map(|n| format!("{n} vectors written")),
        (Some("write-entry"), Some(p)) => write(p, ENTRY_HEADER, entry::samples()).map(|n| format!("{n} vectors written")),
        (Some("write-modules"), Some(p)) => write(p, MODULES_HEADER, modules::samples()).map(|n| format!("{n} vectors written")),
        (Some("write-sample"), Some(p)) => write(p, SAMPLE_HEADER, sample::samples()).map(|n| format!("{n} vectors written")),
        (Some("write-archive"), Some(p)) => write(p, ARCHIVE_HEADER, archive::samples()).map(|n| format!("{n} vectors written")),
        (Some("write-nodes"), Some(p)) => write(p, NODES_HEADER, nodes::samples()).map(|n| format!("{n} vectors written")),
        (Some("write-tags"), Some(p)) => write(p, TAGS_HEADER, tags::samples()).map(|n| format!("{n} vectors written")),
        (Some("write-bridge"), Some(p)) => write(p, BRIDGE_HEADER, bridge::samples()).map(|n| format!("{n} vectors written")),
        (Some("write-messages"), Some(p)) => write(p, MESSAGES_HEADER, messages::samples()).map(|n| format!("{n} vectors written")),
        (Some("write-offline"), Some(p)) => write(p, OFFLINE_HEADER, offline::samples()).map(|n| format!("{n} vectors written")),
        _ => {
            Err("usage: n333-conform check|write|write-entry|write-modules|write-sample|write-archive|write-nodes|write-tags|write-bridge|write-messages|write-offline <vector file>".into())
        }
    };
    match result {
        Ok(msg) => {
            println!("{msg}");
            ExitCode::SUCCESS
        }
        Err(e) => {
            println!("{e}");
            ExitCode::FAILURE
        }
    }
}
