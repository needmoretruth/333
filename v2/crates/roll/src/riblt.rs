//! Rateless invertible Bloom lookup tables over 64-bit item ids.
//!
//! The sender streams coded symbols of its set, symbol 0 first. The receiver
//! subtracts its own symbols at the same indices and peels: a symbol holding exactly
//! one id (count ±1 and a matching checksum) gives that id, which is then removed
//! from every symbol it maps to. When symbol 0 (which every id maps to) is empty,
//! the difference is fully known. About 1.35 symbols per differing id suffice.
//!
//! FROZEN, all of it: the checksum, the index sequence and its integer arithmetic,
//! because two nodes must map an id to the same symbols. The sequence is the one of
//! the paper, `next = last + ceil((last + 1.5) * (2^32 / sqrt(r) - 1))` with `r` from
//! a multiplicative generator, computed in integers so every platform agrees:
//! `q = isqrt(r + 1)`, `delta = max(1, ceil((2 last + 3)(2^32 - q) / (2 q)))`.

use alloc::vec::Vec;
use n333_crypto::{domain, hash_parts};
use n333_msg::Symbol;

/// The multiplier of the index generator (from the paper's reference code).
const MULTIPLIER: u64 = 0xda94_2042_e4dd_58b5;

/// The checksum of an id: the first eight bytes of `H("333.v2.riblt", id)`.
#[must_use]
pub fn checksum(id: u64) -> u64 {
    let [a, b, c, d, e, f, g, h, ..] = hash_parts(domain::RIBLT, &[&id.to_be_bytes()]);
    u64::from_be_bytes([a, b, c, d, e, f, g, h])
}

/// The integer square root (largest `s` with `s * s <= n`).
fn isqrt(n: u128) -> u128 {
    if n < 2 {
        return n;
    }
    let mut x = n;
    let mut y = x.div_ceil(2);
    while y < x {
        x = y;
        y = (x + n / x) / 2;
    }
    x
}

/// The indices an id maps to: 0, then increasing.
struct Indices {
    state: u64,
    last: u64,
    started: bool,
}

impl Indices {
    fn new(id: u64) -> Self {
        Self { state: checksum(id) | 1, last: 0, started: false }
    }
}

impl Iterator for Indices {
    type Item = u64;

    fn next(&mut self) -> Option<u64> {
        if !self.started {
            self.started = true;
            return Some(0);
        }
        self.state = self.state.wrapping_mul(MULTIPLIER);
        let q = isqrt(u128::from(self.state) + 1).max(1);
        let num = (2 * u128::from(self.last) + 3) * ((1u128 << 32) - q.min(1u128 << 32));
        let delta = num.div_ceil(2 * q).max(1);
        self.last = self.last.saturating_add(u64::try_from(delta).unwrap_or(u64::MAX));
        Some(self.last)
    }
}

fn apply(symbol: &mut Symbol, id: u64, check: u64, sign: i64) {
    symbol.sum ^= id;
    symbol.check ^= check;
    symbol.count += sign;
}

/// Coded symbols `start .. end` of the set `ids`.
#[must_use]
pub fn symbols(ids: &[u64], start: u32, end: u32) -> Vec<Symbol> {
    let mut out = alloc::vec![Symbol::default(); end.saturating_sub(start) as usize];
    for &id in ids {
        add_to(&mut out, start, id, 1);
    }
    out
}

/// Adds (`sign` 1) or removes (`sign` -1) `id` to the symbols that start at `start`.
fn add_to(window: &mut [Symbol], start: u32, id: u64, sign: i64) -> Vec<usize> {
    let check = checksum(id);
    let end = u64::from(start) + window.len() as u64;
    let mut touched = Vec::new();
    for i in Indices::new(id).take_while(|i| *i < end) {
        if let Some(at) = i.checked_sub(u64::from(start)).and_then(|j| usize::try_from(j).ok())
            && let Some(s) = window.get_mut(at)
        {
            apply(s, id, check, sign);
            touched.push(at);
        }
    }
    touched
}

/// The receiving side of one reconciliation: its own set, and what has been
/// learned so far from the sender's symbols.
#[derive(Debug, Default)]
pub struct Decoder {
    local: Vec<u64>,
    diff: Vec<Symbol>,
    remote_only: Vec<u64>,
    local_only: Vec<u64>,
}

impl Decoder {
    /// A decoder over the receiver's own ids.
    #[must_use]
    pub fn new(local: Vec<u64>) -> Self {
        Self { local, ..Self::default() }
    }

    /// How many symbols have been received.
    #[must_use]
    pub fn received(&self) -> u32 {
        u32::try_from(self.diff.len()).unwrap_or(u32::MAX)
    }

    /// Adds the sender's symbols `start ..`; `start` must equal [`Self::received`].
    /// Returns whether the difference is now fully known.
    pub fn add(&mut self, start: u32, theirs: &[Symbol]) -> bool {
        if start != self.received() {
            return false;
        }
        let end = start.saturating_add(u32::try_from(theirs.len()).unwrap_or(u32::MAX));
        let mut window = symbols(&self.local, start, end);
        for (w, t) in window.iter_mut().zip(theirs) {
            w.sum ^= t.sum;
            w.check ^= t.check;
            w.count = t.count - w.count;
        }
        for &id in &self.remote_only {
            add_to(&mut window, start, id, -1);
        }
        for &id in &self.local_only {
            add_to(&mut window, start, id, 1);
        }
        self.diff.extend(window);
        self.peel();
        self.done()
    }

    fn peel(&mut self) {
        let mut queue: Vec<usize> = (0..self.diff.len()).collect();
        while let Some(i) = queue.pop() {
            let Some(s) = self.diff.get(i).copied() else {
                continue;
            };
            if (s.count != 1 && s.count != -1) || checksum(s.sum) != s.check {
                continue;
            }
            if s.count == 1 {
                self.remote_only.push(s.sum);
            } else {
                self.local_only.push(s.sum);
            }
            queue.extend(add_to(&mut self.diff, 0, s.sum, -s.count));
        }
    }

    /// Whether the difference is fully known (symbol 0 is empty).
    #[must_use]
    pub fn done(&self) -> bool {
        self.diff.first().is_some_and(|s| *s == Symbol::default())
    }

    /// Ids the sender has and the receiver lacks.
    #[must_use]
    pub fn remote_only(&self) -> &[u64] {
        &self.remote_only
    }

    /// Ids the receiver has and the sender lacks.
    #[must_use]
    pub fn local_only(&self) -> &[u64] {
        &self.local_only
    }
}

#[cfg(test)]
mod tests;
