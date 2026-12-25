//! A 333-epoch bitmap: one bit per epoch, newest first.

use n333_rules::ATTENDANCE_WINDOW;

/// 64-bit words in a window: 384 bits, of which the newest 333 are used.
const WORDS: usize = 6;

/// Bits of the last word that fall inside the window (333 - 5 * 64).
const LAST_BITS: u32 = 13;

/// One bit per epoch of the attendance window: 48 bytes.
///
/// Bit `k` stands for epoch `base - k`; the base is kept once for all windows by
/// their owner (the watch table), so every window moves together.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Window(pub [u64; WORDS]);

impl Window {
    /// The word and bit of `epoch`, if it is inside the window ending at `base`.
    fn slot(base: u64, epoch: u64) -> Option<(usize, u32)> {
        let k = base.checked_sub(epoch).filter(|k| *k < ATTENDANCE_WINDOW)?;
        Some((usize::try_from(k / 64).ok()?, u32::try_from(k % 64).ok()?))
    }

    /// Sets the bit of `epoch`; returns whether it changed.
    pub fn set(&mut self, base: u64, epoch: u64) -> bool {
        let Some((w, b)) = Self::slot(base, epoch) else {
            return false;
        };
        let Some(word) = self.0.get_mut(w) else {
            return false;
        };
        let before = *word;
        *word |= 1 << b;
        before != *word
    }

    /// Whether the bit of `epoch` is set.
    #[must_use]
    pub fn get(&self, base: u64, epoch: u64) -> bool {
        Self::slot(base, epoch).and_then(|(w, b)| self.0.get(w).map(|x| x & (1 << b) != 0)).unwrap_or(false)
    }

    /// The newest epoch whose bit is set.
    #[must_use]
    pub fn newest(&self, base: u64) -> Option<u64> {
        let (w, word) = (0u64..).zip(&self.0).find(|(_, x)| **x != 0)?;
        base.checked_sub(w * 64 + u64::from(word.trailing_zeros()))
    }

    /// Moves every bit `by` epochs older, as the base moves `by` epochs on; bits
    /// that leave the window are dropped.
    pub fn shift(&mut self, by: u64) {
        let Ok(by) = usize::try_from(by) else {
            *self = Self::default();
            return;
        };
        let (words, bits) = (by / 64, u32::try_from(by % 64).unwrap_or(0));
        let old = self.0;
        for (i, word) in self.0.iter_mut().enumerate() {
            let src = i.checked_sub(words).and_then(|j| old.get(j)).copied().unwrap_or(0);
            let carry = if bits == 0 { 0 } else { i.checked_sub(words + 1).and_then(|j| old.get(j)).map_or(0, |x| x >> (64 - bits)) };
            *word = (src << bits) | carry;
        }
        if let Some(last) = self.0.last_mut() {
            *last &= (1 << LAST_BITS) - 1;
        }
    }

    /// The window with the bits of epochs `from ..= base` set.
    #[must_use]
    pub fn from_epoch(base: u64, from: u64) -> Self {
        let n = base.checked_sub(from).map_or(0, |k| (k + 1).min(ATTENDANCE_WINDOW));
        let mut out = Self::default();
        for (i, word) in (0u64..).zip(out.0.iter_mut()) {
            let in_word = n.saturating_sub(i * 64).min(64);
            *word = if in_word == 64 { u64::MAX } else { (1u64 << in_word) - 1 };
        }
        out
    }

    /// The bits set in both.
    #[must_use]
    pub fn and(&self, other: &Self) -> Self {
        let mut out = *self;
        for (a, b) in out.0.iter_mut().zip(other.0) {
            *a &= b;
        }
        out
    }

    /// The bits set in either.
    #[must_use]
    pub fn or(&self, other: &Self) -> Self {
        let mut out = *self;
        for (a, b) in out.0.iter_mut().zip(other.0) {
            *a |= b;
        }
        out
    }

    /// The bits set here and not in `other`.
    #[must_use]
    pub fn minus(&self, other: &Self) -> Self {
        let mut out = *self;
        for (a, b) in out.0.iter_mut().zip(other.0) {
            *a &= !b;
        }
        out
    }

    /// How many bits are set.
    #[must_use]
    pub fn count(&self) -> u32 {
        self.0.iter().map(|w| w.count_ones()).sum()
    }

    /// The 48-byte encoding (big-endian words).
    #[must_use]
    pub fn to_bytes(&self) -> [u8; 48] {
        let mut out = [0u8; 48];
        for (chunk, w) in out.chunks_exact_mut(8).zip(self.0) {
            chunk.copy_from_slice(&w.to_be_bytes());
        }
        out
    }

    /// Reads the encoding.
    #[must_use]
    pub fn from_bytes(bytes: &[u8]) -> Option<Self> {
        if bytes.len() != 48 {
            return None;
        }
        let mut out = Self::default();
        for (w, chunk) in out.0.iter_mut().zip(bytes.chunks_exact(8)) {
            *w = u64::from_be_bytes(chunk.try_into().ok()?);
        }
        Some(out)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bits_follow_their_epochs_as_the_base_moves() {
        let mut w = Window::default();
        assert!(w.set(1000, 1000));
        assert!(!w.set(1000, 1000));
        assert!(w.set(1000, 990));
        assert!(!w.set(1000, 1001), "a future epoch is outside");
        assert!(!w.set(1000, 667), "333 epochs back is outside");
        assert!(w.set(1000, 668));
        w.shift(70);
        assert!(w.get(1070, 1000) && w.get(1070, 990) && !w.get(1070, 668), "668 left the window");
        assert_eq!((w.count(), w.newest(1070)), (2, Some(1000)));
        w.shift(400);
        assert_eq!((w.count(), w.newest(1470)), (0, None));
    }

    #[test]
    fn masks_and_bytes() {
        let all = Window::from_epoch(500, 0);
        assert_eq!(all.count(), 333);
        assert_eq!(Window::from_epoch(500, 491).count(), 10);
        assert_eq!(Window::from_epoch(500, 501).count(), 0);
        let mut w = Window::default();
        w.set(500, 495);
        w.set(500, 480);
        assert_eq!(w.and(&Window::from_epoch(500, 491)).count(), 1);
        assert_eq!(Window::from_epoch(500, 491).minus(&w).count(), 9);
        assert_eq!(Window::from_bytes(&w.to_bytes()), Some(w));
        let mut full = all;
        full.shift(1);
        assert_eq!(full.count(), 332);
    }
}
