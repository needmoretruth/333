//! `n333-check`: the rules of this workspace that the compiler does not enforce.
//!
//! Run from the `v3` directory: `cargo run -p n333-check`. It reads the manifests,
//! the sources, prints each broken rule with its place, and exits
//! with 1 if any rule is broken. Written in Rust with the standard library only, so
//! the check itself adds nothing to trust.

#![allow(clippy::print_stdout, clippy::print_stderr, reason = "a tool of this repository, not a program people run")]
#![forbid(unsafe_code)]

mod deny;
mod egress;
mod files;
mod layers;

use std::path::Path;
use std::process::ExitCode;

fn main() -> ExitCode {
    let root = Path::new(".");
    let mut problems = Vec::new();
    match layers::check(root) {
        Ok(p) => problems.extend(p),
        Err(e) => problems.push(format!("cannot read the manifests: {e}")),
    }
    match files::check(root) {
        Ok(p) => problems.extend(p),
        Err(e) => problems.push(format!("cannot read the sources: {e}")),
    }
    match egress::check(root) {
        Ok(p) => problems.extend(p),
        Err(e) => problems.push(format!("cannot read the runtime's sources: {e}")),
    }
    match deny::check(root) {
        Ok(p) => problems.extend(p),
        Err(e) => problems.push(format!("cannot read Cargo.lock: {e}")),
    }
    if problems.is_empty() {
        println!("check passed: layers, file sizes, no_std, sockets only through egress, what 333-nano must not carry");
        ExitCode::SUCCESS
    } else {
        for p in &problems {
            println!("{p}");
        }
        println!("check failed: {} problems", problems.len());
        ExitCode::FAILURE
    }
}
