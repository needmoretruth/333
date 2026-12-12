//! `333.txt`: the program can recognise the file but cannot make it (SPEC 2.1).
//!
//! Only the hash is in the program. A node gets the bytes from a peer of its
//! network and checks them against the hash; nothing records which peer.

use n333_crypto::{Digest, domain, hash};

/// The hash of `333.txt` under the file domain.
///
/// FROZEN (SPEC 2.1, D-9).
pub const FILE_HASH: Digest =
    [27, 189, 110, 57, 46, 87, 68, 187, 3, 136, 114, 191, 189, 134, 221, 50, 156, 78, 4, 105, 40, 168, 187, 243, 178, 120, 110, 106, 219, 66, 70, 162];

/// Whether `bytes` are `333.txt`.
#[must_use]
pub fn is_the_file(bytes: &[u8]) -> bool {
    // The constant is SHA-256's output; where a test broke SHA-2 it is the
    // broken function's (n333_crypto::broken).
    hash(domain::FILE, bytes) == n333_crypto::broken::weak(n333_crypto::Family::Sha2, FILE_HASH)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn recognises_the_file_only() {
        assert!(is_the_file(&[0x33, 0x33, 0x33]));
        assert!(!is_the_file(b"333\n"));
        assert!(!is_the_file(b"666"));
    }
}
