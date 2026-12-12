//! The journal's layout on raw NOR flash: blocks, and entries inside them.
//!
//! NOR flash is erased 4 KB at a time to all ones and written by clearing bits, so
//! a store on it appends and never rewrites. The journal's region is cut into
//! [`BLOCK`]s of 64 KB: a block is opened with a header carrying a sequence
//! number, filled with entries, and erased whole when the journal copies what is
//! still alive out of it (`journal`). 64 KB holds two signed records of 30 KB,
//! so no entry is split across blocks; the space left at a block's end when the
//! next entry does not fit is the price.
//!
//! An entry is a header of [`HEAD`] bytes and its payload. Its last header word is
//! written after the payload: a power cut in between leaves the word erased, and
//! the entry is skipped when the journal is read again.

use alloc::vec::Vec;

/// Bytes of a block: the unit that is erased and reused.
pub const BLOCK: u32 = 64 * 1024;
/// Bytes of the block header (magic, version, sequence number).
pub const BLOCK_HEAD: u32 = 8;
/// Bytes of an entry header.
pub const HEAD: u32 = 24;

const BLOCK_MAGIC: [u8; 3] = *b"3Z1";
const ENTRY_MAGIC: [u8; 2] = [0x33, 0x5a];

/// The flash the journal lives in: one region, a whole number of blocks.
pub trait Flash {
    /// Bytes in the region.
    fn size(&self) -> u32;
    /// Reads `buf.len()` bytes at `at`; false if the flash failed.
    fn read(&self, at: u32, buf: &mut [u8]) -> bool;
    /// Writes onto erased bytes at `at` (both `at` and the length a multiple of
    /// four); false if the flash failed.
    fn write(&mut self, at: u32, data: &[u8]) -> bool;
    /// Erases the block at `at`; false if the flash failed.
    fn erase(&mut self, at: u32) -> bool;
}

/// What an entry is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    /// A record of a log.
    Record = 1,
    /// A named value: a name, then the bytes.
    Put = 2,
    /// A named value removed: a name.
    Remove = 3,
    /// The leaves of an epoch forgotten.
    Forget = 4,
}

/// An entry's header.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Entry {
    /// What it is.
    pub kind: Kind,
    /// The log of a record (`journal::log_tag`).
    pub log: u8,
    /// Payload bytes.
    pub len: u32,
    /// The record's position in its log.
    pub pos: u32,
    /// The epoch of a leaf log or of a Forget.
    pub epoch: u64,
}

/// Rounds up to the flash's word.
#[must_use]
pub const fn align(n: u32) -> u32 {
    n.div_ceil(4) * 4
}

impl Entry {
    /// The header as written first: its last word still erased.
    #[must_use]
    pub fn head(&self) -> [u8; HEAD as usize] {
        let mut h = [0xff; HEAD as usize];
        let parts: [&[u8]; 6] = [&ENTRY_MAGIC, &[self.kind as u8], &[self.log], &self.len.to_le_bytes(), &self.pos.to_le_bytes(), &self.epoch.to_le_bytes()];
        let mut at = 0;
        for p in parts {
            if let Some(dst) = h.get_mut(at..at + p.len()) {
                dst.copy_from_slice(p);
            }
            at += p.len();
        }
        h
    }

    /// Bytes the entry takes in its block.
    #[must_use]
    pub const fn span(&self) -> u32 {
        HEAD + align(self.len)
    }

    /// Reads a header: `None` for erased flash or garbage (the end of the block);
    /// `Some((entry, whole))`, `whole` false for an entry cut by a power loss.
    #[must_use]
    pub fn parse(h: &[u8; HEAD as usize]) -> Option<(Self, bool)> {
        let word = |a: usize| h.get(a..a + 4).and_then(|s| s.try_into().ok()).map_or(0, u32::from_le_bytes);
        if h.get(..2) != Some(&ENTRY_MAGIC[..]) {
            return None;
        }
        let kind = match h.get(2) {
            Some(1) => Kind::Record,
            Some(2) => Kind::Put,
            Some(3) => Kind::Remove,
            Some(4) => Kind::Forget,
            _ => return None,
        };
        let epoch = h.get(12..20).and_then(|s| s.try_into().ok()).map_or(0, u64::from_le_bytes);
        let e = Self { kind, log: h.get(3).copied().unwrap_or(0), len: word(4), pos: word(8), epoch };
        (e.span() <= BLOCK - BLOCK_HEAD).then_some((e, word(20) == 0))
    }
}

/// A block's header with sequence number `seq`.
#[must_use]
pub fn block_head(seq: u32) -> [u8; BLOCK_HEAD as usize] {
    let mut h = [0xff; BLOCK_HEAD as usize];
    let (magic, rest) = h.split_at_mut(3);
    magic.copy_from_slice(&BLOCK_MAGIC);
    if let Some(dst) = rest.get_mut(1..5) {
        dst.copy_from_slice(&seq.to_le_bytes());
    }
    h
}

/// The sequence number of the block at `at`; `None` for an erased or foreign one.
#[must_use]
pub fn block_seq(flash: &impl Flash, at: u32) -> Option<u32> {
    let mut h = [0u8; BLOCK_HEAD as usize];
    if !flash.read(at, &mut h) || h.get(..3) != Some(&BLOCK_MAGIC[..]) {
        return None;
    }
    h.get(4..8).and_then(|s| s.try_into().ok()).map(u32::from_le_bytes)
}

/// The entries of the block at `at`: each one's offset in the region, its header
/// and whether it is whole; and where the next entry would go.
#[must_use]
pub fn entries(flash: &impl Flash, at: u32) -> (Vec<(u32, Entry, bool)>, u32) {
    let mut out = Vec::new();
    let mut off = BLOCK_HEAD;
    while off + HEAD <= BLOCK {
        let mut h = [0u8; HEAD as usize];
        if !flash.read(at + off, &mut h) {
            break;
        }
        let Some((e, whole)) = Entry::parse(&h) else { break };
        if off + e.span() > BLOCK {
            break;
        }
        out.push((at + off, e, whole));
        off += e.span();
    }
    (out, off)
}

/// Flash in memory, which behaves like NOR (writes only clear bits), for tests
/// and for the computer side.
#[derive(Clone, Debug)]
pub struct MemFlash {
    bytes: Vec<u8>,
    /// Writes left before the flash "loses power" and fails every write.
    pub writes_left: Option<u32>,
    /// Blocks erased so far.
    pub erased: u32,
}

impl MemFlash {
    /// Erased flash of `blocks` blocks.
    #[must_use]
    pub fn new(blocks: u32) -> Self {
        Self { bytes: alloc::vec![0xff; (blocks * BLOCK) as usize], writes_left: None, erased: 0 }
    }

    /// Flash holding `bytes`, as [`Self::bytes`] gave them (a browser tab keeps
    /// its node's journal so between visits). `None` unless they are whole blocks.
    #[must_use]
    pub fn from_bytes(bytes: Vec<u8>) -> Option<Self> {
        (!bytes.is_empty() && bytes.len().is_multiple_of(BLOCK as usize)).then_some(Self { bytes, writes_left: None, erased: 0 })
    }

    /// Everything on it.
    #[must_use]
    pub fn bytes(&self) -> &[u8] {
        &self.bytes
    }
}

impl Flash for MemFlash {
    fn size(&self) -> u32 {
        u32::try_from(self.bytes.len()).unwrap_or(0)
    }

    fn read(&self, at: u32, buf: &mut [u8]) -> bool {
        let at = at as usize;
        self.bytes.get(at..at + buf.len()).map(|s| buf.copy_from_slice(s)).is_some()
    }

    fn write(&mut self, at: u32, data: &[u8]) -> bool {
        if self.writes_left == Some(0) || !at.is_multiple_of(4) || !data.len().is_multiple_of(4) {
            return false;
        }
        self.writes_left = self.writes_left.map(|w| w - 1);
        let at = at as usize;
        let Some(dst) = self.bytes.get_mut(at..at + data.len()) else { return false };
        for (d, s) in dst.iter_mut().zip(data) {
            *d &= *s;
        }
        true
    }

    fn erase(&mut self, at: u32) -> bool {
        let at = at as usize;
        let Some(dst) = self.bytes.get_mut(at..at + BLOCK as usize) else { return false };
        dst.fill(0xff);
        self.erased += 1;
        true
    }
}
