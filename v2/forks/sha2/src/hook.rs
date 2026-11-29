//! Fork addition (n333): a hardware compression hook.
//!
//! A firmware sets the hook once at start with functions that drive the chip's
//! SHA accelerator. Every SHA-256 and SHA-512 user in the program (the n333 hashes
//! and slh-dsa alike) then goes through it, with no change in those crates.
//!
//! The contract a hook keeps: given the eight-word chaining state and whole blocks,
//! either compress every block into `state` exactly as FIPS 180-4 does and return
//! `true`, or leave `state` untouched and return `false`, and the software backend
//! computes instead. A hook may decline at any time (for example while another task
//! holds the accelerator) and must not keep any of the data. The accelerator must
//! accept a chaining state written in, since SLH-DSA resumes from a precomputed
//! midstate on almost every call.

use spin::Once;

/// Hardware compression functions.
#[derive(Clone, Copy, Debug)]
pub struct Hook {
    /// SHA-256 compression, or `false` to leave it to software.
    pub compress256: fn(&mut [u32; 8], &[[u8; 64]]) -> bool,
    /// SHA-512 compression, or `false` to leave it to software.
    pub compress512: fn(&mut [u64; 8], &[[u8; 128]]) -> bool,
}

static HOOK: Once<Hook> = Once::new();

/// Sets the hook. Only the first call takes effect; returns whether this one did.
pub fn set(hook: Hook) -> bool {
    let mut fresh = false;
    HOOK.call_once(|| {
        fresh = true;
        hook
    });
    fresh
}

pub(crate) fn get() -> Option<&'static Hook> {
    HOOK.get()
}
