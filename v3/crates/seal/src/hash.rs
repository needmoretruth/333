//! SHA-256 for clatter, from the workspace's sha2.
//!
//! clatter brings its own SHA-256 through an older sha2; adapting the one every
//! other part of 333 already uses keeps a single copy of SHA-2 in the binary. This
//! is the adapter only (n333-letter locks letters with it too): the hash is RustCrypto's, the HMAC and HKDF are clatter's.

use clatter::bytearray::{ByteArray, SensitiveByteArray};
use clatter::traits::{CryptoComponent, Hash};
use sha2::Digest;

/// SHA-256 as Noise names it.
#[derive(Clone, Default)]
pub struct Sha256(sha2::Sha256);

impl CryptoComponent for Sha256 {
    fn name() -> &'static str {
        "SHA256"
    }
}

impl Hash for Sha256 {
    type Block = [u8; 64];
    type Output = SensitiveByteArray<[u8; 32]>;

    fn input(&mut self, data: &[u8]) {
        self.0.update(data);
    }

    fn result(self) -> Self::Output {
        Self::Output::from_slice(&self.0.finalize())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Noise's HMAC over this adapter equals RFC 4231 test case 2.
    #[test]
    fn hmac_matches_rfc_4231() {
        let mac = Sha256::hmac(b"Jefe", b"what do ya want for nothing?");
        let want = "5bdcc146bf60754e6a042426089575c75a003f089d2739839dec58b964ec3843";
        let got: alloc::string::String = mac.as_slice().iter().map(|b| alloc::format!("{b:02x}")).collect();
        assert_eq!(got, want);
    }
}
