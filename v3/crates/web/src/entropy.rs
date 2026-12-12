//! Randomness and signing for a node in a page or a script: the bytes come
//! from wherever the page draws them (`crypto.getRandomValues`), the signatures
//! from the real scheme.

use n333_engine::Platform;
use n333_seal::rand_core::{CryptoRng, Error, RngCore};

/// Where random bytes come from. `Default`, as a sealed connection's handshake
/// makes its own (n333-zero's links).
pub trait Entropy: Default + Clone {
    /// Fills `out` with random bytes.
    fn fill(&mut self, out: &mut [u8]);

    /// 32 random bytes.
    fn draw(&mut self) -> [u8; 32] {
        let mut b = [0u8; 32];
        self.fill(&mut b);
        b
    }
}

/// The engine's platform: randomness from `E`, the real signature scheme (the
/// trait's own signing and checking).
#[derive(Default)]
pub struct Web<E>(pub E);

impl<E: Entropy> Platform for Web<E> {
    fn random(&mut self) -> [u8; 32] {
        self.0.draw()
    }
}

/// The handshakes' randomness, from `E`.
#[derive(Clone, Default)]
pub struct Draw<E>(pub E);

impl<E: Entropy> RngCore for Draw<E> {
    fn next_u32(&mut self) -> u32 {
        let mut b = [0u8; 4];
        self.0.fill(&mut b);
        u32::from_le_bytes(b)
    }

    fn next_u64(&mut self) -> u64 {
        let mut b = [0u8; 8];
        self.0.fill(&mut b);
        u64::from_le_bytes(b)
    }

    fn fill_bytes(&mut self, dest: &mut [u8]) {
        self.0.fill(dest);
    }

    fn try_fill_bytes(&mut self, dest: &mut [u8]) -> Result<(), Error> {
        self.0.fill(dest);
        Ok(())
    }
}

impl<E: Entropy> CryptoRng for Draw<E> {}
