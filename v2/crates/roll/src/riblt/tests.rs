use super::*;

fn set(range: core::ops::Range<u64>, salt: u64) -> Vec<u64> {
    range.map(|i| checksum(i ^ (salt << 40))).collect()
}

/// Runs a reconciliation with batches doubling from 8; returns symbols used.
fn reconcile(a: &[u64], b: &[u64]) -> (Decoder, u32) {
    let mut dec = Decoder::new(b.to_vec());
    let mut batch = 8u32;
    loop {
        let start = dec.received();
        let syms = symbols(a, start, start + batch);
        if dec.add(start, &syms) {
            return (dec, start + batch);
        }
        assert!(start < 1 << 20, "did not converge");
        batch = (batch * 2).min(4096);
    }
}

fn sorted(v: &[u64]) -> Vec<u64> {
    let mut v = v.to_vec();
    v.sort_unstable();
    v
}

#[test]
fn index_sequence_is_fixed() {
    let first: Vec<u64> = Indices::new(1).take(8).collect();
    assert_eq!(first[0], 0);
    assert!(first.windows(2).all(|w| w[0] < w[1]));
    let again: Vec<u64> = Indices::new(1).take(8).collect();
    assert_eq!(first, again);
    // Density: an id maps to about ln(m) of the first m symbols, so an id is in
    // roughly half of the first few symbols and in few of the later ones.
    let hits = Indices::new(99).take_while(|i| *i < 10_000).count();
    assert!((3..60).contains(&hits), "{hits}");
}

#[test]
fn equal_sets_decode_at_once() {
    let a = set(0..500, 1);
    let (dec, used) = reconcile(&a, &a);
    assert_eq!(used, 8);
    assert!(dec.remote_only().is_empty() && dec.local_only().is_empty());
}

#[test]
fn converges_on_both_sides_of_the_difference() {
    for (common, only_a, only_b) in [(0u64, 1u64, 0u64), (1000, 10, 0), (1000, 0, 10), (3000, 40, 60), (0, 300, 200), (5, 1, 1)] {
        let base = set(0..common, 2);
        let mut a = base.clone();
        a.extend(set(0..only_a, 3));
        let mut b = base;
        b.extend(set(0..only_b, 4));
        let (dec, used) = reconcile(&a, &b);
        assert_eq!(sorted(dec.remote_only()), sorted(&set(0..only_a, 3)));
        assert_eq!(sorted(dec.local_only()), sorted(&set(0..only_b, 4)));
        let d = only_a + only_b;
        assert!(u64::from(used) <= 8 + 4 * d.max(2), "{d} differences took {used} symbols");
    }
}

#[test]
fn out_of_order_batches_are_ignored() {
    let a = set(0..50, 5);
    let mut dec = Decoder::new(Vec::new());
    assert!(!dec.add(3, &symbols(&a, 3, 10)));
    assert_eq!(dec.received(), 0);
}

#[test]
fn isqrt_is_exact() {
    for n in [0u128, 1, 2, 3, 4, 15, 16, 17, 1 << 64, (1 << 64) + 1, u128::from(u64::MAX) + 1] {
        let s = isqrt(n);
        assert!(s * s <= n && (s + 1) * (s + 1) > n, "{n}");
    }
}
