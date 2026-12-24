//! Modules of 333 v3: what a machine adds to `333-nano` without changing what other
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
//! - [`app`]: the files an installed 333 Standard is made of.
//! - [`copy`]: the signed list of a whole copy of 333, handed on by folder.
//! - [`installed`]: what this home has installed, from which source.
//! - [`link`]: the module's side of the link.
//! - [`bridge`]: Tor bridge lines and their transport programs, for both Tor
//!   modules.
//! - [`way`]: how the node of a home may reach the network: through Tor,
//!   through a VPN, directly, or not at all until its user chooses.
//! - [`update`]: bringing an installed 333 Standard to a newer version.
//! - [`os`]: what differs between Unix and Windows (the local API's address,
//!   private files, program names).

#![forbid(unsafe_code)]
#![cfg_attr(test, allow(clippy::unwrap_used, clippy::expect_used, clippy::indexing_slicing, clippy::panic))]

/// `println!` for a program's answers: a reader that went away (`333-nano status | head -3`)
/// ends nothing. `println!` panics then, and a release aborts and leaves a core dump.
#[macro_export]
macro_rules! outln {
    ($($what:tt)*) => {{
        use ::std::io::Write as _;
        let _ = ::std::writeln!(::std::io::stdout(), $($what)*);
    }};
}

/// `print!` in the way of [`outln!`].
#[macro_export]
macro_rules! out {
    ($($what:tt)*) => {{
        use ::std::io::Write as _;
        let mut o = ::std::io::stdout();
        let _ = ::std::write!(o, $($what)*).and_then(|()| o.flush());
    }};
}

/// `eprintln!` in the way of [`outln!`].
#[macro_export]
macro_rules! errln {
    ($($what:tt)*) => {{
        use ::std::io::Write as _;
        let _ = ::std::writeln!(::std::io::stderr(), $($what)*);
    }};
}

/// `eprint!` in the way of [`outln!`].
#[macro_export]
macro_rules! err {
    ($($what:tt)*) => {{
        use ::std::io::Write as _;
        let _ = ::std::write!(::std::io::stderr(), $($what)*);
    }};
}

pub mod app;
pub mod bridge;
pub mod circuits;
pub mod copy;
pub mod frame;
pub mod installed;
pub mod kept;
pub mod key;
pub mod keyset;
pub mod link;
pub mod manifest;
pub mod os;
pub mod ports;
pub mod update;
pub mod way;

pub use frame::Message;
pub use installed::{Installed, Registry};
pub use key::SourceKey;
pub use link::Link;
pub use manifest::{Entry, Manifest};
pub use way::{Way, way};

/// FROZEN: the prefix of every module program's name; the node runs
/// `333-mod-<name>` and nothing else.
pub const PROGRAM_PREFIX: &str = "333-mod-";

/// The variable a module run as a command finds the node's own program in, and
/// the one with its version: 333-mod-share hands that very program on.
pub const NANO: &str = "N333_NANO";
/// See [`NANO`].
pub const NANO_VERSION: &str = "N333_NANO_VERSION";

/// The modules that carry the node's connections (Tor mode, design 11.2). A node
/// with one of them installed connects only through it, from its first start.
pub const TRANSPORTS: [&str; 2] = ["tor", "arti"];

/// The Setup key that names the node's VPN proxy (`IP:PORT`, SOCKS5) under the
/// VPN lock: a module reaches outside through it alone, names included
/// (`socks5h`), and while the VPN is off the proxy refuses, so nothing of the
/// module leaves. A node held back until its user chooses ([`Way::Held`]) gives
/// its modules the same key, with a proxy that refuses everything, so a module
/// made before [`way`] keeps still too.
pub const VPN_PROXY: &str = "vpn-proxy";

/// The official source (program default): the files of the latest release.
pub const OFFICIAL_URL: &str = "https://github.com/needmoretruth/333/releases/latest/download";

/// The official source key, `333key:1:<hex>`: the key the manifest of every
/// release is signed with. Its seed never reaches GitHub: the release workflow
/// builds the files, and the manifest listing them is signed afterwards on the
/// maintainer's machine, so taking over the repository or a workflow can replace
/// a download but cannot sign an update that an installed node accepts. A build
/// that sets this to `None` trusts only the sources its user adds.
pub const OFFICIAL_KEY: Option<&str> = Some(
    // secret-scan: allow a public key, printed in every copy of the program
    "333key:1:f4a30820f153915d91a12269a8de9d8361f1d201c5cb1d339ccbf3d7437de5e1b4bba240a632c3d14c4c8add2c0e06cedfcf01c0388b03701b8ecac3ea1e68c4",
);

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

    #[test]
    fn the_official_key_reads() {
        let key = OFFICIAL_KEY.and_then(SourceKey::parse).expect("the official key is a source key");
        assert_eq!(key.scheme, 1);
        assert_eq!(key.short(), "f4a30820f153915d");
    }
}
