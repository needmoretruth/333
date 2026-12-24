//! What this node carries for others (spec/messages.md 7.1 and 8): one file per
//! class, appended to, and an index of it in memory; and what goes first when the
//! room the user gave is full.
//!
//! A record is `length u32 BE | number u64 BE | work u8 | the item`. An item let go
//! leaves a record of length 0 whose 16 bytes are its id, and its bytes until a
//! quarter of the file is such; then the rest is copied to a new file that takes its
//! place. Nothing here is the user's own: a record lost in a power cut comes back
//! from the other nodes.

use n333_letter::{Card, Class, ItemId, KEYS_DAYS, Keys, LETTER_DAYS, Letter, New, Post, Slot, day, id, in_time, place};
use n333_wire::Identity;
use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::fs::{File, OpenOptions};
use std::io::{self, BufReader, BufWriter, Read, Seek, SeekFrom, Write};
use std::path::{Path, PathBuf};

const CLASSES: [Class; 4] = [Class::Card, Class::Keys, Class::Letter, Class::Post];
const HEAD: usize = 13;
/// The length of a record that says an item was let go.
const GONE: usize = HEAD + 16;
/// The largest item: a letter of 64 KiB.
pub(crate) const ITEM_MAX: usize = 65_536;
/// A file is not copied for less than this.
const DEAD_LEAST: u64 = 1_000_000;

/// One item, as the index knows it.
#[derive(Clone, Debug)]
pub(crate) struct Entry {
    /// Its number in the order things came, kept over restarts.
    pub n: u64,
    pub class: Class,
    pub work: u8,
    pub size: u32,
    pub day: u32,
    /// Its place in the list told to others; 0 while it is held back.
    pub seq: u64,
    /// When an item held back is told.
    pub show_at: u64,
    /// Whose, when it says.
    pub name: Option<Identity>,
    /// Its place on the ring, as far as it says.
    pub slot: Slot,
    at: u64,
}

/// The card and keys carried of a name.
#[derive(Clone, Debug)]
pub(crate) struct Held {
    pub card: ItemId,
    pub made: u64,
    /// The key its letters are written with, and the one of the card before.
    pub seal: [u8; 32],
    pub before: Option<[u8; 32]>,
    pub keys: Option<(ItemId, u32)>,
    day: u32,
}

/// What the order of dropping goes by.
pub(crate) trait Rank {
    /// Whether a name is a believer, as far as the node knows.
    fn believes(&self, name: &Identity) -> bool;
    /// Whether the node watches it.
    fn watched(&self, name: &Identity) -> bool;
    /// Whether the user wrote to it or accepted it.
    fn mine(&self, name: &Identity) -> bool;
}

struct Log {
    path: PathBuf,
    file: File,
    len: u64,
    dead: u64,
}

/// Everything carried.
pub(crate) struct Store {
    logs: BTreeMap<Class, Log>,
    pub items: HashMap<ItemId, Entry>,
    by_seq: BTreeMap<u64, ItemId>,
    back: BTreeSet<ItemId>,
    /// The letters in the order they go when room runs out.
    letters: BTreeSet<(i16, ItemId)>,
    pub names: HashMap<Identity, Held>,
    bytes: BTreeMap<Class, u64>,
    next_n: u64,
    next_seq: u64,
    pub room: u64,
}

/// Whether a node that carries by `theirs` carries what stands at `slot`: they
/// agree in the bits both have.
pub(crate) fn agrees(slot: Slot, theirs: Slot) -> bool {
    let bits = u32::from(slot.bits.min(theirs.bits).min(32));
    bits == 0 || (slot.place ^ theirs.place) >> (32 - bits) == 0
}

/// Where an item stands: a letter says; a card and keys by their name; a post is
/// for everybody.
fn slot_of(class: Class, bytes: &[u8], name: Option<Identity>) -> Slot {
    match (class, name) {
        (Class::Letter, _) => Letter::read(bytes).map_or(Slot::default(), |l| l.slot),
        (Class::Card | Class::Keys, Some(n)) => Slot { bits: 32, place: place(&n, 32) },
        _ => Slot::default(),
    }
}

/// What an item says of itself: whose it is and the day it ages from.
pub(crate) fn describe(class: Class, bytes: &[u8]) -> Option<(Option<Identity>, u32)> {
    match class {
        Class::Card => Card::read(bytes).and_then(|c| Some((Some(c.name()?), day(c.made())))),
        Class::Keys => Keys::read(bytes).map(|k| (Some(*k.name()), k.day())),
        Class::Letter => Letter::read(bytes).map(|l| (None, l.day)),
        Class::Post => Post::read(bytes).map(|p| (Some(*p.name()), p.day())),
    }
}

const fn life(class: Class) -> u32 {
    match class {
        Class::Card | Class::Keys => KEYS_DAYS,
        Class::Letter | Class::Post => LETTER_DAYS,
    }
}

const fn file_name(class: Class) -> &'static str {
    match class {
        Class::Card => "cards",
        Class::Keys => "keys",
        Class::Letter => "letters",
        Class::Post => "posts",
    }
}

fn open(path: &Path) -> io::Result<File> {
    if !path.exists() {
        drop(n333_modkit::os::create_private(path)?);
    }
    OpenOptions::new().read(true).append(true).open(path)
}

/// How a letter or a post of `work` and `size` stands among the others: a bigger
/// one needs more.
fn worth(work: u8, size: u32) -> i16 {
    i16::from(work) - i16::try_from((size.max(2048) / 2048).ilog2()).unwrap_or(0)
}

impl Store {
    /// Opens what is carried in `dir`, without what is too old on `today`.
    pub(crate) fn load(dir: &Path, room: u64, today: u32) -> io::Result<Self> {
        std::fs::create_dir_all(dir)?;
        let mut s = Self {
            logs: BTreeMap::new(),
            items: HashMap::new(),
            by_seq: BTreeMap::new(),
            back: BTreeSet::new(),
            letters: BTreeSet::new(),
            names: HashMap::new(),
            bytes: BTreeMap::new(),
            next_n: 1,
            next_seq: 1,
            room,
        };
        for class in CLASSES {
            let path = dir.join(file_name(class));
            let _ = std::fs::remove_file(path.with_extension("new"));
            let file = open(&path)?;
            let whole = s.read(class, &file, today)?;
            if whole < file.metadata()?.len() {
                n333_modkit::os::shorten(&path, whole)?;
            }
            let live = s.bytes.get(&class).copied().unwrap_or(0);
            s.logs.insert(class, Log { path, file, len: whole, dead: whole.saturating_sub(live) });
        }
        s.expire(today);
        Ok(s)
    }

    /// Reads one file into the index; how much of it is whole records.
    fn read(&mut self, class: Class, file: &File, today: u32) -> io::Result<u64> {
        let mut r = BufReader::new(file);
        let mut at = 0u64;
        let mut head = [0u8; HEAD];
        while r.read_exact(&mut head).is_ok() {
            let (len, rest) = head.split_first_chunk::<4>().ok_or(io::ErrorKind::InvalidData)?;
            let (n, work) = (rest.first_chunk::<8>().map_or(0, |b| u64::from_be_bytes(*b)), rest.last().copied().unwrap_or(0));
            let len = u32::from_be_bytes(*len) as usize;
            if len == 0 {
                let mut gone = [0u8; 16];
                if r.read_exact(&mut gone).is_err() {
                    break;
                }
                self.forget(&gone);
                at += GONE as u64;
                continue;
            }
            let mut bytes = vec![0u8; len.min(ITEM_MAX)];
            if len > ITEM_MAX || r.read_exact(&mut bytes).is_err() {
                break;
            }
            self.next_n = self.next_n.max(n.saturating_add(1));
            if let Some((name, d)) = describe(class, &bytes).filter(|(_, d)| in_time(*d, today, life(class))) {
                self.index(class, &bytes, Entry { n, class, work, size: len as u32, day: d, seq: 0, show_at: 0, name, slot: slot_of(class, &bytes, name), at });
            }
            at += (HEAD + len) as u64;
        }
        Ok(at)
    }

    /// Puts an item in the index, told to others unless `show_at` holds it back.
    /// A name's newer card or keys take the place of its older ones.
    fn index(&mut self, class: Class, bytes: &[u8], mut e: Entry) {
        let item = id(class, bytes);
        if self.items.contains_key(&item) {
            return;
        }
        match (class, e.name) {
            (Class::Card, Some(name)) => {
                let Some(card) = Card::read(bytes) else { return };
                if self.names.get(&name).is_some_and(|h| h.made >= card.made()) {
                    return;
                }
                let before = self.drop_name(&name).map(|h| h.seal);
                self.names.insert(name, Held { card: item, made: card.made(), seal: *card.seal(), before, keys: None, day: e.day });
            }
            (Class::Keys, Some(name)) => {
                let Some(keys) = Keys::read(bytes) else { return };
                let Some(h) = self.names.get_mut(&name).filter(|h| h.card == *keys.card() && h.keys.is_none_or(|(_, d)| d < keys.day())) else { return };
                let old = h.keys.replace((item, keys.day()));
                h.day = h.day.max(keys.day());
                if let Some((old, _)) = old {
                    self.forget(&old);
                }
            }
            _ => {}
        }
        if e.show_at == 0 {
            e.seq = self.next_seq;
            self.next_seq += 1;
            self.by_seq.insert(e.seq, item);
        } else {
            self.back.insert(item);
        }
        *self.bytes.entry(class).or_default() += (HEAD as u64) + u64::from(e.size);
        if class == Class::Letter {
            self.letters.insert((worth(e.work, e.size), item));
        }
        self.items.insert(item, e);
    }

    /// Takes an item out of the index.
    fn forget(&mut self, item: &ItemId) {
        let Some(e) = self.items.remove(item) else { return };
        self.by_seq.remove(&e.seq);
        self.back.remove(item);
        self.letters.remove(&(worth(e.work, e.size), *item));
        let size = (HEAD as u64) + u64::from(e.size);
        if let Some(b) = self.bytes.get_mut(&e.class) {
            *b = b.saturating_sub(size);
        }
        if let Some(l) = self.logs.get_mut(&e.class) {
            l.dead += size;
            // Without it the item is only back after a restart, and goes again.
            if l.file.write_all(&[&[0u8; HEAD][..], item].concat()).is_ok() {
                l.len += GONE as u64;
                l.dead += GONE as u64;
            } else {
                let _ = n333_modkit::os::shorten(&l.path, l.len);
            }
        }
    }

    /// Drops the card and keys of a name.
    pub(crate) fn drop_name(&mut self, name: &Identity) -> Option<Held> {
        let h = self.names.remove(name)?;
        self.forget(&h.card);
        if let Some((keys, _)) = h.keys {
            self.forget(&keys);
        }
        Some(h)
    }

    /// Bytes of a class, the room for it, and how many.
    pub(crate) fn held(&self, class: Class) -> (usize, u64) {
        (self.items.values().filter(|e| e.class == class).count(), self.bytes.get(&class).copied().unwrap_or(0))
    }

    /// The room of the classes that share it with `class`, and what they take.
    fn share(&self, class: Class) -> (u64, u64) {
        let b = |c| self.bytes.get(&c).copied().unwrap_or(0);
        match class {
            Class::Letter => (self.room / 2, b(Class::Letter)),
            Class::Post => (self.room / 4, b(Class::Post)),
            Class::Card | Class::Keys => (self.room / 4, b(Class::Card) + b(Class::Keys)),
        }
    }

    /// Whether names that are not believers fill more than half of the posts:
    /// theirs then go first, else the believers'.
    fn crowded(&self, rank: &dyn Rank) -> bool {
        let others: u64 = self.items.values().filter(|e| e.class == Class::Post && !e.name.is_some_and(|n| rank.believes(&n))).map(|e| u64::from(e.size)).sum();
        others * 2 > self.share(Class::Post).1
    }

    fn post_order(e: &Entry, item: ItemId, crowd: bool, rank: &dyn Rank) -> (bool, i16, ItemId) {
        (e.name.is_some_and(|n| rank.believes(&n)) == crowd, worth(e.work, e.size), item)
    }

    /// The letter or post that goes first, if the new one `e` stands above it.
    fn below(&self, e: &Entry, item: ItemId, rank: &dyn Rank) -> Option<ItemId> {
        if e.class == Class::Letter {
            return self.letters.first().filter(|f| (worth(e.work, e.size), item) > **f).map(|(_, i)| *i);
        }
        let crowd = self.crowded(rank);
        let first = self.items.iter().filter(|(_, e)| e.class == Class::Post).map(|(i, e)| Self::post_order(e, *i, crowd, rank)).min()?;
        (Self::post_order(e, item, crowd, rank) > first).then_some(first.2)
    }

    /// Makes room for an item, or says there is none it deserves.
    fn make_room(&mut self, e: &Entry, item: ItemId, rank: &dyn Rank) -> bool {
        loop {
            let (room, used) = self.share(e.class);
            if used + (HEAD as u64) + u64::from(e.size) <= room {
                return true;
            }
            if e.class.earns() {
                let Some(victim) = self.below(e, item, rank) else { return false };
                self.forget(&victim);
            } else {
                // Cards and keys go by name: those the node does not watch, then
                // the oldest; never the user's own.
                let grade = |n: &Identity, day: u32| (rank.mine(n), rank.watched(n), day);
                let Some(victim) = self.names.iter().filter(|(n, _)| e.name != Some(**n)).min_by_key(|(n, h)| (grade(n, h.day), n.0)).map(|(n, h)| (*n, h.day))
                else {
                    return false;
                };
                let Some(name) = e.name else { return false };
                if rank.mine(&victim.0) || grade(&name, e.day) < grade(&victim.0, victim.1) {
                    return false;
                }
                self.drop_name(&victim.0);
            }
        }
    }

    /// Drops what is past the room, once the user gave less.
    pub(crate) fn shrink(&mut self, rank: &dyn Rank) {
        for class in [Class::Letter, Class::Post, Class::Card] {
            loop {
                let (room, used) = self.share(class);
                if used <= room {
                    break;
                }
                let first = match class {
                    Class::Letter => self.letters.first().map(|(_, i)| *i),
                    Class::Post => {
                        let crowd = self.crowded(rank);
                        self.items.iter().filter(|(_, e)| e.class == class).map(|(i, e)| Self::post_order(e, *i, crowd, rank)).min().map(|f| f.2)
                    }
                    _ => {
                        let last = self.names.iter().filter(|(n, _)| !rank.mine(n)).min_by_key(|(n, h)| (rank.watched(n), h.day, n.0)).map(|(n, _)| *n);
                        last.and_then(|n| self.drop_name(&n)).map(|h| h.card)
                    }
                };
                let Some(first) = first else { break };
                self.forget(&first);
            }
        }
        CLASSES.into_iter().for_each(|c| self.tidy(c));
    }

    /// Whether an item another node lists would be kept: not here, and room.
    pub(crate) fn wants(&self, new: &New) -> bool {
        let Some(class) = Class::of(new.class) else { return false };
        if self.items.contains_key(&new.id) || new.size as usize > ITEM_MAX {
            return false;
        }
        let (room, used) = self.share(class);
        if used + (HEAD as u64) + u64::from(new.size) <= room || !class.earns() {
            return true;
        }
        // A post's writer is not in the list: it is judged once it is here.
        class == Class::Post || self.letters.first().is_some_and(|f| (worth(new.work, new.size), new.id) > *f)
    }

    /// The least work a letter of 2 KiB needs to be kept now.
    pub(crate) fn floor(&self) -> u8 {
        let (room, used) = self.share(Class::Letter);
        if used + (ITEM_MAX as u64) <= room {
            return 0;
        }
        self.letters.first().map_or(0, |(w, _)| u8::try_from(w + 1).unwrap_or(0))
    }

    /// Keeps an item that was checked; `show_at` holds it back from others until
    /// then (0: told at once). `false` when it is here, or too old, or there is no
    /// room it deserves.
    pub(crate) fn insert(&mut self, class: Class, bytes: &[u8], work: u8, show_at: u64, today: u32, rank: &dyn Rank) -> bool {
        let Some((name, d)) = describe(class, bytes).filter(|(_, d)| in_time(*d, today, life(class))) else { return false };
        let item = id(class, bytes);
        let mut e = Entry { n: self.next_n, class, work, size: bytes.len() as u32, day: d, seq: 0, show_at, name, slot: slot_of(class, bytes, name), at: 0 };
        if self.items.contains_key(&item) || !self.make_room(&e, item, rank) {
            return false;
        }
        let Some(log) = self.logs.get_mut(&class) else { return false };
        let mut record = Vec::with_capacity(HEAD + bytes.len());
        record.extend_from_slice(&e.size.to_be_bytes());
        record.extend_from_slice(&e.n.to_be_bytes());
        record.push(work);
        record.extend_from_slice(bytes);
        if log.file.write_all(&record).is_err() {
            // A full disk: what was half written goes, and the item with it.
            let _ = n333_modkit::os::shorten(&log.path, log.len);
            return false;
        }
        e.at = log.len;
        log.len += record.len() as u64;
        self.next_n += 1;
        self.index(class, bytes, e);
        if !self.items.contains_key(&item) {
            // An older card or older keys of a name whose newer ones are here.
            if let Some(l) = self.logs.get_mut(&class) {
                l.dead += record.len() as u64;
            }
            return false;
        }
        self.tidy(class);
        true
    }

    /// The bytes of an item.
    pub(crate) fn get(&mut self, item: &ItemId) -> Option<Vec<u8>> {
        let e = self.items.get(item)?;
        let log = self.logs.get_mut(&e.class)?;
        let mut out = vec![0u8; e.size as usize];
        log.file.seek(SeekFrom::Start(e.at + HEAD as u64)).ok()?;
        log.file.read_exact(&mut out).ok()?;
        (id(e.class, &out) == *item).then_some(out)
    }

    /// Tells an item held back from now on.
    pub(crate) fn show(&mut self, item: &ItemId) -> bool {
        if !self.back.remove(item) {
            return false;
        }
        let seq = self.next_seq;
        if let Some(e) = self.items.get_mut(item) {
            (e.seq, e.show_at) = (seq, 0);
            self.next_seq += 1;
            self.by_seq.insert(seq, *item);
        }
        true
    }

    /// Tells those whose time came; whether there were any.
    pub(crate) fn show_due(&mut self, now: u64) -> bool {
        let due: Vec<ItemId> = self.back.iter().filter(|i| self.items.get(*i).is_none_or(|e| e.show_at <= now)).copied().collect();
        for i in &due {
            self.show(i);
        }
        !due.is_empty()
    }

    /// The list others read, from after `seq`, at most `most` of it, what stands in
    /// the reader's part; with its last number.
    pub(crate) fn page(&self, seq: u64, most: usize, theirs: Slot) -> (u64, Vec<New>) {
        let mut last = seq;
        let items = self
            .by_seq
            .range(seq.saturating_add(1)..)
            .take(most)
            .filter_map(|(s, i)| {
                last = *s;
                self.items.get(i).filter(|e| agrees(e.slot, theirs)).map(|e| New { id: *i, class: e.class.number(), size: e.size, work: e.work })
            })
            .collect();
        (last, items)
    }

    /// The posts after number `n`, oldest first.
    pub(crate) fn posts(&self, after: u64) -> Vec<(u64, ItemId)> {
        let mut out: Vec<(u64, ItemId)> = self.items.iter().filter(|(_, e)| e.class == Class::Post && e.n > after).map(|(i, e)| (e.n, *i)).collect();
        out.sort_unstable();
        out
    }

    /// Drops what is too old. A card lives as long as the newest keys under it.
    pub(crate) fn expire(&mut self, today: u32) {
        let old: Vec<ItemId> = self.items.iter().filter(|(_, e)| e.class.earns() && !in_time(e.day, today, LETTER_DAYS)).map(|(i, _)| *i).collect();
        old.iter().for_each(|i| self.forget(i));
        let old: Vec<Identity> = self.names.iter().filter(|(_, h)| !in_time(h.day, today, KEYS_DAYS)).map(|(n, _)| *n).collect();
        for n in &old {
            let _ = self.drop_name(n);
        }
        CLASSES.into_iter().for_each(|c| self.tidy(c));
    }

    /// Copies a file without what was let go, once that is a quarter of it.
    fn tidy(&mut self, class: Class) {
        if self.logs.get(&class).is_some_and(|l| l.dead >= DEAD_LEAST && l.dead * 4 > l.len) {
            // On an error the old file stays, whole.
            let _ = self.copy(class);
        }
    }

    fn copy(&mut self, class: Class) -> io::Result<()> {
        let log = self.logs.get_mut(&class).ok_or(io::ErrorKind::NotFound)?;
        let new = log.path.with_extension("new");
        let _ = std::fs::remove_file(&new);
        let mut w = BufWriter::new(n333_modkit::os::create_private(&new)?);
        let mut live: Vec<(ItemId, u64, u32)> = self.items.iter().filter(|(_, e)| e.class == class).map(|(i, e)| (*i, e.at, e.size)).collect();
        live.sort_unstable_by_key(|(_, at, _)| *at);
        let mut moved = Vec::with_capacity(live.len());
        let mut len = 0u64;
        let mut record = Vec::new();
        for (item, at, size) in live {
            record.resize(HEAD + size as usize, 0);
            log.file.seek(SeekFrom::Start(at))?;
            log.file.read_exact(&mut record)?;
            w.write_all(&record)?;
            moved.push((item, len));
            len += record.len() as u64;
        }
        w.into_inner().map_err(io::IntoInnerError::into_error)?.sync_all()?;
        std::fs::rename(&new, &log.path)?;
        log.file = open(&log.path)?;
        (log.len, log.dead) = (len, 0);
        for (item, at) in moved {
            if let Some(e) = self.items.get_mut(&item) {
                e.at = at;
            }
        }
        Ok(())
    }

    /// Everything carried and told, for a file to hand on by hand.
    pub(crate) fn all(&self) -> Vec<(Class, ItemId)> {
        let mut out: Vec<(Class, ItemId)> = self.items.iter().filter(|(_, e)| e.seq > 0).map(|(i, e)| (e.class, *i)).collect();
        out.sort_unstable();
        out
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;
    use n333_letter::{SIZES, set_nonce};

    struct Nobody;
    impl Rank for Nobody {
        fn believes(&self, _: &Identity) -> bool {
            false
        }
        fn watched(&self, _: &Identity) -> bool {
            false
        }
        fn mine(&self, _: &Identity) -> bool {
            false
        }
    }

    fn letter(n: u32, size: usize) -> Vec<u8> {
        let mut b = vec![0u8; size];
        let said = [&[1][..], &100u32.to_be_bytes(), &[0; 15], &n.to_be_bytes()].concat();
        b.iter_mut().zip(said).for_each(|(b, s)| *b = s);
        b
    }

    fn dir(name: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("n333-mail-store-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        d
    }

    #[test]
    fn a_flood_of_little_work_pushes_out_only_its_like() {
        let d = dir("flood");
        // Room for some 60 letters of 2 KiB.
        let mut s = Store::load(&d, 250_000, 100).unwrap();
        let good: Vec<Vec<u8>> = (0..20).map(|n| letter(n, SIZES[0])).collect();
        for g in &good {
            assert!(s.insert(Class::Letter, g, 8, 0, 100, &Nobody));
        }
        for n in 1000..3000 {
            s.insert(Class::Letter, &letter(n, SIZES[0]), 3, 0, 100, &Nobody);
        }
        assert!(good.iter().all(|g| s.items.contains_key(&id(Class::Letter, g))));
        let (count, bytes) = s.held(Class::Letter);
        assert!(count > 50 && bytes <= 125_000, "{count} {bytes}");
        assert_eq!(s.floor(), 4);
        assert!(std::fs::metadata(d.join("letters")).unwrap().len() < 1_300_000, "the file is copied without the dropped");
        // What the list told is what is read back, by a store opened again too.
        let (_, items) = s.page(0, 1000, Slot::default());
        assert_eq!(items.len(), count);
        assert!(items.iter().all(|i| s.get(&i.id).is_some()));
        drop(s);
        let mut s = Store::load(&d, 250_000, 100).unwrap();
        assert_eq!(s.held(Class::Letter), (count, bytes));
        assert!(good.iter().all(|g| s.get(&id(Class::Letter, g)).as_ref() == Some(g)));
        // Given less room, it keeps what was worked for most.
        s.room = 100_000;
        s.shrink(&Nobody);
        assert!(s.held(Class::Letter).1 <= 50_000 && good.iter().all(|g| s.items.contains_key(&id(Class::Letter, g))));
        // A month later nothing is left.
        s.expire(131);
        assert_eq!(s.held(Class::Letter), (0, 0));
        std::fs::remove_dir_all(&d).unwrap();
    }

    #[test]
    fn parts_of_the_ring_agree_in_the_bits_both_say() {
        let at = |bits, place| Slot { bits, place };
        assert!(agrees(at(0, 0), at(4, 0xf000_0000)) && agrees(at(2, 0xc000_0000), at(4, 0xf000_0000)));
        assert!(!agrees(at(2, 0x4000_0000), at(4, 0xf000_0000)) && agrees(at(32, 0xf123_4567), at(4, 0xf000_0000)));
    }

    #[test]
    fn what_is_held_back_is_not_told() {
        let d = dir("back");
        let mut s = Store::load(&d, 1_000_000, 100).unwrap();
        let (a, mut b) = (letter(1, SIZES[0]), letter(2, SIZES[0]));
        s.insert(Class::Letter, &a, 0, 500, 100, &Nobody);
        s.insert(Class::Letter, &b, 0, 0, 100, &Nobody);
        set_nonce(&mut b, 9);
        assert!(!s.insert(Class::Letter, &b, 0, 0, 100, &Nobody), "another nonce is no other letter");
        assert_eq!(s.page(0, 10, Slot::default()).1.len(), 1);
        assert!(!s.show_due(499) && s.show_due(500));
        assert_eq!((s.page(0, 10, Slot::default()).1.len(), s.page(1, 10, Slot::default()).1.len(), s.page(0, 10, Slot::default()).0), (2, 1, 2));
        std::fs::write(d.join("letters"), [std::fs::read(d.join("letters")).unwrap(), vec![0, 0, 8]].concat()).unwrap();
        drop(s);
        let s = Store::load(&d, 1_000_000, 100).unwrap();
        assert_eq!(s.held(Class::Letter).0, 2, "a torn end is cut off");
        std::fs::remove_dir_all(&d).unwrap();
    }
}
