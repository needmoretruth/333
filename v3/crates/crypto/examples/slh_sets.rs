//! Measures key generation, signing and verification time of the six SHA2
//! parameter sets of SLH-DSA on this machine, to choose the one the protocol
//! freezes (see `src/scheme.rs`). Run with `cargo run --release --example slh_sets`.

#![allow(clippy::print_stdout, clippy::print_stderr, reason = "a tool of this repository, not a program people run")]
#![allow(clippy::unwrap_used, missing_docs)]

use slh_dsa::{ParameterSet, Sha2_128f, Sha2_128s, Sha2_192f, Sha2_192s, Sha2_256f, Sha2_256s, SigningKey};
use std::time::Instant;

fn measure<P: ParameterSet>(name: &str, n: usize) {
    let seed = vec![7u8; n];
    let t = Instant::now();
    let sk = SigningKey::<P>::slh_keygen_internal(&seed, &seed, &seed);
    let keygen = t.elapsed();
    let rounds = 5u32;
    let t = Instant::now();
    let mut last = None;
    for i in 0..rounds {
        let msg = [i as u8; 100];
        last = Some((msg, sk.try_sign_with_context(&msg, b"", Some(&seed)).unwrap()));
    }
    let sign = t.elapsed() / rounds;
    let (msg, sig) = last.unwrap();
    let vk = sk.as_ref();
    let t = Instant::now();
    for _ in 0..rounds {
        vk.try_verify_with_context(&msg, b"", &sig).unwrap();
    }
    let verify = t.elapsed() / rounds;
    let len = sig.to_bytes().len();
    println!("{name:10} keygen {keygen:>9.2?}  sign {sign:>9.2?}  verify {verify:>8.2?}  signature {len:>6} bytes");
}

fn main() {
    measure::<Sha2_128s>("SHA2-128s", 16);
    measure::<Sha2_128f>("SHA2-128f", 16);
    measure::<Sha2_192s>("SHA2-192s", 24);
    measure::<Sha2_192f>("SHA2-192f", 24);
    measure::<Sha2_256s>("SHA2-256s", 32);
    measure::<Sha2_256f>("SHA2-256f", 32);
}
