//! `#x bench`: what the design's numbers rest on, timed on this chip (feature
//! `bench`, for the lab build; the vector is 30 KB of the image).
//!
//! One SLH-DSA-SHA2-256s verification of a real signature (made on the
//! computer, `probe-vector.bin`: key, signature, message), and the leaf checks
//! of K = 300 watched identities in one epoch: one step each (the usual case,
//! each leaf the next of its chain) and 21 steps each (the design's worst).

use crate::chip::us;
use esp_hal::time::Instant;
use esp_println::println;
use n333_presence::Tweak;

const VECTOR: &[u8] = include_bytes!("probe-vector.bin");
const K: u32 = 300;

/// Runs the bench and prints one `#r bench` line per number.
pub fn run() {
    let (pk, rest) = VECTOR.split_at(64);
    let (sig, msg) = rest.split_at(n333_crypto::SIGNATURE_LEN.min(rest.len()));
    let mut key = [0u8; 64];
    key.copy_from_slice(pk);
    let key = n333_crypto::PublicKey(key);
    let t = Instant::now();
    let ok = n333_crypto::verify(&key, b"333.v2.probe", msg, 1, sig).is_ok();
    println!("#r bench verify-us={} valid={ok}", us(t));
    for steps in [1u32, 21] {
        let mut v = [7u8; 32];
        let t = Instant::now();
        for k in 0..K {
            // From position `steps` down to 0: `steps` hashes, as a leaf that many
            // epochs past the newest value held.
            v = Tweak::new(&key, k).walk(v, steps, 0);
        }
        println!("#r bench leaf-checks k={K} steps={steps} us={} x={:02x}", us(t), v.first().copied().unwrap_or(0));
    }
    println!("#r end");
}
