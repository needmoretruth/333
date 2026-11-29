//! Dependency direction and the lock file.
//!
//! The workspace has four layers and a dependency only points down (see the root
//! `Cargo.toml`). Inside the pure layer the crates are ordered too, so the protocol
//! has no cycles a later change could slip in. The lock file must hold no crate that
//! builds C or links a system library: every such crate is either named `-sys` or
//! depends on one of the build helpers listed in [`C_BUILDERS`].

use std::fs;
use std::io;
use std::path::Path;

/// The pure crates, each allowed to depend only on those before it.
const PURE: [&str; 9] = ["crypto", "presence", "wire", "dht", "msg", "meet", "rules", "roll", "engine"];
/// The platform crates.
const PLATFORM: [&str; 3] = ["store-fs", "modkit", "run-std"];
/// The assembly crates.
const ASSEMBLY: [&str; 3] = ["nano", "mod-meet", "mod-tor"];
/// The tool crates.
const TOOLS: [&str; 4] = ["check", "conform", "lab", "sign"];

/// Crates that compile C or find system libraries.
const C_BUILDERS: [&str; 5] = ["cc", "cmake", "pkg-config", "bindgen", "vcpkg"];

/// Lock entries that are compiled only for Windows targets (tokio and getrandom
/// declare them there). They are plain Rust declarations of Windows calls; the
/// release measurement confirms with `cargo tree --target` that no C crate is built.
const WINDOWS_ONLY: [&str; 1] = ["windows-sys"];

/// Outside crates a pure crate may use: they build for `no_std`.
const PURE_OUTSIDE: [&str; 5] = ["sha2", "slh-dsa", "postcard", "serde", "zeroize"];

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

/// Every broken direction rule and C crate.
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
    problems.extend(lock_problems(&fs::read_to_string(root.join("Cargo.lock"))?));
    Ok(problems)
}

/// C crates in the lock file.
fn lock_problems(lock: &str) -> Vec<String> {
    let mut out = Vec::new();
    for block in lock.split("[[package]]") {
        let name = block.lines().find_map(|l| l.strip_prefix("name = ")).map(|n| n.trim_matches('"')).unwrap_or_default();
        if (name.ends_with("-sys") && !WINDOWS_ONLY.contains(&name)) || C_BUILDERS.contains(&name) {
            out.push(format!("Cargo.lock: {name} builds C or links a system library"));
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_dependencies_and_finds_c() {
        let m = "[package]\nname = \"x\"\n[dependencies]\nn333-wire.workspace = true\nserde = { version = \"1\" }\n\n[lints]\nworkspace = true\n";
        assert_eq!(dependencies(m), vec!["n333-wire", "serde"]);
        let lock = "[[package]]\nname = \"cc\"\n\n[[package]]\nname = \"sha2\"\n\n[[package]]\nname = \"libz-sys\"\n";
        assert_eq!(lock_problems(lock).len(), 2);
        assert!(rank("crypto") < rank("engine") && rank("engine") < rank("store-fs"));
    }
}
