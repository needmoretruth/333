//! Dependency direction.
//!
//! The workspace has four layers and a dependency only points down (see the root
//! `Cargo.toml`). Inside the pure layer the crates are ordered too, so the protocol
//! has no cycles a later change could slip in. The language of an outside crate is
//! not a rule (only its licence is); what must stay pure Rust for a technical reason
//! is guarded by the `no_std` target build of the pure crates.

use std::fs;
use std::io;
use std::path::Path;

/// The pure crates, each allowed to depend only on those before it (and each
/// `no_std`, which `files` checks).
pub(crate) const PURE: [&str; 12] = ["crypto", "presence", "wire", "seal", "letter", "dht", "msg", "tags", "meet", "rules", "roll", "engine"];
/// The platform crates.
const PLATFORM: [&str; 5] = ["store-fs", "modkit", "run-std", "zero", "offline"];
/// The assembly crates.
const ASSEMBLY: [&str; 5] = ["nano", "mod-meet", "mod-tor", "mod-esp32", "web"];
/// The tool crates.
const TOOLS: [&str; 5] = ["check", "conform", "lab", "notices", "sign"];

/// Outside crates a pure crate may use: they build for `no_std`.
/// sha3, blake2, hbs-lms (with digest 0.10, renamed digest010, and tinyvec for
/// its signatures) are the hash families and one-time bridges a crossing rests
/// on (spec section 12); all four are `#![no_std]` and used without defaults.
/// ed25519-dalek, ml-dsa and argon2 (n333-letter only) are `#![no_std]` too.
const PURE_OUTSIDE: [&str; 14] =
    ["ed25519-dalek", "ml-dsa", "argon2", "sha2", "slh-dsa", "postcard", "serde", "zeroize", "clatter", "sha3", "blake2", "hbs-lms", "digest010", "tinyvec"];

fn rank(dir: &str) -> Option<(u8, usize)> {
    let find = |list: &[&str]| list.iter().position(|c| *c == dir);
    find(&PURE).map(|i| (0, i)).or_else(|| find(&PLATFORM).map(|i| (1, i))).or_else(|| find(&ASSEMBLY).map(|i| (2, i))).or_else(|| find(&TOOLS).map(|i| (3, i)))
}

/// The `n333-*` and outside dependency names of a manifest's `[dependencies]`.
fn dependencies(manifest: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut inside = false;
    for line in manifest.lines() {
        let line = line.trim();
        if line.starts_with('[') {
            inside = line == "[dependencies]";
            continue;
        }
        if inside && let Some((name, _)) = line.split_once(['=', '.']) {
            let name = name.trim();
            if !name.is_empty() && !name.starts_with('#') {
                out.push(name.to_string());
            }
        }
    }
    out
}

/// Every broken direction rule.
pub(crate) fn check(root: &Path) -> io::Result<Vec<String>> {
    let mut problems = Vec::new();
    for entry in fs::read_dir(root.join("crates"))? {
        let entry = entry?;
        let dir = entry.file_name().to_string_lossy().to_string();
        let Some(me) = rank(&dir) else {
            problems.push(format!("crates/{dir}: not in any layer (add it to crates/check/src/layers.rs)"));
            continue;
        };
        let manifest = fs::read_to_string(entry.path().join("Cargo.toml"))?;
        if !manifest.contains("[lints]\nworkspace = true") {
            problems.push(format!("crates/{dir}: does not take the workspace lints (which forbid unsafe)"));
        }
        for dep in dependencies(&manifest) {
            if let Some(inner) = dep.strip_prefix("n333-") {
                match rank(inner) {
                    Some(other) if other < me => {}
                    _ => problems.push(format!("crates/{dir}: depends on {dep}, which is not below it")),
                }
            } else if me.0 == 0 && !PURE_OUTSIDE.contains(&dep.as_str()) {
                problems.push(format!("crates/{dir}: pure crate depends on {dep}, which is not on the no_std list"));
            }
        }
    }
    Ok(problems)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_dependencies_and_ranks_layers() {
        let m = "[package]\nname = \"x\"\n[dependencies]\nn333-wire.workspace = true\nserde = { version = \"1\" }\n\n[lints]\nworkspace = true\n";
        assert_eq!(dependencies(m), vec!["n333-wire", "serde"]);
        assert!(rank("crypto") < rank("engine") && rank("engine") < rank("store-fs"));
    }
}
