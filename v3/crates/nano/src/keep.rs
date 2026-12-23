//! Keeping the backup of the home's identity so its owner can see it again
//! (`333-nano backup`), where the owner chooses: the computer's password store
//! (the default), the node's folder, or nowhere (spec/stable.md 4.1).
//!
//! The password store opens with the owner's login and is not in the folder,
//! so somebody who copies the folder has a node of the name and not the backup
//! that moves or retires it. Where there is no such store, as on most servers,
//! the default is the folder: a backup its owner can find again is what keeps
//! a name from being lost.
//!
//! One backup stands behind every node of an identity and every name a move or
//! a crossing gives it, so what is kept stays right through `rotate`,
//! `restore` and `retire`. It is filed in the password store under what the
//! identity's documents commit to, and a list beside it names the identities,
//! for `restore` on a computer whose folder is gone.

use crate::catalog::say;
use crate::recover::{ask_line, shown};
use crate::{io_error, recover};
use n333_crypto::{Backup, SecretKey};
use n333_engine::Sought;
use n333_keyring::{Absent, Error, Keyring, System};
use n333_modkit::kept::{self, Place};
use n333_run_std::{Home, open};
use n333_wire::{Inception, parse_backup};

/// The item that lists the kept identities: `ACCOUNT NAME` a line.
const LIST: &str = "names";

/// How many names the list holds; the oldest leave first. Credential Manager
/// takes 1,280 characters an item.
const NAMES: usize = 16;

/// The computer's password store. The lab has none: its homes are thrown away,
/// and it runs on people's computers.
pub(crate) fn system() -> &'static dyn Keyring {
    if cfg!(feature = "lab") { &Absent } else { &System }
}

/// What keeps a home's backup.
pub(crate) struct Keeper<'a> {
    pub home: &'a Home,
    pub ring: &'a dyn Keyring,
}

/// The account a backup is filed under: the start of what its documents commit
/// to, which every node of the identity shows anyone.
fn account(b: &Backup) -> String {
    Sought::of(b).bridges[0].iter().take(8).map(|x| format!("{x:02x}")).collect()
}

/// Why the password store did not do it, as a sentence.
fn why(e: &Error) -> String {
    match e {
        Error::Missing => say("backup.why_missing", &[]),
        Error::Locked => say("backup.why_locked", &[]),
        Error::Other(e) => say("backup.why_other", &[e]),
    }
}

fn same(a: &Backup, b: &Backup) -> bool {
    a.as_bytes() == b.as_bytes()
}

fn read(text: &str) -> Option<Backup> {
    parse_backup(text).map(Backup::from_bytes)
}

impl<'a> Keeper<'a> {
    pub(crate) fn of(home: &'a Home) -> Self {
        Self { home, ring: system() }
    }

    /// The backup this home keeps, if it keeps one. A locked password store
    /// asks for its password in a window of its own.
    fn held(&self) -> Result<Option<Backup>, String> {
        match kept::read(&self.home.dir) {
            None | Some((Place::Nowhere, _)) => Ok(None),
            Some((Place::Folder, text)) => Ok(read(&text)),
            Some((Place::Keyring, account)) => {
                let text = self.ring.get(&account, true).map_err(|e| say("backup.closed", &[&why(&e)]))?;
                Ok(text.as_deref().and_then(read))
            }
        }
    }

    /// The backup this home keeps when it is the one behind `inc`.
    pub(crate) fn fitting(&self, inc: &Inception) -> Result<Option<Backup>, String> {
        Ok(self.held()?.filter(|b| Sought::of(b).owner(inc).is_some()))
    }

    /// Keeps `backup`, of the identity named `name`, where `want` says; with
    /// nothing said, in the password store, or in the folder where that store
    /// does not take it. It is read back before anything else is given up.
    /// Returns where it is now and, where the password store was passed over
    /// unasked, why.
    pub(crate) fn keep(&self, backup: &Backup, name: &str, want: Option<Place>) -> Result<(Place, Option<String>), String> {
        let was = kept::read(&self.home.dir);
        let mut why = None;
        let place = match want {
            Some(p) => p,
            None => Place::Keyring,
        };
        let place = if place == Place::Keyring {
            match (self.file(backup, name), want) {
                (Ok(()), _) => Place::Keyring,
                (Err(e), None) => {
                    why = Some(e);
                    Place::Folder
                }
                (Err(e), Some(_)) => return Err(say("backup.no_keyring", &[&e])),
            }
        } else {
            place
        };
        let line = match place {
            Place::Keyring => account(backup),
            Place::Folder => shown(backup),
            Place::Nowhere => String::new(),
        };
        let failed = |e: std::io::Error| io_error(&self.home.dir.join(kept::FILE), &e);
        kept::write(&self.home.dir, place, &line).map_err(failed)?;
        // Out of the password store once it is somewhere else. A store that
        // will not open keeps it, and the home goes on saying so.
        if let Some((Place::Keyring, old)) = was
            && (place != Place::Keyring || old != line)
            && let Err(e) = self.unfile(&old)
        {
            kept::write(&self.home.dir, Place::Keyring, &old).map_err(failed)?;
            return Err(say("backup.closed", &[&e]));
        }
        Ok((place, why))
    }

    /// Puts the backup in the password store and reads it back.
    fn file(&self, backup: &Backup, name: &str) -> Result<(), String> {
        let at = account(backup);
        self.ring.put(&at, &format!("{} {name}", n333_keyring::SERVICE), &shown(backup)).map_err(|e| why(&e))?;
        let back = self.ring.get(&at, true).map_err(|e| why(&e))?;
        if !back.as_deref().and_then(read).is_some_and(|b| same(&b, backup)) {
            return Err(say("backup.not_read_back", &[]));
        }
        self.list(&at, Some(name));
        Ok(())
    }

    fn unfile(&self, at: &str) -> Result<(), String> {
        self.ring.remove(at).map_err(|e| why(&e))?;
        self.list(at, None);
        Ok(())
    }

    /// Writes `at` into the list as `name`, or out of it. The list only helps
    /// `restore` find a name, so a store that fails here loses nothing.
    fn list(&self, at: &str, name: Option<&str>) {
        let mut all = self.names();
        all.retain(|(a, _)| a != at);
        all.extend(name.map(|n| (at.to_string(), n.to_string())));
        let from = all.len().saturating_sub(NAMES);
        let text: String = all.iter().skip(from).map(|(a, n)| format!("{a} {n}\n")).collect();
        let _ = if text.is_empty() { self.ring.remove(LIST) } else { self.ring.put(LIST, "333 backup names", &text) };
    }

    /// The identities whose backup the password store keeps, as account and
    /// name. A locked store is not opened for this.
    pub(crate) fn names(&self) -> Vec<(String, String)> {
        let text = self.ring.get(LIST, false).ok().flatten().unwrap_or_default();
        text.lines().filter_map(|l| l.split_once(' ')).map(|(a, n)| (a.to_string(), n.to_string())).collect()
    }

    /// The backup `restore` runs on: what the user typed, or the kept one of
    /// the name they typed; and whether it came from the password store.
    fn named(&self, typed: &str) -> Result<Option<Backup>, String> {
        let typed = typed.trim();
        let Some((at, _)) = self.names().into_iter().rev().find(|(_, n)| n == typed) else { return Ok(None) };
        let text = self.ring.get(&at, true).map_err(|e| say("backup.closed", &[&why(&e)]))?;
        Ok(text.as_deref().and_then(read))
    }

    /// Asks for the backup `restore` runs on: the backup itself, or a name
    /// whose backup the password store has.
    pub(crate) fn ask(&self) -> Result<Backup, String> {
        let names: Vec<String> = self.names().into_iter().map(|(_, n)| n).collect();
        let typed = ask_line(&if names.is_empty() { say("backup.ask", &[]) } else { say("backup.ask_or_name", &[&names.join("\n  ")]) })?;
        if let Some(b) = self.named(&typed)? {
            // From here on this home's: kept elsewhere, it leaves the store.
            kept::write(&self.home.dir, Place::Keyring, &account(&b)).map_err(|e| io_error(&self.home.dir.join(kept::FILE), &e))?;
            return Ok(b);
        }
        read(&typed).ok_or_else(|| say("backup.bad", &[]))
    }

    /// Keeps the backup of an identity just made or restored and says where;
    /// never an error, as the name is made whether it is kept or not.
    pub(crate) fn settle(&self, backup: &Backup, name: &str, want: Option<Place>) -> String {
        match self.keep(backup, name, want) {
            Ok((place, None)) => told(place),
            Ok((_, Some(e))) => say("backup.in_folder_instead", &[&e]),
            Err(e) => say("backup.not_kept", &[&e]),
        }
    }

    /// The name the kept backup is listed under, once a move changed it.
    pub(crate) fn renamed(&self, backup: &Backup, name: &str) {
        if let Some((Place::Keyring, at)) = kept::read(&self.home.dir)
            && self.names().iter().any(|(a, n)| *a == at && n != name)
        {
            let _ = self.file(backup, name);
        }
    }

    /// `backup [list | keep [PLACE]]`.
    pub(crate) fn command(&self, words: &[&str]) -> Result<String, String> {
        if words == ["list"] {
            return Ok(self.names().into_iter().map(|(_, n)| n).collect::<Vec<_>>().join("\n"));
        }
        let stored = self.home.stored().map_err(|e| io_error(&self.home.dir, &e))?;
        let first = stored.first().ok_or_else(|| say("no_identity", &[]))?;
        let inc = open(self.home).map_err(|e| io_error(&self.home.dir, &e))?.newest_document(&first.inception);
        let id = inc.identity().text();
        let own = inc.recovery.is_none() && SecretKey::derive(&first.seed, 1).public().commitment() == inc.next;
        if own {
            return Err(say("backup.legacy", &[&id]));
        }
        let held = self.fitting(&inc)?;
        match words {
            [] => match (held, kept::place(&self.home.dir)) {
                (Some(b), Some(p)) => Ok(say("backup.show", &[&shown(&b)]) + "\n" + &told(p) + &ended(first)),
                (_, Some(Place::Keyring)) => Err(say("backup.gone", &[])),
                _ => Err(say("backup.none_here", &[&id])),
            },
            ["keep", to @ ..] => {
                let want = match to {
                    [] => None,
                    [w] => Some(Place::parse(w).ok_or_else(|| say("backup.places", &[]))?),
                    _ => return Err(say("backup.places", &[])),
                };
                let last = held.is_some();
                let backup = match held {
                    Some(b) => b,
                    None if want == Some(Place::Nowhere) => {
                        kept::write(&self.home.dir, Place::Nowhere, "").map_err(|e| io_error(&self.home.dir, &e))?;
                        return Ok(told(Place::Nowhere));
                    }
                    None => {
                        let b = read(&ask_line(&say("backup.ask", &[]))?).ok_or_else(|| say("backup.bad", &[]))?;
                        Sought::of(&b).owner(&inc).ok_or_else(|| say("backup.other", &[&id]))?;
                        b
                    }
                };
                // Kept already and nowhere else asked for: where it is.
                if let (true, None, Some(p)) = (last, want, kept::place(&self.home.dir)) {
                    return Ok(told(p));
                }
                let (place, why) = self.keep(&backup, &id, want)?;
                Ok(match (place, why) {
                    // The last time this computer can show it.
                    (Place::Nowhere, _) if last => say("backup.show", &[&shown(&backup)]) + "\n" + &told(place),
                    (_, Some(e)) => say("backup.in_folder_instead", &[&e]),
                    _ => told(place),
                })
            }
            _ => Err(say("usage", &[])),
        }
    }
}

/// Where the backup is, in one sentence.
fn told(place: Place) -> String {
    say(
        match place {
            Place::Keyring => "backup.in_keyring",
            Place::Folder => "backup.in_folder",
            Place::Nowhere => "backup.in_none",
        },
        &[],
    )
}

fn ended(s: &n333_run_std::Stored) -> String {
    if recover::retired(s) { format!("\n{}", say("backup.retired", &[])) } else { String::new() }
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;
    use n333_engine::Local;
    use std::cell::{Cell, RefCell};
    use std::collections::HashMap;

    /// A password store in memory.
    #[derive(Default)]
    struct Ring {
        items: RefCell<HashMap<String, String>>,
        broken: Cell<bool>,
        /// It says yes and keeps nothing.
        liar: Cell<bool>,
    }

    impl Ring {
        fn open(&self) -> Result<(), Error> {
            if self.broken.get() { Err(Error::Locked) } else { Ok(()) }
        }
    }

    impl Keyring for Ring {
        fn get(&self, account: &str, _: bool) -> Result<Option<String>, Error> {
            self.open()?;
            Ok(self.items.borrow().get(account).cloned())
        }

        fn put(&self, account: &str, _: &str, text: &str) -> Result<(), Error> {
            self.open()?;
            if !self.liar.get() {
                self.items.borrow_mut().insert(account.into(), text.into());
            }
            Ok(())
        }

        fn remove(&self, account: &str) -> Result<(), Error> {
            self.open()?;
            self.items.borrow_mut().remove(account);
            Ok(())
        }
    }

    /// A home with the identity of backup `n`.
    fn home(n: u8) -> (Home, Backup, Inception) {
        let home = Home::new(std::env::temp_dir().join(format!("n333-keep-{n}-{}", std::process::id())));
        let _ = std::fs::remove_dir_all(&home.dir);
        std::fs::create_dir_all(&home.dir).unwrap();
        let b = Backup::from_bytes([n; 32]);
        let (l, _) = Local::create_from(&b, 3, 4, n333_crypto::Suite::One).unwrap();
        home.save_identity(l.seed(), &l.inception, l.roots()).unwrap();
        (home, b, l.inception)
    }

    /// Whether any file of the home holds the backup's text.
    fn in_files(home: &Home, b: &Backup) -> bool {
        let whole: String = shown(b).split_whitespace().collect();
        std::fs::read_dir(&home.dir)
            .unwrap()
            .flatten()
            .filter_map(|e| std::fs::read_to_string(e.path()).ok())
            .any(|t| t.split_whitespace().collect::<String>().contains(&whole))
    }

    #[test]
    fn the_password_store_keeps_it_and_the_folder_does_not_hold_it() {
        let (home, b, inc) = home(71);
        let ring = Ring::default();
        let k = Keeper { home: &home, ring: &ring };
        assert_eq!(k.keep(&b, "3331a", None), Ok((Place::Keyring, None)));
        assert!(!in_files(&home, &b));
        assert!(same(&k.fitting(&inc).unwrap().unwrap(), &b));
        // Somebody with a copy of the folder and a password store of their own.
        let theirs = Ring::default();
        assert!(Keeper { home: &home, ring: &theirs }.fitting(&inc).unwrap().is_none());
        assert!(k.command(&[]).unwrap().starts_with(&format!("Your backup: {}", shown(&b))));
        assert_eq!(k.command(&["list"]).unwrap(), "3331a");
        std::fs::remove_dir_all(&home.dir).unwrap();
    }

    #[test]
    fn without_a_password_store_it_goes_to_the_folder_and_says_so() {
        let (home, b, inc) = home(72);
        for (locked, liar) in [(true, false), (false, true)] {
            let ring = Ring::default();
            ring.broken.set(locked);
            ring.liar.set(liar);
            let k = Keeper { home: &home, ring: &ring };
            let (place, why) = k.keep(&b, "3331a", None).unwrap();
            assert_eq!(place, Place::Folder);
            assert!(why.is_some());
            assert!(in_files(&home, &b) && k.fitting(&inc).unwrap().is_some());
            // Asked for by name, nothing else is done instead.
            assert!(k.keep(&b, "3331a", Some(Place::Keyring)).is_err());
            assert!(k.fitting(&inc).unwrap().is_some());
        }
        std::fs::remove_dir_all(&home.dir).unwrap();
    }

    #[test]
    fn it_moves_between_the_places_and_leaves_the_old_one() {
        let (home, b, inc) = home(73);
        let ring = Ring::default();
        let k = Keeper { home: &home, ring: &ring };
        k.keep(&b, "3331a", Some(Place::Folder)).unwrap();
        assert!(ring.items.borrow().is_empty());
        k.command(&["keep", "keyring"]).unwrap();
        assert!(!in_files(&home, &b) && ring.items.borrow().len() == 2);
        // A store that will not open still has it, and the home still says so.
        ring.broken.set(true);
        assert!(k.keep(&b, "3331a", Some(Place::Nowhere)).is_err());
        ring.broken.set(false);
        assert!(k.fitting(&inc).unwrap().is_some());
        // The last time it is shown.
        let last = k.command(&["keep", "none"]).unwrap();
        assert!(last.contains(&shown(&b)) && last.contains("Write it down"));
        assert!(ring.items.borrow().is_empty() && !in_files(&home, &b));
        assert!(k.command(&[]).unwrap_err().contains("does not have the backup"));
        std::fs::remove_dir_all(&home.dir).unwrap();
    }

    #[test]
    fn one_password_store_keeps_several_names_and_finds_each_by_name() {
        let ((one, a, _), (two, b, _)) = (home(74), home(75));
        let ring = Ring::default();
        let (k, l) = (Keeper { home: &one, ring: &ring }, Keeper { home: &two, ring: &ring });
        k.keep(&a, "3331a", None).unwrap();
        l.keep(&b, "3331b", None).unwrap();
        assert!(same(&l.named("3331a\n").unwrap().unwrap(), &a) && same(&k.named(" 3331b").unwrap().unwrap(), &b));
        assert!(k.named("3331c").unwrap().is_none());
        // A move gave one of them a new name; the backup is the same.
        k.renamed(&a, "3331d");
        assert!(k.named("3331a").unwrap().is_none() && same(&k.named("3331d").unwrap().unwrap(), &a));
        k.keep(&a, "3331d", Some(Place::Nowhere)).unwrap();
        assert_eq!(k.names().len(), 1);
        for h in [one, two] {
            std::fs::remove_dir_all(&h.dir).unwrap();
        }
    }

    #[test]
    fn a_backup_of_another_name_is_not_this_homes() {
        let (home, _, inc) = home(76);
        let ring = Ring::default();
        let k = Keeper { home: &home, ring: &ring };
        k.keep(&Backup::from_bytes([9; 32]), "3331a", None).unwrap();
        assert!(k.fitting(&inc).unwrap().is_none());
        std::fs::remove_dir_all(&home.dir).unwrap();
    }
}
