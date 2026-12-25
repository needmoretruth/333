//! What goes between a computer that never meets a network and one that does
//! (spec/offline.md): the prayers made ahead ([`kit`]), a signature on any file
//! ([`signature`]), and what the backup is asked to sign ([`ask`]).
//!
//! No file, clock or randomness here: `333-mod-offline` gives them, and the site's
//! tab, which makes a Worker's kit with the same code.

#![no_std]
#![forbid(unsafe_code)]
#![cfg_attr(test, allow(clippy::unwrap_used, clippy::expect_used, clippy::indexing_slicing, clippy::panic))]

extern crate alloc;

pub mod ask;
pub mod kit;
pub mod signature;

/// Why bytes are not what they were taken for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Fault {
    /// They do not start as this kind of file does.
    Other,
    /// A version this build does not read: a newer 333 made it.
    Newer,
    /// Cut off or damaged.
    Broken,
    /// Whole, but what it says is not signed by the name it says.
    Forged,
}

/// The bytes after `magic` and its version, when `bytes` are of version `version`.
fn body<'a>(bytes: &'a [u8], magic: &[u8], version: u8) -> Result<&'a [u8], Fault> {
    let rest = bytes.strip_prefix(magic).ok_or(Fault::Other)?;
    match rest.split_first() {
        Some((v, body)) if *v == version => Ok(body),
        Some(_) => Err(Fault::Newer),
        None => Err(Fault::Broken),
    }
}
