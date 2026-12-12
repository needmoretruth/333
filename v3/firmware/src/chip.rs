//! What the engine asks of the machine, from the chip: randomness and a clock.

use alloc::vec::Vec;
use esp_hal::rng::Rng;
use esp_hal::time::Instant;
use n333_crypto::SecretKey;
use n333_engine::Platform;
use n333_seal::rand_core::{self, CryptoRng, RngCore};

/// The engine's platform on the chip.
///
/// Randomness from the chip's generator, fed by the ADC's noise while the
/// firmware holds the `TrngSource` (main). Verifying stays the default (the
/// real SLH-DSA, in software: 184 ms a signature on this chip). A board never
/// signs: the computer that made its identity signs its records ahead
/// (`n333_zero::board`), so a request to sign gets no signature, which every
/// node refuses.
pub struct Chip(pub Rng);

impl Platform for Chip {
    fn random(&mut self) -> [u8; 32] {
        let mut out = [0u8; 32];
        self.0.read(&mut out);
        out
    }

    fn sign(&mut self, _: &SecretKey, _: &[u8], _: &[u8]) -> (u8, Vec<u8>) {
        (0, Vec::new())
    }
}

/// The randomness a sealed connection's handshake draws (n333-seal): the
/// chip's true generator, which the firmware keeps fed with the ADC's noise
/// for the whole run (main); its plain generator only if that ever stopped.
#[derive(Clone, Copy, Default)]
pub struct Noise;

impl Noise {
    fn fill(dest: &mut [u8]) {
        match esp_hal::rng::Trng::try_new() {
            Ok(t) => t.read(dest),
            Err(_) => Rng::new().read(dest),
        }
    }
}

impl RngCore for Noise {
    fn next_u32(&mut self) -> u32 {
        let mut b = [0; 4];
        Self::fill(&mut b);
        u32::from_le_bytes(b)
    }

    fn next_u64(&mut self) -> u64 {
        let mut b = [0; 8];
        Self::fill(&mut b);
        u64::from_le_bytes(b)
    }

    fn fill_bytes(&mut self, dest: &mut [u8]) {
        Self::fill(dest);
    }

    fn try_fill_bytes(&mut self, dest: &mut [u8]) -> Result<(), rand_core::Error> {
        Self::fill(dest);
        Ok(())
    }
}

impl CryptoRng for Noise {}

/// Unix time from the computer's `#t` line or a time server, and the chip's
/// timer since.
#[derive(Clone, Copy)]
pub struct Clock {
    unix: u64,
    at: Instant,
}

impl Clock {
    /// The computer said it is `unix` now.
    pub fn set(unix: u64) -> Self {
        Self { unix, at: Instant::now() }
    }

    /// Unix seconds now.
    pub fn now(&self) -> u64 {
        self.unix + self.at.elapsed().as_secs()
    }
}

/// Microseconds since `t`.
pub fn us(t: Instant) -> u64 {
    t.elapsed().as_micros()
}
