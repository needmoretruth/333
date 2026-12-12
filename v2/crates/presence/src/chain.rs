//! The chain: one value per epoch, each the hash of the next.

use n333_crypto::{Family, Prefixed, PublicKey, Seed, Suite, domain};

/// One value of a presence chain.
pub type Value = [u8; 32];

/// The smallest batch height an identity may choose: 16 epochs a batch.
pub const MIN_HEIGHT: u32 = 4;

/// The largest batch height: 2^24 epochs, about ten thousand years a batch.
pub const MAX_HEIGHT: u32 = 24;

/// The batch height a new identity gets unless it asks for another.
///
/// Not frozen: the height is written in each identity document and is only a
/// performance knob (owner, D-94: "333 is infinite"). A batch of height `h` is a
/// chain of `2^h` values, one an epoch; before it runs out the identity commits to
/// the next batch's anchor in a signed batch record, so an identity has no
/// lifetime. 2^20 epochs x 19,980 s is 664 years a batch, so most identities never
/// need a second one; making one costs 2^20 + 1 SHA-256 compressions (a few
/// hundredths of a second on a PC, about ten seconds on an ESP32-S3).
pub const DEFAULT_HEIGHT: u32 = 20;

/// The seed of batch number `batch` of an identity.
///
/// FROZEN: `H("333.v2.batch", seed, batch as 4 bytes big-endian)`. Each batch is a
/// fresh chain, so revealing every value of one says nothing about the next.
#[must_use]
pub fn batch_seed(seed: &Seed, batch: u32) -> Seed {
    batch_seed_in(Suite::One, seed, batch)
}

/// [`batch_seed`] in the family of `suite` (spec/stable.md 12): a suite hashes
/// everything of its own in its own family.
#[must_use]
pub fn batch_seed_in(suite: Suite, seed: &Seed, batch: u32) -> Seed {
    Seed::from_bytes(suite.family().hash_parts(domain::BATCH_SEED, &[seed.as_bytes(), &batch.to_be_bytes()]))
}

/// The node number a document carries: the upper four bytes of its nonce (0 for
/// an identity's first node, whose nonce search starts at 0).
#[must_use]
pub const fn node_number(nonce: u64) -> u32 {
    (nonce >> 32) as u32
}

/// The seed a node's chains are made from (its batch seeds come out of it as
/// [`batch_seed`]), given the seed the identity signs with and the node number
/// its document's nonce carries.
///
/// FROZEN (spec/stable.md 4.2): node 0 uses the seed itself, so an identity made
/// before nodes keeps its chains; node `n >= 1` uses
/// `H("333.v2.node.chain", seed, n as 4 bytes big-endian)`. After a rotation the
/// same derivation from the new seed makes each node's new chain, so the holder
/// of the backup can make every node's rotation record.
#[must_use]
pub fn chain_seed(seed: &Seed, nonce: u64) -> Seed {
    chain_seed_in(Suite::One, seed, nonce)
}

/// [`chain_seed`] in the family of `suite`.
#[must_use]
pub fn chain_seed_in(suite: Suite, seed: &Seed, nonce: u64) -> Seed {
    match node_number(nonce) {
        0 => seed.clone(),
        n => Seed::from_bytes(suite.family().hash_parts(domain::NODE_CHAIN, &[seed.as_bytes(), &n.to_be_bytes()])),
    }
}

/// The position on its chain of the value an epoch reveals: index `i` of a batch
/// (counted from its first epoch) reveals the value at `i + 1`. Position 0 is the
/// anchor, which the identity document (or a batch record) publishes.
#[must_use]
pub const fn position(index: u32) -> u32 {
    index.saturating_add(1)
}

/// The step function of one identity's chain of one batch.
///
/// FROZEN: the value at position `k - 1` is
/// `H("333.v2.chain", key, batch as 4 bytes BE, k as 4 bytes BE, value at k)`,
/// where `key` is the identity's generation-0 public key (64 bytes, in its
/// document). The value above the last position (`2^height + 1`) is the batch
/// seed, which is never revealed.
///
/// Every step is tweaked with the identity's key, the batch and the position, for
/// the reason SPHINCS+ tweaks its hashes: nobody can attack all chains and all
/// positions at once, since an inverse found for one place is useless at any
/// other. The key is the identity's public salt: it is unique to the seed, so a
/// value of one chain never checks on another, and a document that copies
/// somebody's anchor but carries its own key cannot borrow that somebody's values.
///
/// The domain and the key fill the first SHA-256 block plus 13 bytes, which is
/// absorbed once ([`Tweak::new`]); each step is then the 13 bytes, batch, position
/// and value: one compression.
#[derive(Clone)]
pub struct Tweak {
    start: Prefixed,
    batch: [u8; 4],
}

impl Tweak {
    /// The step function of `key`'s chain of batch `batch`.
    #[must_use]
    pub fn new(key: &PublicKey, batch: u32) -> Self {
        Self::in_suite(Suite::One, key, batch)
    }

    /// The same for an identity on `suite`: the steps hash in its family. The
    /// encoding is the same in every family.
    #[must_use]
    pub fn in_suite(suite: Suite, key: &PublicKey, batch: u32) -> Self {
        Self::in_family(suite.family(), key, batch)
    }

    fn in_family(family: Family, key: &PublicKey, batch: u32) -> Self {
        Self { start: Prefixed::new_in(family, domain::CHAIN, &key.0), batch: batch.to_be_bytes() }
    }

    /// The value at `position - 1` from the value at `position`.
    #[must_use]
    pub fn step(&self, position: u32, value: &Value) -> Value {
        let mut tail = [0u8; 40];
        let (head, rest) = tail.split_at_mut(8);
        let (b, k) = head.split_at_mut(4);
        b.copy_from_slice(&self.batch);
        k.copy_from_slice(&position.to_be_bytes());
        rest.copy_from_slice(value);
        self.start.finish(&tail)
    }

    /// The value at `to` from the value at `from` (`from - to` steps; the value
    /// itself when `to >= from`).
    #[must_use]
    pub fn walk(&self, mut value: Value, from: u32, to: u32) -> Value {
        let mut k = from;
        while k > to {
            value = self.step(k, &value);
            k -= 1;
        }
        value
    }
}

/// Whether `value`, claimed for position `at`, hashes down to `held`, the value
/// known at the earlier position `held_at`: `at - held_at` steps. This is the whole
/// check of a presence value; `held` is the anchor (position 0) for an identity
/// seen for the first time, and the newest value already checked afterwards.
#[must_use]
pub fn reaches(tweak: &Tweak, value: &Value, at: u32, held: &Value, held_at: u32) -> bool {
    at >= held_at && tweak.walk(*value, at, held_at) == *held
}

#[cfg(test)]
mod tests {
    use super::*;

    fn key(b: u8) -> PublicKey {
        PublicKey([b; 64])
    }

    #[test]
    fn a_value_reaches_every_earlier_one_and_nothing_else() {
        let t = Tweak::new(&key(1), 0);
        let top = [9u8; 32];
        let values: alloc::vec::Vec<Value> = (0..=20).map(|p| t.walk(top, 20, p)).collect();
        for at in 0..=20u32 {
            for held_at in 0..=at {
                assert!(reaches(&t, &values[at as usize], at, &values[held_at as usize], held_at));
            }
            if at > 0 {
                assert!(!reaches(&t, &values[at as usize - 1], at, &values[0], 0), "a value one step short");
            }
        }
        assert!(!reaches(&t, &values[3], 3, &values[5], 5), "a later held value is not reached by hashing");
    }

    #[test]
    fn a_suite_two_chain_is_another_chain() {
        let (one, two) = (Tweak::new(&key(1), 0), Tweak::in_suite(Suite::Two, &key(1), 0));
        let top = [9u8; 32];
        assert_ne!(one.walk(top, 5, 0), two.walk(top, 5, 0));
        let v = two.walk(top, 5, 3);
        assert!(reaches(&two, &v, 3, &two.walk(top, 5, 0), 0));
        assert!(!reaches(&one, &v, 3, &two.walk(top, 5, 0), 0));
        let s = Seed::from_bytes([3; 32]);
        assert_ne!(batch_seed(&s, 1).as_bytes(), batch_seed_in(Suite::Two, &s, 1).as_bytes());
    }

    #[test]
    fn the_tweak_ties_a_value_to_its_key_batch_and_place() {
        let v = [7u8; 32];
        let a = Tweak::new(&key(1), 0);
        assert_ne!(a.step(5, &v), Tweak::new(&key(2), 0).step(5, &v), "another identity");
        assert_ne!(a.step(5, &v), Tweak::new(&key(1), 1).step(5, &v), "another batch");
        assert_ne!(a.step(5, &v), a.step(6, &v), "another position");
    }

    /// The step is the frozen formula, written out with the plain hash.
    #[test]
    fn step_is_the_frozen_formula() {
        let (k, v) = (key(3), [4u8; 32]);
        let plain = n333_crypto::hash_parts(domain::CHAIN, &[&k.0, &2u32.to_be_bytes(), &77u32.to_be_bytes(), &v]);
        assert_eq!(Tweak::new(&k, 2).step(77, &v), plain);
        assert_eq!(position(0), 1);
    }
}
