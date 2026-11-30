//! `n333-lab`: release measurements.
//!
//! - `n333-lab` times the operations that decide what hardware can run a node.
//! - `n333-lab entry BIN DIR` runs real `333-nano` nodes in network namespaces and
//!   lets new nodes enter through every entry path; run it inside
//!   `unshare -rn --mount`, which leaves no link to any outside network.
//! - `n333-lab first BIN DIR` runs the same lab at the real epoch length and
//!   times each new node's first contact (by invitation and by each entry path).
//! - `n333-lab invite BIN DIR` runs an invitation directly and over a stand-in
//!   Tor at the real epoch length and times what the newcomer and its inviter
//!   see: a neighbour, the leaf taken, each other counted, both connected.
//!   `n333-lab fake-tor LABDIR IP ...` is that stand-in, started by `333-mod-tor`.
//! - `n333-lab many BIN DIR COUNT` runs one `333-nano` holding COUNT identities
//!   next to one peer and measures its memory and journal reads (same isolation).
//!   With `noserve` last, the node does not serve recent records (asked or not).
//! - `n333-lab archive BIN MODULE DIR COUNT` runs the archive module beside real
//!   nodes with a stand-in S3 bucket (`n333-lab fake-s3 ...`) and askers of
//!   recent records (`n333-lab ask ...`): fill, flood, upload, snapshot taken.
//! - `n333-lab sample N K EPOCHS` compares the sampling rules on a simulated
//!   population of N identities for a node watching K, over EPOCHS epochs;
//!   `n333-lab attacks N K` measures the attacks against them (spec/sample.md).
//! - `n333-lab mainline LISTEN [PEER...]` is a stand-in mainline DHT node for that
//!   run.
//!
//! Run with `--release`. Prints one `name value unit` line per measurement, so a
//! release record can quote it and two machines can be compared line by line.

#![forbid(unsafe_code)]

mod archive;
mod attacks;
mod fakes3;
mod faketor;
mod first;
mod flood;
mod invite;
mod mainline;
mod many;
mod netns;
mod observers;
mod pass;
mod population;
mod route;
mod routing;
mod run;
mod scene;
mod traffic;
mod trial;
mod wire;

use n333_crypto::{SecretKey, Seed, sign, verify};
use n333_presence::{Checkpoints, DEFAULT_HEIGHT, Tweak, position, reaches};
use std::process::ExitCode;
use std::time::Instant;

fn timed<T>(f: impl FnOnce() -> T) -> (T, f64) {
    let t = Instant::now();
    let v = f();
    (v, t.elapsed().as_secs_f64())
}

fn costs() {
    let seed = Seed::from_bytes([3; 32]);
    let tweak = Tweak::new(&SecretKey::derive(&seed, 0).public(), 0);
    let (chain, s) = timed(|| Checkpoints::build(&seed, &tweak, DEFAULT_HEIGHT));
    println!("chain_build_height_{DEFAULT_HEIGHT} {s:.3} s");
    let Some((anchor, marks)) = chain else {
        eprintln!("chain build failed");
        return;
    };
    // The slowest reveal: the index just above a checkpoint, 4,095 steps below it.
    let (value, s) = timed(|| marks.value(&tweak, 4_096));
    println!("presence_value {:.2} ms", s * 1e3);
    let held = marks.value(&tweak, 4_095).unwrap_or_default();
    if let Some(v) = value {
        let (ok, s) = timed(|| reaches(&tweak, &v, position(4_096), &held, position(4_095)));
        println!("presence_check {:.2} us ok={ok}", s * 1e6);
    }
    // First checks: one step an epoch of age, to the anchor.
    for (name, epochs) in [("1y", 1_580u32), ("100y", 158_000)] {
        let v = marks.value(&tweak, epochs - 1).unwrap_or_default();
        let (ok, s) = timed(|| reaches(&tweak, &v, position(epochs - 1), &anchor, 0));
        println!("first_check_{name} {:.2} ms ok={ok}", s * 1e3);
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

/// The simulations: `sample N K EPOCHS`, `attacks N K`, `route N K EPOCHS [1]`
/// (1: with churn), `table N`.
fn simulate(cmd: &str, nums: &[&str]) -> std::io::Result<()> {
    let n: Vec<usize> = nums.iter().filter_map(|x| x.parse().ok()).collect();
    match (cmd, n.as_slice()) {
        ("sample", [n, k, e]) => trial::compare(*n, *k, *e as u64),
        ("attacks", [n, k]) => attacks::attacks(*n, *k),
        ("route", [n, k, e]) => route::route_run(*n, *k, *e as u64, false),
        ("route", [n, k, e, 1]) => route::route_run(*n, *k, *e as u64, true),
        ("table", [n]) => route::table_run(*n),
        _ => return Err(std::io::Error::other("the simulations take numbers: sample N K EPOCHS, attacks N K, route N K EPOCHS, table N")),
    }
    Ok(())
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
        ["invite", bin, dir] => invite::invite_run(bin, std::path::Path::new(dir)),
        ["fake-tor", lab, ip, rest @ ..] => faketor::run(lab, ip, rest),
        [cmd @ ("sample" | "attacks" | "route" | "table"), nums @ ..] => simulate(cmd, nums),
        ["fake-s3", rest @ ..] => fakes3::run(rest),
        ["ask", rest @ ..] => flood::run(rest),
        ["relay", listen, target] => flood::relay(listen, target),
        ["archive", bin, module, dir, count] => match count.parse() {
            Ok(n) => archive::archive_run(bin, module, std::path::Path::new(dir), n),
            Err(_) => Err(std::io::Error::other("COUNT is a number")),
        },
        ["many", bin, dir, count, rest @ ..] => match count.parse() {
            Ok(n) => many::many_run(bin, std::path::Path::new(dir), n, rest.first() != Some(&"noserve")),
            Err(_) => Err(std::io::Error::other("COUNT is a number")),
        },
        ["mainline", listen, peers @ ..] => match listen.parse() {
            Ok(l) => mainline::serve(l, &peers.iter().filter_map(|p| p.parse().ok()).collect::<Vec<_>>()),
            Err(_) => Err(std::io::Error::other("LISTEN is IP:PORT")),
        },
        _ => Err(std::io::Error::other(
            "usage: n333-lab [entry BIN DIR | first BIN DIR | invite BIN DIR | many BIN DIR COUNT [noserve] | archive BIN MODULE DIR COUNT | sample N K EPOCHS | attacks N K | mainline LISTEN [PEER...]]",
        )),
    };
    match result {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("{e}");
            ExitCode::FAILURE
        }
    }
}
