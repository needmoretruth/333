//! The keys of the user's own name (spec/messages.md 3.1, 3.2, 4 and 5): its card,
//! signed once with the identity, and a new pair of keys each day, whose secrets
//! are destroyed once no letter locked to them is carried any more.

use n333_letter::{Card, CardSecret, Class, DaySecret, Inside, ItemId, Keys, LETTER_DAYS, Letter, id};
use n333_wire::{Identity, decode, encode};
use serde::{Deserialize, Serialize};
use std::io;
use std::path::{Path, PathBuf};
use zeroize::Zeroize;

/// The operating system's generator.
pub(crate) type Os = clatter::crypto::rng::DefaultRng;

/// `N` random bytes.
pub(crate) fn random<const N: usize>() -> [u8; N] {
    let mut b = [0u8; N];
    // Without the system's randomness nothing here is safe to do.
    if getrandom::fill(&mut b).is_err() {
        std::process::abort();
    }
    b
}

/// A number below `n`.
pub(crate) fn below(n: u64) -> u64 {
    u64::from_be_bytes(random()) % n.max(1)
}

#[derive(Serialize, Deserialize)]
struct Day {
    day: u32,
    secret: Vec<u8>,
    /// The last day it is kept: 0 while it is the newest.
    until: u32,
    /// The work it asked of strangers.
    asked: u8,
}

impl Drop for Day {
    fn drop(&mut self) {
        self.secret.zeroize();
    }
}

/// One name this home has had.
#[derive(Serialize, Deserialize)]
struct Slot {
    name: Identity,
    card: Vec<u8>,
    secret: Vec<u8>,
    days: Vec<Day>,
}

impl Drop for Slot {
    fn drop(&mut self) {
        self.secret.zeroize();
    }
}

/// The names of this home, the present one last, and their keys: the file `keys`.
pub(crate) struct Own {
    path: PathBuf,
    slots: Vec<Slot>,
}

/// Writes a file only its owner reads, whole or not at all.
pub(crate) fn write_private(path: &Path, bytes: &[u8]) -> io::Result<()> {
    let new = path.with_extension("new");
    let _ = std::fs::remove_file(&new);
    let mut f = n333_modkit::os::create_private(&new)?;
    io::Write::write_all(&mut f, bytes)?;
    f.sync_all()?;
    drop(f);
    std::fs::rename(&new, path)
}

impl Own {
    pub(crate) fn load(dir: &Path) -> io::Result<Self> {
        let path = dir.join("keys");
        let slots = match std::fs::read(&path) {
            Ok(b) => {
                let b = zeroize::Zeroizing::new(b);
                decode(&b).map_err(|_| io::Error::other("the file keys of mail is damaged"))?
            }
            Err(e) if e.kind() == io::ErrorKind::NotFound => Vec::new(),
            Err(e) => return Err(e),
        };
        Ok(Self { path, slots })
    }

    fn save(&self) -> io::Result<()> {
        write_private(&self.path, &zeroize::Zeroizing::new(encode(&self.slots)))
    }

    /// The name letters are written as.
    pub(crate) fn name(&self) -> Option<Identity> {
        self.slots.last().map(|s| s.name)
    }

    /// Whether `name` is, or was, this home's.
    pub(crate) fn is(&self, name: &Identity) -> bool {
        self.slots.iter().any(|s| s.name == *name)
    }

    /// The card of the present name, and its id.
    pub(crate) fn card(&self) -> Option<(ItemId, &[u8])> {
        self.slots.last().map(|s| (id(Class::Card, &s.card), s.card.as_slice()))
    }

    pub(crate) fn secret(&self) -> Option<CardSecret> {
        let bytes: &[u8; 96] = self.slots.last()?.secret.first_chunk()?;
        Some(CardSecret::from_bytes(bytes))
    }

    /// Takes a new card: of a new name (the old one's keys stay as long as letters
    /// to them are carried), or in place of the present one's.
    pub(crate) fn take(&mut self, name: Identity, card: &Card, secret: &[u8; 96]) -> io::Result<()> {
        let days = match self.slots.last() {
            // Its letters locked to the days before still open.
            Some(s) if s.name == name => self.slots.pop().map(|mut s| std::mem::take(&mut s.days)).unwrap_or_default(),
            _ => Vec::new(),
        };
        self.slots.push(Slot { name, card: card.bytes(), secret: secret.to_vec(), days });
        self.save()
    }

    /// The keys of `today`: made when the newest are older, `renew` or not of this
    /// card. The ones before them open letters for a while longer.
    pub(crate) fn keys(&mut self, today: u32, work: u8, renew: bool) -> io::Result<Option<Vec<u8>>> {
        let Some(slot) = self.slots.last_mut() else { return Ok(None) };
        if !renew && slot.days.last().is_some_and(|d| d.day >= today) {
            return Ok(None);
        }
        let secret = slot.secret.first_chunk::<96>().map(CardSecret::from_bytes);
        let made = DaySecret::draw(&mut Os::default()).zip(secret).and_then(|(day, secret)| {
            let keys = Keys::make(id(Class::Card, &slot.card), slot.name, today, &day, work, &secret)?;
            Some((day, keys))
        });
        let (day, keys) = made.ok_or_else(|| io::Error::other("no keys could be made"))?;
        for d in slot.days.iter_mut().filter(|d| d.until == 0) {
            d.until = today + LETTER_DAYS + 1;
        }
        slot.days.push(Day { day: today, secret: day.to_bytes().to_vec(), until: 0, asked: work });
        self.save()?;
        Ok(Some(keys.bytes()))
    }

    /// Destroys the secrets no letter can be locked to any more.
    pub(crate) fn expire(&mut self, today: u32) -> io::Result<()> {
        let last = self.slots.len().saturating_sub(1);
        let mut changed = false;
        for (i, s) in self.slots.iter_mut().enumerate() {
            let before = s.days.len();
            if i < last {
                // The name moved: its newest keys end too.
                for d in s.days.iter_mut().filter(|d| d.until == 0) {
                    d.until = today + LETTER_DAYS + 1;
                    changed = true;
                }
            }
            s.days.retain(|d| d.until == 0 || d.until >= today);
            changed |= s.days.len() != before;
        }
        let mut at = 0;
        self.slots.retain(|s| {
            at += 1;
            at > last || !s.days.is_empty()
        });
        if changed { self.save() } else { Ok(()) }
    }

    /// Opens a letter with any of the keys, the newest first: what it says, who shows to
    /// have locked it, and the work those keys asked of strangers.
    pub(crate) fn open(&self, bytes: &[u8]) -> Option<(Inside, [u8; 32], u8)> {
        let letter = Letter::read(bytes)?;
        // One sent before a day's keys were made is not locked to them.
        let days = self.slots.iter().rev().flat_map(|s| s.days.iter().rev()).filter(|d| d.day <= letter.day.saturating_add(1));
        days.filter_map(|d| Some((DaySecret::from_bytes(&d.secret)?, d.asked))).find_map(|(d, asked)| {
            let (inside, shown) = letter.open::<Os>(&d)?;
            Some((inside, shown, asked))
        })
    }
}
