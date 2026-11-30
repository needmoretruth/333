//! Measures what watching identities costs a node: resident memory with 1,000 and
//! 2,000 watched identities over the file journal, and the time to build a
//! height-20 presence chain.
//!
//! Run: `cargo run --release -p n333-run-std --example watch_rss -- <empty dir>`.
//! Signatures are a keyed hash here (making 2,000 real ones takes 11 minutes);
//! what a node keeps per identity does not depend on the signature it checked.

#![allow(clippy::unwrap_used, clippy::expect_used, clippy::print_stdout, missing_docs)]

use n333_crypto::{Error, PublicKey, SecretKey, Seed, domain, hash, hash_parts};
use n333_engine::{Config, Engine, Journal, Local, Platform};
use n333_msg::{Address, bound, seal};
use n333_store_fs::FsJournal;
use n333_wire::{Identity, Kind, encode};
use std::time::Instant;

struct Keyed(u64);

fn keyed(key: &PublicKey, dom: &[u8], body: &[u8]) -> Vec<u8> {
    hash_parts(b"rss.sign", &[&key.0, dom, body]).to_vec()
}

impl Platform for Keyed {
    fn random(&mut self) -> [u8; 32] {
        self.0 += 1;
        hash(b"rss.random", &self.0.to_be_bytes())
    }

    fn sign(&mut self, key: &SecretKey, domain: &[u8], body: &[u8]) -> (u8, Vec<u8>) {
        (1, keyed(&key.public(), domain, body))
    }

    fn verify(&mut self, key: &PublicKey, domain: &[u8], body: &[u8], _scheme: u8, signature: &[u8]) -> Result<(), Error> {
        (signature == keyed(key, domain, body)).then_some(()).ok_or(Error::Invalid)
    }
}

fn rss_kb() -> u64 {
    let s = std::fs::read_to_string("/proc/self/status").unwrap();
    s.lines().find_map(|l| l.strip_prefix("VmRSS:")).and_then(|v| v.split_whitespace().next()).and_then(|v| v.parse().ok()).unwrap()
}

/// The address record of identity `k` for the network of `genesis`.
fn record(k: u64, epoch: u64, genesis: &Identity) -> Vec<u8> {
    let (local, _) = Local::create(Seed::from_bytes(hash(b"rss.id", &k.to_be_bytes())), epoch, 5).unwrap();
    let a = Address {
        rule: 1,
        epoch,
        inception: local.inception.to_bytes().to_vec(),
        addr: Some(format!("10.0.{}.{}:3333", k / 250, k % 250)),
        key: None,
        only: false,
        offers: Vec::new(),
    };
    encode(&seal(&a, |b| (1, keyed(&local.inception.key, &bound(domain::REC_ADDR, genesis), b))))
}

fn main() {
    let dir = std::env::args().nth(1).expect("an empty directory");
    let now = 1_800_000_000;
    let mut cfg = Config::new(60, None, 20);
    cfg.watch = 3000;
    let epoch = n333_rules::epoch_at(now, 60);
    let t = Instant::now();
    let (local, marks) = Local::create(Seed::from_bytes([3; 32]), epoch, 20).unwrap();
    println!("height-20 presence chain and identity: {:.2} s", t.elapsed().as_secs_f64());
    let mut engine = Engine::new(cfg, FsJournal::open(std::path::Path::new(&dir)).unwrap(), Keyed(0), now);
    engine.journal_mut().put(&Local::chain_key(&local.id, 0), &marks);
    engine.add_local(local);
    assert!(engine.make_genesis(b"333"));
    let genesis = engine.genesis().unwrap();
    engine.tick(now + 1);
    let r0 = rss_kb();
    for k in 0..1000 {
        assert!(engine.take_record(Kind::Address.number(), record(k, epoch, &genesis)));
    }
    engine.tick(now + 61);
    let r1 = rss_kb();
    for k in 1000..2000 {
        assert!(engine.take_record(Kind::Address.number(), record(k, epoch, &genesis)));
    }
    engine.tick(now + 121);
    let r2 = rss_kb();
    let s = engine.status();
    println!("watched {} (limit {}), watch entry {} bytes", s.watched, s.limit, s.bytes_per_identity);
    println!("RSS: 1 identity {r0} KB, 1,001 identities {r1} KB, 2,001 identities {r2} KB");
    println!(
        "extra RSS per identity: {:.0} bytes (first thousand), {:.0} bytes (second)",
        (r1 - r0) as f64 * 1024.0 / 1000.0,
        (r2 - r1) as f64 * 1024.0 / 1000.0
    );
}
