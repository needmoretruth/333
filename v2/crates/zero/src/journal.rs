//! The engine's journal on the board's raw flash.
//!
//! A board has 12.8 MB, and at K = 300 the address records alone are 9 MB, the
//! leaves of one epoch 30 KB and the watch table rewritten each epoch. So this
//! journal reuses its space: entries are appended to [`BLOCK`]s (`flash`), and
//! when only [`RESERVE`] erased blocks are left, the oldest block's live entries
//! are copied to the newest and the block is erased.
//!
//! An entry is live while the index in memory points at it: a record of a log not
//! forgotten and not let go by the engine ([`Journal::keep`]), the newest value
//! of a name. An address record also dies when a newer one of the same identity
//! arrives (a node re-signs its record every 99 epochs, so keeping each would fill
//! any flash); the engine reads records only by the position it holds, which is
//! the newest's. Positions stay what they were when a record moves: the index
//! maps them to where the bytes are now.
//!
//! The index costs 20 bytes a record in memory (about 25 KB at K = 300).

use crate::flash::{self, BLOCK, BLOCK_HEAD, Entry, Flash, HEAD, Kind, align};
use alloc::collections::BTreeMap;
use alloc::string::String;
use alloc::vec;
use alloc::vec::Vec;
use n333_engine::{Journal, Log};
use n333_wire::Inception;

/// Blocks kept erased so that copying out of the oldest block always has room.
pub const RESERVE: usize = 2;
/// Bytes copied at a time when an entry moves.
const COPY: usize = 4096;
/// Bytes of an address record read to learn whose it is.
const OWNER_PREFIX: u32 = 1024;

/// Where a record is.
#[derive(Clone, Copy, Debug)]
struct Rec {
    pos: u32,
    at: u32,
    len: u32,
    /// The first 8 bytes of the identity of an address record (0 for others).
    who: u64,
}

/// A log's number on flash, and the epoch of a leaf log.
const fn tag(log: Log) -> (u8, u64) {
    match log {
        Log::Inception => (0, 0),
        Log::Address => (1, 0),
        Log::Batch => (2, 0),
        Log::Equivocation => (3, 0),
        Log::Leaves(e) => (4, e),
        Log::Rotation => (5, 0),
        Log::Bridge => (6, 0),
        Log::Crossing => (7, 0),
    }
}

const fn untag(t: u8, epoch: u64) -> Option<Log> {
    Some(match t {
        0 => Log::Inception,
        1 => Log::Address,
        2 => Log::Batch,
        3 => Log::Equivocation,
        4 => Log::Leaves(epoch),
        5 => Log::Rotation,
        6 => Log::Bridge,
        7 => Log::Crossing,
        _ => return None,
    })
}

/// Whose an address record is, from its first bytes (0 if they do not say).
fn owner(prefix: &[u8]) -> u64 {
    let Ok((body, _)) = postcard::take_from_bytes::<Vec<u8>>(prefix) else { return 0 };
    let Ok(a) = n333_wire::decode::<n333_msg::Address>(&body) else { return 0 };
    Inception::from_bytes(&a.inception).map_or(0, |i| i.identity().0.first_chunk::<8>().map_or(0, |b| u64::from_be_bytes(*b)))
}

/// The journal.
#[derive(Debug)]
pub struct FlashJournal<F: Flash> {
    flash: F,
    /// Each block's sequence number; 0 for a free one.
    seqs: Vec<u32>,
    next_seq: u32,
    /// The block being filled and the offset of its next entry.
    head: Option<(usize, u32)>,
    logs: BTreeMap<Log, Vec<Rec>>,
    next: BTreeMap<Log, u32>,
    /// Each name's entry and its value's length.
    values: BTreeMap<String, (u32, u32)>,
    /// Copying out of the oldest block: the reserve may be used.
    moving: bool,
    /// Writes that failed (flash full or broken), for the board's status.
    pub failures: u32,
}

impl<F: Flash> FlashJournal<F> {
    /// Opens the journal on `flash`, reading every block's entries into the index.
    /// Blocks that are not the journal's (a fresh or reused flash) count as free.
    pub fn open(flash: F) -> Self {
        let n = (flash.size() / BLOCK) as usize;
        let seqs: Vec<u32> = (0..n).map(|b| flash::block_seq(&flash, b as u32 * BLOCK).unwrap_or(0)).collect();
        let mut j =
            Self { flash, seqs, next_seq: 1, head: None, logs: BTreeMap::new(), next: BTreeMap::new(), values: BTreeMap::new(), moving: false, failures: 0 };
        let mut order: Vec<usize> = (0..n).filter(|b| j.seqs.get(*b).is_some_and(|s| *s != 0)).collect();
        order.sort_by_key(|b| j.seqs.get(*b).copied().unwrap_or(0));
        for &b in &order {
            let (list, end) = flash::entries(&j.flash, b as u32 * BLOCK);
            for (at, e, whole) in list {
                if whole {
                    j.apply(at, &e);
                }
            }
            j.head = Some((b, end));
        }
        j.next_seq = j.seqs.iter().max().map_or(1, |m| m + 1);
        j
    }

    /// Blocks holding entries, and blocks in all.
    #[must_use]
    pub fn usage(&self) -> (usize, usize) {
        (self.seqs.iter().filter(|s| **s != 0).count(), self.seqs.len())
    }

    /// The flash, for the board's other uses of it.
    pub const fn flash(&self) -> &F {
        &self.flash
    }

    fn read_at(&self, at: u32, len: u32) -> Option<Vec<u8>> {
        let mut buf = vec![0u8; len as usize];
        self.flash.read(at, &mut buf).then_some(buf)
    }

    /// The name of a Put or Remove entry at `at`.
    fn name(&self, at: u32) -> Option<String> {
        let len = self.read_at(at + HEAD, 1)?;
        let name = self.read_at(at + HEAD + 1, u32::from(*len.first()?))?;
        String::from_utf8(name).ok()
    }

    /// Puts what an entry read from flash says into the index.
    fn apply(&mut self, at: u32, e: &Entry) {
        match e.kind {
            Kind::Record => {
                let Some(log) = untag(e.log, e.epoch) else { return };
                let who = if log == Log::Address { self.read_at(at + HEAD, e.len.min(OWNER_PREFIX)).map_or(0, |p| owner(&p)) } else { 0 };
                self.index(log, Rec { pos: e.pos, at, len: e.len, who });
            }
            Kind::Put => {
                if let Some(name) = self.name(at) {
                    let len = e.len.saturating_sub(1 + name.len() as u32);
                    self.values.insert(name, (at, len));
                }
            }
            Kind::Remove => {
                if let Some(name) = self.name(at) {
                    self.values.remove(&name);
                }
            }
            Kind::Forget => {
                self.logs.remove(&Log::Leaves(e.epoch));
            }
        }
    }

    /// Adds a record to the index; a newer address record of the same identity
    /// replaces an older one.
    fn index(&mut self, log: Log, rec: Rec) {
        let recs = self.logs.entry(log).or_default();
        if rec.who != 0 {
            if recs.iter().any(|r| r.who == rec.who && r.pos > rec.pos) {
                return;
            }
            recs.retain(|r| r.who != rec.who);
        }
        match recs.binary_search_by_key(&rec.pos, |r| r.pos) {
            Ok(i) => {
                if let Some(r) = recs.get_mut(i) {
                    *r = rec;
                }
            }
            Err(i) => recs.insert(i, rec),
        }
        let next = self.next.entry(log).or_insert(0);
        *next = (*next).max(rec.pos + 1);
    }

    fn rec(&self, log: Log, pos: u32) -> Option<Rec> {
        let recs = self.logs.get(&log)?;
        recs.binary_search_by_key(&pos, |r| r.pos).ok().and_then(|i| recs.get(i).copied())
    }

    /// Writes an entry whose payload is `parts` one after another; its offset.
    fn write(&mut self, e: &Entry, parts: &[&[u8]]) -> Option<u32> {
        let Some(at) = self.room(e.span()) else { return self.fail() };
        let mut ok = self.flash.write(at, &e.head());
        // Whole words only reach the flash: the parts go through a buffer.
        let mut buf: Vec<u8> = Vec::with_capacity(COPY);
        let mut off = at + HEAD;
        for p in parts {
            let mut rest: &[u8] = p;
            while !rest.is_empty() {
                let (now, later) = rest.split_at((COPY - buf.len()).min(rest.len()));
                buf.extend_from_slice(now);
                rest = later;
                if buf.len() == COPY {
                    ok &= self.flash.write(off, &buf);
                    off += COPY as u32;
                    buf.clear();
                }
            }
        }
        buf.resize(align(buf.len() as u32) as usize, 0xff);
        ok &= buf.is_empty() || self.flash.write(off, &buf);
        ok &= self.flash.write(at + HEAD - 4, &[0; 4]);
        if let Some((_, o)) = self.head.as_mut() {
            *o += e.span();
        }
        if ok { Some(at) } else { self.fail() }
    }

    fn fail<T>(&mut self) -> Option<T> {
        self.failures += 1;
        None
    }

    /// Where an entry of `span` bytes goes: the head block, or a new one, copying
    /// out of the oldest block first when the free ones are down to the reserve.
    fn room(&mut self, span: u32) -> Option<u32> {
        for _ in 0..=self.seqs.len() {
            if let Some((b, off)) = self.head
                && off + span <= BLOCK
            {
                return Some(b as u32 * BLOCK + off);
            }
            let free = self.seqs.iter().filter(|s| **s == 0).count();
            if free > RESERVE || (self.moving && free > 0) {
                self.open_block()?;
            } else if self.moving || !self.collect() {
                return None;
            }
        }
        None
    }

    /// Starts a fresh block after the head (so wear spreads over the flash).
    fn open_block(&mut self) -> Option<()> {
        let n = self.seqs.len();
        let start = self.head.map_or(0, |(b, _)| b + 1);
        let b = (0..n).map(|i| (start + i) % n).find(|b| self.seqs.get(*b) == Some(&0))?;
        let at = b as u32 * BLOCK;
        if !self.erased(at) && !self.flash.erase(at) {
            return None;
        }
        if !self.flash.write(at, &flash::block_head(self.next_seq)) {
            return None;
        }
        *self.seqs.get_mut(b)? = self.next_seq;
        self.next_seq += 1;
        self.head = Some((b, BLOCK_HEAD));
        Some(())
    }

    /// Whether the block at `at` is all ones (a block that is not the journal's
    /// may hold anything).
    fn erased(&self, at: u32) -> bool {
        let mut buf = vec![0u8; COPY];
        (0..BLOCK / COPY as u32).all(|i| self.flash.read(at + i * COPY as u32, &mut buf) && buf.iter().all(|b| *b == 0xff))
    }

    /// Copies the live entries of the oldest block to the head and erases it.
    /// False if there is no block to free, or the copying found no room.
    fn collect(&mut self) -> bool {
        let head = self.head.map(|(b, _)| b);
        let Some(victim) =
            (0..self.seqs.len()).filter(|b| Some(*b) != head && self.seqs.get(*b).is_some_and(|s| *s != 0)).min_by_key(|b| self.seqs.get(*b).copied())
        else {
            return false;
        };
        self.moving = true;
        let (list, _) = flash::entries(&self.flash, victim as u32 * BLOCK);
        let live: Vec<(u32, Entry)> = list.into_iter().filter(|(at, e, whole)| *whole && self.live(*at, e)).map(|(at, e, _)| (at, e)).collect();
        let moved = live.iter().all(|(at, e)| self.carry(*at, e).is_some());
        self.moving = false;
        if !moved || !self.flash.erase(victim as u32 * BLOCK) {
            return false;
        }
        if let Some(s) = self.seqs.get_mut(victim) {
            *s = 0;
        }
        true
    }

    fn live(&self, at: u32, e: &Entry) -> bool {
        match e.kind {
            Kind::Record => untag(e.log, e.epoch).and_then(|log| self.rec(log, e.pos)).is_some_and(|r| r.at == at),
            Kind::Put => self.name(at).and_then(|n| self.values.get(&n).copied()).is_some_and(|(a, _)| a == at),
            Kind::Remove | Kind::Forget => false,
        }
    }

    /// Copies one live entry to the head and points the index at the copy.
    fn carry(&mut self, from: u32, e: &Entry) -> Option<()> {
        let to = self.room(e.span())?;
        let mut ok = self.flash.write(to, &e.head());
        let mut buf = vec![0u8; COPY];
        let mut off = 0;
        while off < align(e.len) {
            let n = (align(e.len) - off).min(COPY as u32);
            let part = buf.get_mut(..n as usize)?;
            ok &= self.flash.read(from + HEAD + off, part) && self.flash.write(to + HEAD + off, part);
            off += n;
        }
        ok &= self.flash.write(to + HEAD - 4, &[0; 4]);
        if let Some((_, o)) = self.head.as_mut() {
            *o += e.span();
        }
        if !ok {
            return self.fail();
        }
        match e.kind {
            Kind::Record => {
                let log = untag(e.log, e.epoch)?;
                let recs = self.logs.get_mut(&log)?;
                let i = recs.binary_search_by_key(&e.pos, |r| r.pos).ok()?;
                recs.get_mut(i)?.at = to;
            }
            _ => {
                let name = self.name(to)?;
                self.values.get_mut(&name)?.0 = to;
            }
        }
        Some(())
    }

    fn named(&mut self, kind: Kind, key: &str, bytes: &[u8]) -> Option<u32> {
        let name_len = u8::try_from(key.len()).ok()?;
        let e = Entry { kind, log: 0, len: 1 + u32::from(name_len) + bytes.len() as u32, pos: 0, epoch: 0 };
        self.write(&e, &[&[name_len], key.as_bytes(), bytes])
    }
}

impl<F: Flash> Journal for FlashJournal<F> {
    fn append(&mut self, log: Log, bytes: &[u8]) -> Option<u32> {
        let pos = self.next.get(&log).copied().unwrap_or(0);
        let (t, epoch) = tag(log);
        let len = u32::try_from(bytes.len()).ok()?;
        let at = self.write(&Entry { kind: Kind::Record, log: t, len, pos, epoch }, &[bytes])?;
        let who = if log == Log::Address { owner(bytes.get(..OWNER_PREFIX as usize).unwrap_or(bytes)) } else { 0 };
        self.index(log, Rec { pos, at, len, who });
        Some(pos)
    }

    fn read(&self, log: Log, at: u32) -> Option<Vec<u8>> {
        let r = self.rec(log, at)?;
        self.read_at(r.at + HEAD, r.len)
    }

    fn size(&self, log: Log, at: u32) -> Option<u32> {
        self.rec(log, at).map(|r| r.len)
    }

    fn positions(&self, log: Log) -> Vec<u32> {
        self.logs.get(&log).map(|r| r.iter().map(|r| r.pos).collect()).unwrap_or_default()
    }

    fn epochs(&self) -> Vec<u64> {
        self.logs.keys().filter_map(|l| if let Log::Leaves(e) = l { Some(*e) } else { None }).collect()
    }

    fn forget(&mut self, epoch: u64) {
        if self.logs.remove(&Log::Leaves(epoch)).is_some() {
            self.next.remove(&Log::Leaves(epoch));
            let _ = self.write(&Entry { kind: Kind::Forget, log: 4, len: 0, pos: 0, epoch }, &[]);
        }
    }

    fn keep(&mut self, log: Log, live: &[u32]) {
        // Dropped from the index, the entries are dead: the next collection of
        // their block leaves them behind. One a reboot finds again before its
        // block was collected is let go at the engine's next call.
        if let Some(recs) = self.logs.get_mut(&log) {
            recs.retain(|r| live.binary_search(&r.pos).is_ok());
        }
    }

    fn put(&mut self, key: &str, bytes: &[u8]) {
        if let Some(at) = self.named(Kind::Put, key, bytes) {
            self.values.insert(key.into(), (at, bytes.len() as u32));
        }
    }

    fn get(&self, key: &str) -> Option<Vec<u8>> {
        let (at, len) = *self.values.get(key)?;
        self.read_at(at + HEAD + 1 + key.len() as u32, len)
    }

    fn remove(&mut self, key: &str) {
        if self.values.remove(key).is_some() {
            let _ = self.named(Kind::Remove, key, &[]);
        }
    }
}

#[cfg(test)]
#[path = "journal_tests.rs"]
mod tests;
