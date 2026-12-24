//! The user's own box: the letters that came and went, one file each, readable
//! only by the owner; and the parts of long ones until all are here.

use crate::own::write_private;
use n333_letter::{Inside, ItemId, day, in_time};
use n333_wire::{Identity, decode, encode, hex};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, HashMap};
use std::io;
use std::path::{Path, PathBuf};

/// Where a letter stands.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) enum State {
    /// Going out: no node holds it yet.
    Waiting,
    /// Going out: this many other nodes said they hold it.
    Carried(u16),
    /// The reader's node answered that it came.
    Arrived,
    /// Going out for half a year with no answer: it is not sent again.
    GaveUp,
    /// Came, and was not read.
    Unread,
    /// Came and was read.
    Read,
}

impl std::fmt::Display for State {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Waiting => f.write_str("waiting"),
            Self::Carried(n) => write!(f, "carried:{n}"),
            Self::Arrived => f.write_str("arrived"),
            Self::GaveUp => f.write_str("gave-up"),
            Self::Unread => f.write_str("unread"),
            Self::Read => f.write_str("read"),
        }
    }
}

/// A letter locked to one name of the reader's.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct Copy {
    pub to: Identity,
    /// The card it was locked under, and when.
    pub card: ItemId,
    pub day: u32,
    pub items: Vec<ItemId>,
    pub held: u16,
}

/// One letter of the box.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct Kept {
    version: u8,
    /// Its number in the box.
    pub n: u64,
    pub letter: [u8; 16],
    pub out: bool,
    /// The other name: who wrote it, or to whom it goes.
    pub name: Identity,
    /// When, by its writer's clock.
    pub at: u64,
    /// When it came here, by this one's.
    pub got: u64,
    pub kind: String,
    pub text: Vec<u8>,
    pub state: State,
    /// The key that wrote it, while that is not known to be the name's.
    pub unchecked: Option<[u8; 32]>,
    /// A letter that came: whether its answer went out.
    pub answered: bool,
    /// Deleted: only its number stays, so that it does not come again.
    pub gone: bool,
    pub copies: Vec<Copy>,
}

impl Kept {
    pub(crate) fn new(out: bool, name: Identity, letter: [u8; 16], at: u64, got: u64, kind: &str, text: Vec<u8>) -> Self {
        let state = if out { State::Waiting } else { State::Unread };
        Self { version: 1, n: 0, letter, out, name, at, got, kind: kind.into(), text, state, unchecked: None, answered: false, gone: false, copies: Vec::new() }
    }
}

/// Parts of a long letter that came so far.
#[derive(Clone, Debug)]
struct Parts {
    of: u16,
    have: BTreeMap<u16, PathBuf>,
    bytes: u64,
    first: u32,
}

/// The box. Texts stay on the disk; the rest of each letter is in memory.
pub(crate) struct Letters {
    dir: PathBuf,
    parts_dir: PathBuf,
    pub all: BTreeMap<u64, Kept>,
    /// The bytes of each text.
    sizes: HashMap<u64, u64>,
    parts: HashMap<(Identity, [u8; 16]), Parts>,
}

/// How long the number of a deleted letter is kept: no sender sends one longer.
const GONE_DAYS: u32 = 200;
/// How long parts wait for the others.
const PARTS_DAYS: u32 = 60;

impl Letters {
    pub(crate) fn load(home: &Path, today: u32) -> io::Result<Self> {
        let (dir, parts_dir) = (home.join("box"), home.join("parts"));
        for d in [&dir, &parts_dir] {
            std::fs::create_dir_all(d)?;
            n333_modkit::os::make_private_dir(d)?;
        }
        let mut s = Self { dir, parts_dir, all: BTreeMap::new(), sizes: HashMap::new(), parts: HashMap::new() };
        for e in std::fs::read_dir(&s.dir)?.flatten() {
            let Some(mut k) = std::fs::read(e.path()).ok().and_then(|b| decode::<Kept>(&b).ok()) else { continue };
            if k.gone && !in_time(day(k.got), today, GONE_DAYS) {
                let _ = std::fs::remove_file(e.path());
                continue;
            }
            s.sizes.insert(k.n, k.text.len() as u64);
            k.text = Vec::new();
            s.all.insert(k.n, k);
        }
        for e in std::fs::read_dir(&s.parts_dir)?.flatten() {
            let inside = std::fs::read(e.path()).ok().and_then(|b| decode::<Inside>(&b).ok());
            match inside.filter(|i| in_time(day(i.at), today, PARTS_DAYS)) {
                Some(i) => s.note(&i, e.path(), today),
                None => drop(std::fs::remove_file(e.path())),
            }
        }
        Ok(s)
    }

    fn path(&self, n: u64) -> PathBuf {
        self.dir.join(format!("{n:010}"))
    }

    /// Keeps a letter under the next number.
    pub(crate) fn add(&mut self, mut k: Kept) -> io::Result<u64> {
        k.n = self.all.last_key_value().map_or(1, |(n, _)| n + 1);
        write_private(&self.path(k.n), &encode(&k))?;
        self.sizes.insert(k.n, k.text.len() as u64);
        let n = k.n;
        k.text = Vec::new();
        self.all.insert(n, k);
        Ok(n)
    }

    /// A letter with its text.
    pub(crate) fn whole(&self, n: u64) -> Option<Kept> {
        decode(&std::fs::read(self.path(n)).ok()?).ok()
    }

    /// Changes a letter, on the disk too.
    pub(crate) fn change(&mut self, n: u64, how: impl Fn(&mut Kept)) -> io::Result<()> {
        let mut k = self.whole(n).ok_or(io::ErrorKind::NotFound)?;
        how(&mut k);
        write_private(&self.path(n), &encode(&k))?;
        self.sizes.insert(n, k.text.len() as u64);
        k.text = Vec::new();
        self.all.insert(n, k);
        Ok(())
    }

    /// Deletes what a letter said.
    pub(crate) fn delete(&mut self, n: u64) -> io::Result<()> {
        self.change(n, |k| {
            (k.gone, k.text, k.copies) = (true, Vec::new(), Vec::new());
        })
    }

    pub(crate) fn find(&self, out: bool, letter: &[u8; 16]) -> Option<&Kept> {
        self.all.values().find(|k| k.out == out && k.letter == *letter)
    }

    /// The letter of `name` with this number of its writer's.
    pub(crate) fn came(&self, name: &Identity, letter: &[u8; 16]) -> Option<&Kept> {
        self.all.values().find(|k| !k.out && k.letter == *letter && k.name == *name)
    }

    fn note(&mut self, i: &Inside, path: PathBuf, today: u32) {
        let p = self.parts.entry((i.from, i.letter)).or_insert_with(|| Parts { of: i.parts, have: BTreeMap::new(), bytes: 0, first: today });
        if p.of == i.parts && p.have.insert(i.part, path).is_none() {
            p.bytes += i.text.len() as u64;
        }
    }

    /// Keeps one part of a long letter; the whole text once all are here.
    pub(crate) fn part(&mut self, i: &Inside, today: u32) -> io::Result<Option<Vec<u8>>> {
        let key = (i.from, i.letter);
        let path = self.parts_dir.join(format!("{}-{}-{}", hex::encode(i.from.0.get(..8).unwrap_or_default()), hex::encode(&i.letter), i.part));
        write_private(&path, &encode(i))?;
        self.note(i, path, today);
        let Some(p) = self.parts.get(&key).filter(|p| p.have.len() == usize::from(p.of)) else { return Ok(None) };
        let mut text = Vec::with_capacity(usize::try_from(p.bytes).unwrap_or(0));
        for path in p.have.values() {
            let part: Inside = decode(&std::fs::read(path)?).map_err(|_| io::ErrorKind::InvalidData)?;
            text.extend_from_slice(&part.text);
        }
        self.drop_parts(&key);
        Ok(Some(text))
    }

    fn drop_parts(&mut self, key: &(Identity, [u8; 16])) {
        if let Some(p) = self.parts.remove(key) {
            p.have.values().for_each(|f| drop(std::fs::remove_file(f)));
        }
    }

    /// Keeps what names the user did not accept wrote within `most` bytes: the
    /// oldest go first.
    pub(crate) fn bound(&mut self, most: u64, strange: impl Fn(&Identity) -> bool) {
        let mut used: u64 = self.parts.iter().filter(|((n, _), _)| strange(n)).map(|(_, p)| p.bytes).sum();
        let mut theirs: Vec<(u64, u64)> =
            self.all.values().filter(|k| !k.out && !k.gone && strange(&k.name)).map(|k| (k.n, self.sizes.get(&k.n).copied().unwrap_or(0) + 512)).collect();
        used += theirs.iter().map(|(_, b)| b).sum::<u64>();
        theirs.reverse();
        while used > most {
            if let Some((n, bytes)) = theirs.pop() {
                let _ = self.delete(n);
                used -= bytes;
            } else {
                let Some((key, bytes)) = self.parts.iter().filter(|((n, _), _)| strange(n)).min_by_key(|(_, p)| p.first).map(|(k, p)| (*k, p.bytes)) else {
                    return;
                };
                self.drop_parts(&key);
                used -= bytes;
            }
        }
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;

    #[test]
    fn letters_parts_and_strangers() {
        let home = std::env::temp_dir().join(format!("n333-mail-box-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&home);
        std::fs::create_dir_all(&home).unwrap();
        let (friend, stranger) = (Identity([1; 32]), Identity([2; 32]));
        let mut b = Letters::load(&home, 100).unwrap();
        let n = b.add(Kept::new(false, friend, [7; 16], 5, 100 * 86_400, "text", b"hello".to_vec())).unwrap();
        for i in 0..4u8 {
            b.add(Kept::new(false, stranger, [i; 16], 5, 100 * 86_400, "text", vec![b'x'; 1000])).unwrap();
        }
        b.bound(3100, |n| *n == stranger);
        let left: Vec<u64> = b.all.values().filter(|k| !k.gone).map(|k| k.n).collect();
        assert_eq!(left, vec![n, 4, 5], "the oldest of strangers went");
        assert!(b.came(&stranger, &[0; 16]).unwrap().gone, "and does not come again");
        let part = |part: u16, text: &[u8]| Inside {
            from: friend,
            to: friend,
            letter: [9; 16],
            at: 100 * 86_400,
            kind: "text".into(),
            part,
            parts: 3,
            text: text.to_vec(),
        };
        assert_eq!(b.part(&part(2, b"c"), 100).unwrap(), None);
        assert_eq!(b.part(&part(0, b"a"), 100).unwrap(), None);
        // The parts wait over a restart.
        let mut b = Letters::load(&home, 100).unwrap();
        assert_eq!(b.part(&part(0, b"a"), 100).unwrap(), None, "the same part again");
        assert_eq!(b.part(&part(1, b"b"), 100).unwrap(), Some(b"abc".to_vec()));
        assert_eq!(std::fs::read_dir(home.join("parts")).unwrap().count(), 0);
        assert_eq!(b.whole(n).unwrap().text, b"hello");
        std::fs::remove_dir_all(&home).unwrap();
    }
}
