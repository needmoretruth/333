//! `n333-lab`: release measurements.
//!
//! - `n333-lab` times the operations that decide what hardware can run a node.
//! - `n333-lab entry BIN DIR` runs real `333-nano` nodes in network namespaces and
//!   lets new nodes enter through every entry path; run it inside
//!   `unshare -rn --mount`, which leaves no link to any outside network.
//! - `n333-lab first BIN DIR` runs the same lab at the real epoch length and
//!   times each new node's first contact (by invitation and by each entry path).
//! - `n333-lab mainline LISTEN [PEER...]` is a stand-in mainline DHT node for that
//!   run.
//!
//! Run with `--release`. Prints one `name value unit` line per measurement, so a
//! release record can quote it and two machines can be compared line by line.

#![forbid(unsafe_code)]

mod first;
mod mainline;
mod netns;
mod scene;

use n333_crypto::{SecretKey, Seed, sign, verify};
use n333_presence::{DEFAULT_HEIGHT, UpperTree, prove};
use std::process::ExitCode;
use std::time::Instant;

fn timed<T>(f: impl FnOnce() -> T) -> (T, f64) {
    let t = Instant::now();
    let v = f();
    (v, t.elapsed().as_secs_f64())
}

fn costs() {
    let seed = Seed::from_bytes([3; 32]);
    let (upper, s) = timed(|| UpperTree::build(&seed, DEFAULT_HEIGHT));
    println!("tree_build_height_{DEFAULT_HEIGHT} {s:.3} s");
    let Some(upper) = upper else {
        eprintln!("tree build failed");
        return;
    };
    let (proof, s) = timed(|| prove(&seed, 123_456, &upper));
    println!("presence_proof {:.2} ms", s * 1e3);
    if let Some(p) = proof {
        let (ok, s) = timed(|| p.proves(&upper.root(), DEFAULT_HEIGHT, 123_456));
        println!("presence_check {:.1} us ok={ok}", s * 1e6);
    }
    let (key, s) = timed(|| SecretKey::derive(&seed, 0));
    println!("key_generation {s:.3} s");
    let (sig, s) = timed(|| sign(&key, b"333.v2.lab", b"body", [1; 32]));
    println!("signing {s:.3} s");
    if let Ok(sig) = sig {
        let pk = key.public();
        let (ok, s) = timed(|| verify(&pk, b"333.v2.lab", b"body", 1, &sig.0));
        println!("verifying {:.2} ms ok={}", s * 1e3, ok.is_ok());
    }
}

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let words: Vec<&str> = args.iter().map(String::as_str).collect();
    let result = match words.as_slice() {
        [] => {
            costs();
            Ok(())
        }
        ["entry", bin, dir] => scene::entry_run(bin, std::path::Path::new(dir)),
        ["first", bin, dir] => first::first_run(bin, std::path::Path::new(dir)),
        ["mainline", listen, peers @ ..] => match listen.parse() {
            Ok(l) => mainline::serve(l, &peers.iter().filter_map(|p| p.parse().ok()).collect::<Vec<_>>()),
            Err(_) => Err(std::io::Error::other("LISTEN is IP:PORT")),
        },
        _ => Err(std::io::Error::other("usage: n333-lab [entry BIN DIR | first BIN DIR | mainline LISTEN [PEER...]]")),
    };
    match result {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("{e}");
            ExitCode::FAILURE
        }
    }
}
