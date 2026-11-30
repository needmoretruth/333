//! Making a chain, and the checkpoints its maker keeps to reveal each value.

use crate::chain::{MAX_HEIGHT, MIN_HEIGHT, Tweak, Value, position};
use alloc::vec::Vec;
use n333_crypto::Seed;

/// The log2 of the distance between two checkpoints.
///
/// Not frozen: only the maker of a chain keeps checkpoints, and any spacing reveals
/// the same values. 4,096 steps (design 2.2) keeps a height-20 chain in 256
/// checkpoints (8 KB on disk) and bounds the work of revealing a value to 4,096
/// compressions (about a millisecond on a PC, ten on an ESP32-S3), once an epoch.
pub const SPACING_LOG: u32 = 12;

/// Values of one chain at every multiple of the spacing, kept by its maker.
///
/// They are as secret as the seed until their epochs come: whoever holds them can
/// reveal every value up to the last one. Nothing of them stays in memory between
/// reveals; the node reads them from storage once an epoch.
#[derive(Clone, PartialEq, Eq)]
pub struct Checkpoints {
    height: u32,
    /// The values at positions `spacing`, `2 * spacing`, ... up to `2^height`.
    values: Vec<Value>,
}

impl core::fmt::Debug for Checkpoints {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        write!(f, "Checkpoints(height {}, {} kept)", self.height, self.values.len())
    }
}

/// The distance between two checkpoints of a chain of `height`.
const fn spacing(height: u32) -> u32 {
    1 << if height < SPACING_LOG { height } else { SPACING_LOG }
}

impl Checkpoints {
    /// Makes the chain of batch seed `seed` and returns its anchor (position 0) and
    /// the checkpoints: `2^height + 1` steps from the seed down. `None` for a height
    /// outside the allowed range.
    #[must_use]
    pub fn build(seed: &Seed, tweak: &Tweak, height: u32) -> Option<(Value, Self)> {
        if !(MIN_HEIGHT..=MAX_HEIGHT).contains(&height) {
            return None;
        }
        let (last, every) = (1u32 << height, spacing(height));
        let mut values = Vec::with_capacity((last / every) as usize);
        let mut value = *seed.as_bytes();
        for k in (1..=last + 1).rev() {
            value = tweak.step(k, &value);
            let at = k - 1;
            if at > 0 && at % every == 0 {
                values.push(value);
            }
        }
        values.reverse();
        Some((value, Self { height, values }))
    }

    /// The batch height the checkpoints belong to.
    #[must_use]
    pub const fn height(&self) -> u32 {
        self.height
    }

    /// The value epoch index `index` of the batch reveals: fewer steps than the
    /// spacing from the checkpoint at or above it. `None` past the batch's end.
    #[must_use]
    pub fn value(&self, tweak: &Tweak, index: u32) -> Option<Value> {
        let p = position(index);
        let every = spacing(self.height);
        if index >> self.height != 0 {
            return None;
        }
        let slot = p.div_ceil(every);
        let top = *self.values.get(usize::try_from(slot.checked_sub(1)?).ok()?)?;
        Some(tweak.walk(top, slot * every, p))
    }

    /// The stored form: the height, then every checkpoint.
    #[must_use]
    pub fn to_bytes(&self) -> Vec<u8> {
        // Heights are at most MAX_HEIGHT (24), so a byte holds them.
        let head = u8::try_from(self.height).unwrap_or(0);
        core::iter::once(head).chain(self.values.iter().flatten().copied()).collect()
    }

    /// Reads the stored form; `None` unless the height is allowed and the length
    /// is the checkpoint count of that height.
    #[must_use]
    pub fn from_bytes(bytes: &[u8]) -> Option<Self> {
        let (&height, rest) = bytes.split_first()?;
        let height = u32::from(height);
        if !(MIN_HEIGHT..=MAX_HEIGHT).contains(&height) || rest.len() != ((1usize << height) / spacing(height) as usize) * 32 {
            return None;
        }
        let values = rest.chunks_exact(32).map(|c| c.try_into().unwrap_or([0; 32])).collect();
        Some(Self { height, values })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::chain::reaches;
    use n333_crypto::PublicKey;

    fn chain(height: u32) -> (Tweak, Value, Checkpoints) {
        let tweak = Tweak::new(&PublicKey([5; 64]), 0);
        let (anchor, marks) = Checkpoints::build(&Seed::from_bytes([6; 32]), &tweak, height).unwrap();
        (tweak, anchor, marks)
    }

    #[test]
    fn every_value_reaches_the_anchor_and_the_one_before() {
        for height in [4u32, 13] {
            let (t, anchor, marks) = chain(height);
            let mut before = (anchor, 0u32);
            for index in 0..1u32 << height {
                let v = marks.value(&t, index).unwrap();
                assert!(reaches(&t, &v, position(index), &before.0, before.1), "index {index} from the one before");
                if index % 977 == 0 || index + 1 == 1 << height {
                    assert!(reaches(&t, &v, position(index), &anchor, 0), "index {index} from the anchor");
                }
                before = (v, position(index));
            }
            assert!(marks.value(&t, 1 << height).is_none(), "past the end");
        }
    }

    #[test]
    fn stored_form_round_trips() {
        let (t, _, marks) = chain(13);
        assert_eq!(marks.to_bytes().len(), 1 + 2 * 32, "two checkpoints of 4,096 steps");
        let back = Checkpoints::from_bytes(&marks.to_bytes()).unwrap();
        assert_eq!(back, marks);
        assert_eq!(back.value(&t, 5000), marks.value(&t, 5000));
        assert!(Checkpoints::from_bytes(&marks.to_bytes()[1..]).is_none());
        assert!(Checkpoints::build(&Seed::from_bytes([0; 32]), &t, 3).is_none());
        assert!(Checkpoints::build(&Seed::from_bytes([0; 32]), &t, 25).is_none());
    }

    /// Batches are separate chains: the same index of the next batch is another
    /// value, and a value of one never reaches the other's anchor.
    #[test]
    fn batches_are_fresh_chains() {
        let seed = Seed::from_bytes([12; 32]);
        let key = PublicKey([1; 64]);
        let (t0, t1) = (Tweak::new(&key, 0), Tweak::new(&key, 1));
        let (a0, m0) = Checkpoints::build(&crate::batch_seed(&seed, 0), &t0, 6).unwrap();
        let (a1, m1) = Checkpoints::build(&crate::batch_seed(&seed, 1), &t1, 6).unwrap();
        assert_ne!(a0, a1);
        let v = m1.value(&t1, 5).unwrap();
        assert!(reaches(&t1, &v, 6, &a1, 0));
        assert!(!reaches(&t1, &v, 6, &a0, 0));
        assert!(!reaches(&t0, &m0.value(&t0, 5).unwrap(), 6, &a1, 0));
    }

    /// A known answer, so that a change to the frozen formula is caught here
    /// rather than on the network.
    #[test]
    fn known_answer() {
        let tweak = Tweak::new(&PublicKey([0; 64]), 0);
        let (anchor, marks) = Checkpoints::build(&Seed::from_bytes([0; 32]), &tweak, 4).unwrap();
        let hex = |b: &[u8]| b.iter().map(|x| alloc::format!("{x:02x}")).collect::<alloc::string::String>();
        assert_eq!(hex(&anchor), KNOWN_ANCHOR);
        assert_eq!(hex(&marks.value(&tweak, 0).unwrap()), KNOWN_VALUE_0);
    }

    /// Computed independently with Python's hashlib from the formula in SPEC 3.
    const KNOWN_ANCHOR: &str = "7182ac40a9102197529747a805723d4c2128c7a3fe0937b3450ce58d14c5929c";
    const KNOWN_VALUE_0: &str = "28fa24f3cb42dce10af9b418d7e859c56a2de3c94f05f7731d72f3b70d807add";
}
