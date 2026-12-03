//! What the engine asks of the machine, from the chip: randomness and a clock.

use alloc::vec::Vec;
use esp_hal::rng::Rng;
use esp_hal::time::Instant;
use n333_crypto::SecretKey;
use n333_engine::Platform;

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

/// Unix time from the computer's `#t` line and the chip's timer since.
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
