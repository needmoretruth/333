//! The commands that make an identity and end without a node's loop: each
//! must leave a home a node starts from, whatever the running node hands to
//! a thread of its own. A build where `333-nano begin` ended with its first
//! address record nowhere signed said "That file is not 333.txt" and every
//! lab scene stopped at its first step; this fails then. `begin` makes a
//! network only in a build that pins no genesis: `cargo test -p n333-nano
//! --features lab` runs it (the engine's test of a genesis made apart,
//! tests/network.rs, runs in every build).

#![allow(clippy::panic, reason = "a test says what failed by panicking")]

use std::path::{Path, PathBuf};
use std::process::Command;

/// Runs 333-nano in `home` with `args`, offline: no entry source is dialled
/// and nothing is listened on (`--listen` is only stated in the record).
fn nano(home: &Path, args: &[&str]) -> (bool, String) {
    let base = ["--home", &home.to_string_lossy(), "--listen", "10.33.0.1:3333", "--no-default-sources", "--no-nearby", "--no-mainline"];
    let out = Command::new(env!("CARGO_BIN_EXE_333-nano")).args(base).args(args).output();
    // Without the binary there is nothing to test: say so.
    let out = out.unwrap_or_else(|e| panic!("333-nano did not run: {e}"));
    (out.status.success(), format!("{}{}", String::from_utf8_lossy(&out.stdout), String::from_utf8_lossy(&out.stderr)))
}

fn fresh(name: &str) -> PathBuf {
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR")).join(format!("{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    dir
}

#[cfg(feature = "lab")]
#[test]
fn begin_makes_a_network() {
    let scripture = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../site/333.txt");
    let a = fresh("begin");
    let (ok, said) = nano(&a, &["begin", &scripture.to_string_lossy()]);
    assert!(ok && said.contains("Your identity: 3331"), "begin made a network: {said}");
    let (ok, said) = nano(&a, &["begin", &scripture.to_string_lossy()]);
    assert!(!ok && said.contains("already has an identity"), "a second network in one home is refused: {said}");
    let _ = std::fs::remove_dir_all(a);
}

#[test]
fn join_makes_an_identity() {
    let b = fresh("join");
    let (ok, said) = nano(&b, &["join", "3331xva3gh05d89r@10.33.0.1:3333"]);
    assert!(ok && said.contains("Your identity: 3331"), "join made an identity: {said}");
    let (ok, said) = nano(&b, &["join", "3331xva3gh05d89r@10.33.0.1:3333"]);
    assert!(!ok && said.contains("already has an identity"), "a second identity is refused, not made: {said}");
    let _ = std::fs::remove_dir_all(b);
}
