//! A broken hash family, for tests: what each path of 333 still holds when one
//! family falls (spec/stable.md 12.6).
//!
//! A test calls [`break_family`]; from then on, in that process, the family's
//! hashes keep 20 bits of their output (a second preimage takes about a million
//! tries, as a real break would make it cheap) and every signature scheme built
//! on it takes [`FORGED`] as a valid signature of anything (a forger signs what
//! it likes). The other families are untouched, so a test shows which records
//! still tell the owner from the forger. Debug builds and the isolated lab's
//! build (feature `lab`) only: a release build has no such switch, and
//! [`is_broken`] is always false there.

use crate::family::Family;
use crate::hash::Digest;

/// What a forger signs with in a broken scheme: verification takes it for any
/// message under any key.
pub const FORGED: &[u8] = b"333.forged";

#[cfg(any(debug_assertions, feature = "lab"))]
static BROKEN: core::sync::atomic::AtomicU8 = core::sync::atomic::AtomicU8::new(0);

/// From now on, in this process, `family` is broken (see the module).
#[cfg(any(debug_assertions, feature = "lab"))]
pub fn break_family(family: Family) {
    BROKEN.fetch_or(1 << family.number(), core::sync::atomic::Ordering::Relaxed);
}

/// Whether a test broke `family`.
#[must_use]
pub fn is_broken(family: Family) -> bool {
    #[cfg(any(debug_assertions, feature = "lab"))]
    {
        BROKEN.load(core::sync::atomic::Ordering::Relaxed) & (1 << family.number()) != 0
    }
    #[cfg(not(any(debug_assertions, feature = "lab")))]
    {
        let _ = family;
        false
    }
}

/// `full` as `family` gives it: itself, or 20 of its bits repeated when the
/// family is broken.
#[must_use]
pub fn weak(family: Family, full: Digest) -> Digest {
    if is_broken(family) { weakened(full) } else { full }
}

/// `full` with 20 of its bits kept and repeated, as a broken family gives it:
/// what the lab searches a collision of (two inputs whose full digests agree
/// here) without breaking anything in its own process.
#[must_use]
pub fn weakened(full: Digest) -> Digest {
    let mut out = [0u8; 32];
    for (i, b) in out.iter_mut().enumerate() {
        // Within 0..3 by the modulo.
        #[allow(clippy::indexing_slicing, reason = "i % 3 < 3 = the length of full's first three bytes read here")]
        let source = full[i % 3];
        *b = if i % 3 == 2 { source & 0xf0 } else { source };
    }
    out
}

/// Whether `signature` is a forger's in a broken `family`.
#[must_use]
pub fn forged(family: Family, signature: &[u8]) -> bool {
    is_broken(family) && signature.starts_with(FORGED)
}
