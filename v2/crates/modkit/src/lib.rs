//! Modules of 333 v2: what a machine adds to `333-nano` without changing what other
//! nodes see.
//!
//! A module is a program of its own, `333-mod-<name>`, that `333-nano` starts,
//! watches and starts again. It never loads into the node's process: Rust has no
//! stable plugin interface, loading a shared library needs `unsafe`, and a static
//! musl program cannot load one. So the node's memory stays the same whatever is
//! attached, a module that crashes takes nothing down with it, and each module is
//! updated on its own. Only what changes this machine alone is a module (a Tor
//! transport, a meeting point server, an updater); the rules every node shares and
//! the duties every node does are never modules (design 5.4, decision D-109).
//!
//! This crate holds the two formats of `spec/modules.md` and the code both sides
//! share:
//!
//! - [`frame`]: the link between the node and one module (the module's standard
//!   input and output), frames of `key value` lines.
//! - [`manifest`] and [`key`]: the list of files a module source offers, signed by
//!   the source's key, which every downloaded file is checked against.
//! - [`installed`]: what this home has installed, from which source.
//! - [`link`]: the module's side of the link.
//! - [`bridge`]: Tor bridge lines and their transport programs, for both Tor
//!   modules.
//! - [`os`]: what differs between Unix and Windows (the local API's address,
//!   private files, program names).

#![forbid(unsafe_code)]
#![cfg_attr(test, allow(clippy::unwrap_used, clippy::expect_used, clippy::indexing_slicing, clippy::panic))]

pub mod bridge;
pub mod frame;
pub mod installed;
pub mod key;
pub mod link;
pub mod manifest;
pub mod os;

pub use frame::Message;
pub use installed::{Installed, Registry};
pub use key::SourceKey;
pub use link::Link;
pub use manifest::{Entry, Manifest};

/// FROZEN: the prefix of every module program's name; the node runs
/// `333-mod-<name>` and nothing else.
pub const PROGRAM_PREFIX: &str = "333-mod-";

/// The modules that carry the node's connections (Tor mode, design 11.2). A node
/// with one of them installed connects only through it, from its first start.
pub const TRANSPORTS: [&str; 2] = ["tor", "arti"];

/// The official source (program default): the files of the latest release.
pub const OFFICIAL_URL: &str = "https://github.com/needmoretruth/333/releases/latest/download";

/// The official source key, `333key:1:<hex>`. Owner's choice; none until the
/// release key is made (it is made and kept offline by the owner, never in CI).
/// Until then only sources the user added can install anything.
pub const OFFICIAL_KEY: Option<&str> = None;

/// Whether `name` can be a module name: 1 to 32 of `a-z`, `0-9` and `-`, so it is
/// safe in a file name, a frame key and a URL.
#[must_use]
pub fn valid_name(name: &str) -> bool {
    (1..=32).contains(&name.len()) && name.bytes().all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-') && !name.starts_with('-')
}

/// The target of this build as manifests name it: `<arch>-<os>`, for example
/// `x86_64-linux` (static musl) or `aarch64-macos`.
#[must_use]
pub fn target_here() -> String {
    format!("{}-{}", std::env::consts::ARCH, std::env::consts::OS)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_are_safe_words() {
        assert!(valid_name("tor") && valid_name("mod-2"));
        assert!(!valid_name("") && !valid_name("Tor") && !valid_name("../x") && !valid_name("-x") && !valid_name(&"a".repeat(33)));
        assert!(target_here().contains('-'));
    }
}
