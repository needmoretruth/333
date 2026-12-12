//! Properties of the presence chain over many generated chains (seeds, keys,
//! heights, batches and epochs drawn from a hash, so every run checks the same
//! cases and a failure names its case).

#![allow(clippy::unwrap_used, clippy::expect_used, clippy::indexing_slicing, missing_docs)]

use n333_crypto::{PublicKey, Seed, hash};
use n333_presence::{Checkpoints, Tweak, Value, batch_seed, position, reaches};

/// Case `n`'s draw number `k`, as bytes.
fn draw(n: u32, k: u32) -> [u8; 32] {
    hash(b"333.v2.test.chain", &[n.to_be_bytes(), k.to_be_bytes()].concat())
}

fn small(n: u32, k: u32, below: u32) -> u32 {
    u32::from_be_bytes(draw(n, k)[..4].try_into().unwrap()) % below
}

/// One identity's chain of one batch, as its maker holds it.
struct Case {
    tweak: Tweak,
    anchor: Value,
    marks: Checkpoints,
    height: u32,
}

fn case(n: u32) -> Case {
    let seed = Seed::from_bytes(draw(n, 0));
    let mut key = [0u8; 64];
    key[..32].copy_from_slice(&draw(n, 1));
    key[32..].copy_from_slice(&draw(n, 2));
    let (height, batch) = (4 + small(n, 3, 7), small(n, 4, 3));
    let tweak = Tweak::new(&PublicKey(key), batch);
    let (anchor, marks) = Checkpoints::build(&batch_seed(&seed, batch), &tweak, height).unwrap();
    Case { tweak, anchor, marks, height }
}

/// Everything public about a chain up to index `last`: the anchor and every value
/// revealed, with their positions.
fn public(c: &Case, last: u32) -> Vec<(u32, Value)> {
    core::iter::once((0, c.anchor)).chain((0..=last).map(|i| (position(i), c.marks.value(&c.tweak, i).unwrap()))).collect()
}

/// Once the seed is gone, nothing public makes the next value: no value
/// revealed, nor any step of the chain's own function (at any position) from one,
/// nor anything else tried, passes as it; only the true value does.
#[test]
fn without_the_seed_no_next_value_comes_from_public_data() {
    for n in 0..200 {
        let c = case(n);
        let last = small(n, 5, (1 << c.height) - 1);
        let next = c.marks.value(&c.tweak, last + 1).unwrap();
        let known = public(&c, last);
        let (held_at, held) = *known.last().unwrap();
        let mut tries: Vec<Value> = known.iter().map(|k| k.1).collect();
        for (at, v) in &known {
            for k in [at.saturating_sub(1), *at, at + 1, at + 2, position(last + 1), position(last + 2)] {
                tries.push(c.tweak.step(k, v));
            }
        }
        tries.extend((10..40).map(|k| draw(n, k)));
        for t in &tries {
            assert_ne!(*t, next, "case {n}: a public computation gave the next value");
            assert!(!reaches(&c.tweak, t, position(last + 1), &held, held_at), "case {n}: a forged value checks");
        }
        assert!(reaches(&c.tweak, &next, position(last + 1), &held, held_at), "case {n}: the true value checks in one step");
    }
}

/// A released value gives anyone every earlier value of its chain: each checks
/// exactly like the one its epoch revealed (so only the receive window, in the
/// engine, keeps a late one from counting).
#[test]
fn a_released_value_yields_every_earlier_one() {
    for n in 0..200 {
        let c = case(n);
        let index = small(n, 6, 1 << c.height);
        let released = c.marks.value(&c.tweak, index).unwrap();
        for earlier in [0, index / 2, index.saturating_sub(1), index] {
            let derived = c.tweak.walk(released, position(index), position(earlier));
            assert_eq!(derived, c.marks.value(&c.tweak, earlier).unwrap(), "case {n}: index {earlier} from {index}");
            assert!(reaches(&c.tweak, &derived, position(earlier), &c.anchor, 0));
        }
        assert_eq!(c.tweak.walk(released, position(index), 0), c.anchor);
    }
}

/// The tweak makes one chain's values useless for another: a value of one
/// identity (or one batch, or one place) never checks against another chain, even
/// with the same seed.
#[test]
fn values_of_one_chain_never_check_on_another() {
    for n in 0..200 {
        let (a, b) = (case(n), case(n + 1000));
        let index = small(n, 7, 1 << a.height.min(b.height));
        let v = a.marks.value(&a.tweak, index).unwrap();
        assert!(reaches(&a.tweak, &v, position(index), &a.anchor, 0));
        assert!(!reaches(&b.tweak, &v, position(index), &b.anchor, 0), "case {n}: another identity's anchor");
        assert!(!reaches(&b.tweak, &v, position(index), &a.anchor, 0), "case {n}: another identity's steps to this anchor");
        // Same seed and anchor would need the same key: copy the anchor under
        // another key and the values stop checking.
        let mut other = [0u8; 64];
        other[..32].copy_from_slice(&draw(n, 50));
        let thief = Tweak::new(&PublicKey(other), 0);
        assert!(!reaches(&thief, &v, position(index), &a.anchor, 0), "case {n}: an anchor copied under another key");
        // One place up or down is another tweak too.
        if index > 0 {
            assert!(!reaches(&a.tweak, &v, position(index - 1), &a.anchor, 0), "case {n}: claimed one place lower");
        }
        assert!(!reaches(&a.tweak, &v, position(index + 1), &a.anchor, 0), "case {n}: claimed one place higher");
    }
}
